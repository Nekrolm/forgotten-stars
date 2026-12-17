//! Клиент сетевой игры: подключение, рукопожатие, лобби, партия, переподключение.
//!
//! Клиент не блокирует вызывающего: подключение по TCP идёт в коротком отдельном потоке,
//! дальше сокет читается без блокировки из [`NetClient::poll`], который зовут из цикла
//! игры или консоли. Всё пришедшее копится очередью [`ClientEvent`].
//!
//! Если связь рвётся посреди партии, клиент сам переподключается с токеном своего места
//! и получает свежий вид партии ([`ClientEvent::Update`] с `sync`). В лобби обрыв
//! закрывает клиент: место в лобби не держится.

use std::collections::VecDeque;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use stars_core::event::Event;
use stars_core::view::GameView;
use stars_core::{Command, DecisionRequest};

use crate::lobby::{LobbyView, PlayerId, RoomSettings};
use crate::protocol::{
    self, ClientMsg, Hello, MAX_SERVER_FRAME, NoticeKind, PresenceView, Reject, SeatChoice,
    SeatStatus, ServerMsg, TimerView,
};
use crate::transport::{TcpTransport, Transport};

/// Куда и как подключаться.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinOptions {
    pub address: String,
    pub port: u16,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub password: Option<String>,
    /// Токен своего места: вернуться в идущую партию.
    #[serde(default)]
    pub token: Option<String>,
    /// Ключ хозяина: у клиента в процессе, который держит сервер.
    #[serde(default)]
    pub host_key: Option<String>,
}

/// Сроки клиента, мс.
#[derive(Debug, Clone)]
pub struct ClientLimits {
    pub connect_ms: u64,
    pub idle_ms: u64,
    pub ping_ms: u64,
    /// Сколько пытаться вернуться после обрыва.
    pub reconnect_ms: u64,
    /// Пауза между попытками.
    pub retry_ms: u64,
}

impl Default for ClientLimits {
    fn default() -> Self {
        Self {
            connect_ms: 5_000,
            idle_ms: 15_000,
            ping_ms: 2_000,
            reconnect_ms: 120_000,
            retry_ms: 1_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Connecting,
    Lobby,
    Game,
    Reconnecting,
    Closed,
}

/// Что пришло с сервера или случилось со связью.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientEvent {
    Welcome {
        host: bool,
    },
    /// Лобби изменилось: [`NetClient::lobby`].
    Lobby,
    /// Новые события и вид партии после них. `sync` — полное положение (старт или возврат).
    Update {
        events: Vec<Event>,
        view: Box<GameView>,
        sync: bool,
    },
    Presence,
    Timers,
    Notice {
        kind: NoticeKind,
        seat: Option<u8>,
        name: String,
    },
    Error {
        kind: String,
        message: String,
    },
    /// Связь потеряна, клиент пытается вернуться.
    ConnectionLost,
    /// Клиент вернулся на своё место.
    Reconnected,
    /// Клиент закрыт: сервер отказал, остановился или связь не вернулась.
    Closed {
        reason: Option<Reject>,
        message: String,
    },
}

#[derive(Debug)]
enum Link {
    Idle,
    Connecting {
        rx: Receiver<Result<TcpStream, String>>,
    },
    Open(Box<dyn Transport>),
}

/// Клиент сетевой игры.
#[derive(Debug)]
pub struct NetClient {
    options: JoinOptions,
    limits: ClientLimits,
    link: Link,
    phase: Phase,
    /// Канал дан снаружи (канал в памяти, перехват в тестах): переподключаться некуда.
    fixed_link: bool,
    token: Option<String>,
    host: bool,
    player: Option<PlayerId>,
    lobby: Option<LobbyView>,
    seat: Option<u8>,
    view: Option<GameView>,
    request: Option<DecisionRequest>,
    serial: u64,
    status: Option<SeatStatus>,
    /// Ответ отправлен, сервер его ещё не принял.
    awaiting: bool,
    presence: Vec<PresenceView>,
    timers: Vec<TimerView>,
    timers_at: u64,
    events: VecDeque<ClientEvent>,
    heard: u64,
    pinged: u64,
    reconnect_until: u64,
    next_attempt: u64,
    started: Instant,
}

fn connect_in_thread(address: String, port: u16, timeout: Duration) -> Link {
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("stars-connect".into())
        .spawn(move || {
            let result = (address.as_str(), port)
                .to_socket_addrs()
                .map_err(|e| format!("{address}: {e}"))
                .and_then(|mut addrs| addrs.next().ok_or_else(|| format!("{address}: no address")))
                .and_then(|addr| {
                    TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("{addr}: {e}"))
                });
            let _ = tx.send(result);
        });
    match spawned {
        Ok(_) => Link::Connecting { rx },
        Err(_) => Link::Idle,
    }
}

impl NetClient {
    /// Начать подключение по TCP.
    pub fn connect(options: JoinOptions, limits: ClientLimits) -> Self {
        let mut client = Self::empty(options, limits, false);
        client.start_connect();
        client
    }

    /// Клиент поверх готового канала (канал в памяти или перехват в тестах). Приветствие
    /// уходит сразу; после обрыва такой клиент закрывается, а не переподключается.
    pub fn with_transport(link: Box<dyn Transport>, options: JoinOptions) -> Self {
        let mut client = Self::empty(options, ClientLimits::default(), true);
        client.link = Link::Open(link);
        client.send_hello();
        client
    }

    fn empty(options: JoinOptions, limits: ClientLimits, fixed_link: bool) -> Self {
        Self {
            token: options.token.clone(),
            options,
            limits,
            link: Link::Idle,
            phase: Phase::Connecting,
            fixed_link,
            host: false,
            player: None,
            lobby: None,
            seat: None,
            view: None,
            request: None,
            serial: 0,
            status: None,
            awaiting: false,
            presence: Vec::new(),
            timers: Vec::new(),
            timers_at: 0,
            events: VecDeque::new(),
            heard: 0,
            pinged: 0,
            reconnect_until: 0,
            next_attempt: 0,
            started: Instant::now(),
        }
    }

    /// Миллисекунды собственных часов клиента.
    pub fn now(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn start_connect(&mut self) {
        self.link = connect_in_thread(
            self.options.address.clone(),
            self.options.port,
            Duration::from_millis(self.limits.connect_ms),
        );
        if matches!(self.link, Link::Idle) {
            self.close(None, "cannot start a connection");
        }
    }

    fn send_hello(&mut self) {
        let mut hello = Hello::new(&self.options.name);
        hello.password = self.options.password.clone();
        hello.token = self.token.clone();
        hello.host_key = self.options.host_key.clone();
        self.send(&ClientMsg::Hello(hello));
        let now = self.now();
        self.heard = now;
        self.pinged = now;
    }

    /// Отправить сообщение серверу.
    pub fn send(&mut self, message: &ClientMsg) {
        let Link::Open(link) = &mut self.link else {
            return;
        };
        if link.send(&protocol::encode(message)).is_err() {
            self.lost();
        }
    }

    /// Прочитать пришедшее, пинговать, переподключаться. Звать часто: каждый кадр.
    pub fn poll(&mut self) {
        let now = self.now();
        match &mut self.link {
            Link::Idle => {
                if self.phase == Phase::Reconnecting {
                    if now > self.reconnect_until {
                        self.close(None, "could not reconnect");
                    } else if now >= self.next_attempt {
                        self.next_attempt = now + self.limits.retry_ms;
                        self.start_connect();
                    }
                }
            }
            Link::Connecting { rx } => match rx.try_recv() {
                Ok(Ok(stream)) => match TcpTransport::new(stream, MAX_SERVER_FRAME, 1 << 20) {
                    Ok(link) => {
                        self.link = Link::Open(Box::new(link));
                        self.send_hello();
                    }
                    Err(error) => self.connect_failed(&error.to_string()),
                },
                Ok(Err(error)) => self.connect_failed(&error),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.connect_failed("connection failed"),
            },
            Link::Open(_) => self.read(now),
        }
    }

    fn connect_failed(&mut self, error: &str) {
        self.link = Link::Idle;
        if self.phase != Phase::Reconnecting {
            self.close(None, error);
        }
    }

    fn read(&mut self, now: u64) {
        for _ in 0..256 {
            let Link::Open(link) = &mut self.link else {
                return;
            };
            match link.recv() {
                Ok(Some(payload)) => {
                    self.heard = now;
                    match protocol::decode::<ServerMsg>(&payload) {
                        Ok(message) => self.handle(message),
                        Err(error) => {
                            self.events.push_back(ClientEvent::Error {
                                kind: "malformed".into(),
                                message: error,
                            });
                        }
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    self.lost();
                    return;
                }
            }
        }
        if now.saturating_sub(self.heard) > self.limits.idle_ms {
            self.lost();
            return;
        }
        if now.saturating_sub(self.pinged) >= self.limits.ping_ms {
            self.pinged = now;
            self.send(&ClientMsg::Ping { id: now });
        }
        if let Link::Open(link) = &mut self.link
            && link.flush().is_err()
        {
            self.lost();
        }
    }

    fn handle(&mut self, message: ServerMsg) {
        match message {
            ServerMsg::Welcome {
                token,
                host,
                player,
                ..
            } => {
                self.token = Some(token);
                self.host = host;
                self.player = Some(player);
                if self.phase == Phase::Connecting {
                    self.phase = Phase::Lobby;
                }
                self.events.push_back(ClientEvent::Welcome { host });
            }
            ServerMsg::Rejected { reason, message } => self.close(Some(reason), &message),
            ServerMsg::Lobby { lobby } => {
                self.lobby = Some(*lobby);
                self.phase = Phase::Lobby;
                self.events.push_back(ClientEvent::Lobby);
            }
            ServerMsg::Sync {
                seat,
                events,
                view,
                request,
                serial,
                status,
            } => {
                let returned = self.phase == Phase::Reconnecting;
                self.phase = Phase::Game;
                self.seat = Some(seat);
                self.set_position(&view, request, serial, status);
                self.awaiting = false;
                if returned {
                    self.events.push_back(ClientEvent::Reconnected);
                }
                self.events.push_back(ClientEvent::Update {
                    events,
                    view,
                    sync: true,
                });
            }
            ServerMsg::Update {
                events,
                view,
                request,
                serial,
                status,
            } => {
                if serial != self.serial {
                    self.awaiting = false;
                }
                self.set_position(&view, request, serial, status);
                self.events.push_back(ClientEvent::Update {
                    events,
                    view,
                    sync: false,
                });
            }
            ServerMsg::Presence { seats } => {
                self.presence = seats;
                self.events.push_back(ClientEvent::Presence);
            }
            ServerMsg::Timers { timers } => {
                self.timers = timers;
                self.timers_at = self.now();
                self.events.push_back(ClientEvent::Timers);
            }
            ServerMsg::Notice { kind, seat, name } => {
                self.events
                    .push_back(ClientEvent::Notice { kind, seat, name });
            }
            ServerMsg::Error { kind, message } => {
                if matches!(kind.as_str(), "rule" | "stale" | "no_restart") {
                    self.awaiting = false;
                }
                self.events.push_back(ClientEvent::Error { kind, message });
            }
            ServerMsg::Ping { id } => self.send(&ClientMsg::Pong { id }),
            ServerMsg::Pong { .. } => {}
        }
    }

    fn set_position(
        &mut self,
        view: &GameView,
        request: Option<DecisionRequest>,
        serial: u64,
        status: SeatStatus,
    ) {
        self.view = Some(view.clone());
        self.request = request;
        self.serial = serial;
        self.status = Some(status);
    }

    /// Связь пропала: в партии — пытаться вернуться, иначе закрыться.
    fn lost(&mut self) {
        if let Link::Open(link) = &mut self.link {
            link.close();
        }
        self.link = Link::Idle;
        let can_return = self.phase == Phase::Game && self.token.is_some() && !self.fixed_link;
        if can_return {
            let now = self.now();
            self.phase = Phase::Reconnecting;
            self.reconnect_until = now + self.limits.reconnect_ms;
            self.next_attempt = now;
            self.awaiting = false;
            self.events.push_back(ClientEvent::ConnectionLost);
        } else if self.phase != Phase::Reconnecting {
            self.close(None, "connection lost");
        }
    }

    fn close(&mut self, reason: Option<Reject>, message: &str) {
        if let Link::Open(link) = &mut self.link {
            link.close();
        }
        self.link = Link::Idle;
        if self.phase != Phase::Closed {
            self.phase = Phase::Closed;
            self.events.push_back(ClientEvent::Closed {
                reason,
                message: message.to_owned(),
            });
        }
    }

    /// Уйти самому: сервер узнает об этом сразу.
    pub fn leave(&mut self) {
        self.send(&ClientMsg::Bye);
        self.close(None, "left");
    }

    /// Оборвать связь без прощания, как при сбое сети (для проверок переподключения).
    pub fn drop_connection(&mut self) {
        if let Link::Open(link) = &mut self.link {
            link.close();
        }
        self.link = Link::Idle;
        if self.phase == Phase::Game {
            self.lost();
        }
    }

    pub fn take_events(&mut self) -> Vec<ClientEvent> {
        self.events.drain(..).collect()
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub fn is_host(&self) -> bool {
        self.host
    }

    pub fn player(&self) -> Option<PlayerId> {
        self.player
    }

    pub fn lobby(&self) -> Option<&LobbyView> {
        self.lobby.as_ref()
    }

    pub fn seat(&self) -> Option<u8> {
        self.seat
    }

    /// Последний полученный вид партии.
    pub fn view(&self) -> Option<&GameView> {
        self.view.as_ref()
    }

    /// Открытый запрос решения к этому месту; пока ответ в пути, запроса нет.
    pub fn request(&self) -> Option<&DecisionRequest> {
        if self.awaiting || self.phase != Phase::Game {
            None
        } else {
            self.request.as_ref()
        }
    }

    pub fn serial(&self) -> u64 {
        self.serial
    }

    pub fn status(&self) -> Option<&SeatStatus> {
        self.status.as_ref()
    }

    pub fn presence(&self) -> &[PresenceView] {
        &self.presence
    }

    /// Часы хода на сейчас: с поправкой на время с прихода сообщения.
    pub fn timers(&self) -> Vec<TimerView> {
        let elapsed = self.now().saturating_sub(self.timers_at);
        self.timers
            .iter()
            .map(|timer| {
                let over = elapsed.saturating_sub(timer.turn_ms);
                TimerView {
                    seat: timer.seat,
                    turn_ms: timer.turn_ms.saturating_sub(elapsed),
                    reserve_ms: timer.reserve_ms.saturating_sub(over),
                }
            })
            .collect()
    }

    /// Ответить вариантом открытого запроса.
    pub fn submit_option(&mut self, index: usize) -> Result<(), String> {
        let request = self.request().ok_or("no open decision")?;
        let command = request
            .options
            .get(index)
            .cloned()
            .ok_or_else(|| format!("option {index} of {}", request.options.len()))?;
        self.submit(command)
    }

    /// Ответить командой; сервер проверит, что она среди вариантов.
    pub fn submit(&mut self, command: Command) -> Result<(), String> {
        if self.request().is_none() {
            return Err("no open decision".into());
        }
        let serial = self.serial;
        self.send(&ClientMsg::Submit { serial, command });
        self.awaiting = true;
        Ok(())
    }

    /// Начать текущий приказ заново.
    pub fn restart_order(&mut self) -> Result<(), String> {
        let can = self.status.as_ref().is_some_and(|s| s.can_restart_order);
        if self.request().is_none() || !can {
            return Err("nothing to restart".into());
        }
        let serial = self.serial;
        self.send(&ClientMsg::RestartOrder { serial });
        self.awaiting = true;
        Ok(())
    }

    /// Отменить своё последнее действие.
    pub fn undo(&mut self) -> Result<(), String> {
        let can = self.status.as_ref().is_some_and(|s| s.can_undo);
        if self.request().is_none() || !can {
            return Err("nothing to undo".into());
        }
        let serial = self.serial;
        self.send(&ClientMsg::Undo { serial });
        self.awaiting = true;
        Ok(())
    }

    pub fn take_seat(&mut self, seat: u8) {
        self.send(&ClientMsg::TakeSeat { seat });
    }

    pub fn set_faction(&mut self, faction: Option<String>) {
        self.send(&ClientMsg::SetFaction { faction });
    }

    pub fn set_ready(&mut self, ready: bool) {
        self.send(&ClientMsg::SetReady { ready });
    }

    pub fn configure(&mut self, settings: RoomSettings) {
        self.send(&ClientMsg::Configure { settings });
    }

    pub fn set_seat(&mut self, seat: u8, occupant: SeatChoice) {
        self.send(&ClientMsg::SetSeat { seat, occupant });
    }

    pub fn start(&mut self) {
        self.send(&ClientMsg::Start);
    }
}
