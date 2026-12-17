//! Сервер партии: принимает соединения, ведёт лобби, затем партию.
//!
//! [`Server`] — автомат без своих часов и потоков: соединения передаются в
//! [`Server::accept`], время — в [`Server::poll`] (миллисекунды от любого начала). Поэтому
//! таймеры хода, срок ожидания отключившегося и пинги проверяются тестами с подставными
//! часами. [`ServerHandle`] запускает сервер в отдельном потоке с настоящими часами
//! и слушает порт TCP.
//!
//! Все места в сессии ядра внешние ([`Controller::External`]): ботов ведёт сервер сам.
//! Так бот места, бот, подменивший отключившегося, и бот, ответивший за игрока по истечении
//! времени, отвечают одним путём — через [`Session::submit`], как и люди.

use std::fmt;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use stars_ai::{BotKind, decisions_of};
use stars_core::content::Content;
use stars_core::player::Seat;
use stars_core::session::{Controller, Participant, SaveGame, Session};
use stars_core::{Command, DecisionRequest, Pending};

use crate::lobby::{Lobby, LobbyError, PlannedSeat, PlayerId, RoomSettings};
use crate::protocol::{
    self, BotName, ClientMsg, Hello, MAX_CLIENT_FRAME, NoticeKind, PROTOCOL_VERSION, PresenceView,
    Reject, SeatStatus, ServerMsg, TimerView,
};
use crate::transport::{LinkError, TcpTransport, Transport};
use crate::util::{RateLimiter, new_token, random_u64, sanitize_name, secret_eq};

/// Пределы сервера.
#[derive(Debug, Clone)]
pub struct Limits {
    /// Соединений одновременно, вместе с ещё не поздоровавшимися.
    pub max_connections: usize,
    /// Сколько ждать приветствия, мс.
    pub handshake_ms: u64,
    /// Сколько молчания терпеть, мс. Клиент пингует чаще.
    pub idle_ms: u64,
    /// Как часто пинговать клиента, мс.
    pub ping_ms: u64,
    /// Сообщений в секунду и запас ведра.
    pub rate: u64,
    pub burst: u64,
    /// Сколько испорченных или лишних сообщений прощать, прежде чем закрыть соединение.
    pub max_strikes: u32,
    /// Очередь отправки одному клиенту, байт: кто не читает, того отключаем.
    pub max_outbound: usize,
    /// Не чаще одного автосохранения за этот срок, мс.
    pub autosave_ms: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_connections: 16,
            handshake_ms: 10_000,
            idle_ms: 20_000,
            ping_ms: 3_000,
            rate: 50,
            burst: 150,
            max_strikes: 20,
            max_outbound: 64 << 20,
            autosave_ms: 2_000,
        }
    }
}

/// Настройки сервера, не входящие в настройки комнаты.
#[derive(Debug, Clone, Default)]
pub struct ServerConfig {
    /// Пароль комнаты.
    pub password: Option<String>,
    /// Ключ хозяина: клиент, предъявивший его, управляет лобби. Без ключа хозяина нет,
    /// и партия начинается сама, когда лобби готово (выделенный сервер).
    pub host_key: Option<String>,
    /// Начать партию, как только лобби готово.
    pub autostart: bool,
    /// Файл автосохранения.
    pub autosave: Option<PathBuf>,
    /// Пауза между ходами ботов, мс: чтобы люди успевали смотреть.
    pub bot_pace_ms: u64,
    pub limits: Limits,
}

/// Номер формата сохранения сервера.
pub const NET_SAVE_FORMAT: u32 = 1;

/// Игрок в сохранении сервера: имя и токен, чтобы вернуться на место после перезапуска.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPlayer {
    pub id: PlayerId,
    pub name: String,
    pub token: String,
    pub host: bool,
}

/// Место в сохранении сервера: человек (номер игрока) или бот.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSeat {
    pub player: Option<PlayerId>,
    pub bot: Option<BotName>,
    /// Остаток запаса часов, мс.
    pub reserve_ms: u64,
}

/// Сохранение сетевой партии: настройки комнаты, места с токенами и сохранение ядра.
/// Лежит у того, кто держит сервер; токены в нём — ключи мест, файл не для чужих глаз.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetSave {
    pub format: u32,
    pub settings: RoomSettings,
    pub players: Vec<SavedPlayer>,
    pub seats: Vec<SavedSeat>,
    pub game: SaveGame,
}

struct Bot(Box<dyn Participant>);

impl fmt::Debug for Bot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Bot")
    }
}

#[derive(Debug)]
struct Conn {
    id: u64,
    link: Box<dyn Transport>,
    player: Option<PlayerId>,
    opened: u64,
    heard: u64,
    pinged: u64,
    limiter: RateLimiter,
    strikes: u32,
    /// Соединение закрывается: сообщения от него больше не читаются.
    dead: bool,
    /// Закрыть без обработки ухода игрока (его уже убрали или вытеснили).
    quiet: bool,
}

#[derive(Debug, Clone)]
struct Player {
    id: PlayerId,
    name: String,
    token: String,
    host: bool,
    conn: Option<u64>,
}

/// Что человек ответил на открытый запрос.
enum Reply {
    Command(Command),
    /// Начать приказ заново.
    Restart,
    /// Отменить последнее действие.
    Undo,
}

/// Кто ходит за место в партии.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Human(PlayerId),
    Bot(BotKind),
}

/// Выданный месту запрос решения.
#[derive(Debug, Clone)]
struct Issued {
    serial: u64,
    request: DecisionRequest,
    at: u64,
}

#[derive(Debug)]
struct MatchSeat {
    owner: Owner,
    /// Бот места или бот, подменивший отключившегося человека.
    bot: Option<Bot>,
    /// С какого момента человек не на связи.
    away_since: Option<u64>,
    issued: Option<Issued>,
    reserve_ms: u64,
}

#[derive(Debug)]
struct Match {
    session: Session,
    seats: Vec<MatchSeat>,
    last_bot_move: u64,
    dirty: bool,
    last_save: u64,
    finished_saved: bool,
}

#[derive(Debug)]
enum Stage {
    Lobby(Lobby),
    Game(Box<Match>),
}

/// Сервер партии.
#[derive(Debug)]
pub struct Server {
    content: Arc<Content>,
    config: ServerConfig,
    settings: RoomSettings,
    stage: Stage,
    conns: Vec<Conn>,
    players: Vec<Player>,
    next_conn: u64,
    next_player: PlayerId,
    serial: u64,
    now: u64,
    /// Последняя ошибка автосохранения: для журнала того, кто держит сервер.
    save_error: Option<String>,
}

fn seat_u8(index: usize) -> u8 {
    u8::try_from(index).expect("at most four seats")
}

impl Server {
    /// Новая комната в лобби.
    pub fn new(
        content: Arc<Content>,
        config: ServerConfig,
        settings: RoomSettings,
    ) -> Result<Self, String> {
        let factions = content.factions().iter().map(|f| f.id.clone()).collect();
        let lobby = Lobby::new(settings.clone(), factions).map_err(|e| e.to_string())?;
        Ok(Self {
            content,
            config,
            settings,
            stage: Stage::Lobby(lobby),
            conns: Vec::new(),
            players: Vec::new(),
            next_conn: 1,
            next_player: 1,
            serial: 0,
            now: 0,
            save_error: None,
        })
    }

    /// Продолжить сохранённую сетевую партию. Люди возвращаются по своим токенам (хозяин —
    /// по ключу хозяина); до их возвращения идёт срок ожидания, затем за них ходит бот.
    pub fn resume(
        content: Arc<Content>,
        config: ServerConfig,
        save: &NetSave,
        now: u64,
    ) -> Result<Self, String> {
        if save.format != NET_SAVE_FORMAT {
            return Err(format!("network save format {}", save.format));
        }
        if save.seats.len() != save.game.config.factions.len() {
            return Err("seats do not match the game".into());
        }
        let controllers = save.seats.iter().map(|_| Controller::External).collect();
        let session =
            Session::resume(content.clone(), &save.game, controllers).map_err(|e| e.to_string())?;
        let seed = save.game.config.seed;
        let mut seats = Vec::new();
        for (index, saved) in save.seats.iter().enumerate() {
            let seat = seat_u8(index);
            let made = decisions_of(&save.game.commands, Seat(seat));
            let (owner, bot, away) = match (saved.player, saved.bot) {
                (Some(player), None) => {
                    if !save.players.iter().any(|p| p.id == player) {
                        return Err(format!("seat {seat}: unknown player {player}"));
                    }
                    (Owner::Human(player), None, Some(now))
                }
                (None, Some(BotName(kind))) => (
                    Owner::Bot(kind),
                    Some(Bot(kind.resume(&content, seed, seat, made))),
                    None,
                ),
                _ => return Err(format!("seat {seat}: neither a player nor a bot")),
            };
            seats.push(MatchSeat {
                owner,
                bot,
                away_since: away,
                issued: None,
                reserve_ms: saved.reserve_ms,
            });
        }
        let players = save
            .players
            .iter()
            .map(|saved| Player {
                id: saved.id,
                name: saved.name.clone(),
                token: saved.token.clone(),
                host: saved.host,
                conn: None,
            })
            .collect::<Vec<_>>();
        let next_player = players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let mut server = Self {
            content,
            config,
            settings: save.settings.clone(),
            stage: Stage::Game(Box::new(Match {
                session,
                seats,
                last_bot_move: now,
                dirty: false,
                last_save: now,
                finished_saved: false,
            })),
            conns: Vec::new(),
            players,
            next_conn: 1,
            next_player,
            serial: 0,
            now,
            save_error: None,
        };
        server.refresh_requests(None);
        Ok(server)
    }

    pub fn settings(&self) -> &RoomSettings {
        &self.settings
    }

    /// Посадить бота на место лобби или открыть его: настройка выделенного сервера
    /// до подключений.
    pub fn place(&mut self, seat: u8, choice: crate::protocol::SeatChoice) -> Result<(), String> {
        self.lobby(|lobby| lobby.place(seat, choice))
            .map_err(|error| error.to_string())
    }

    /// Сессия идущей партии: для тестов и консоли.
    pub fn session(&self) -> Option<&Session> {
        match &self.stage {
            Stage::Game(game) => Some(&game.session),
            Stage::Lobby(_) => None,
        }
    }

    pub fn in_game(&self) -> bool {
        matches!(self.stage, Stage::Game(_))
    }

    pub fn is_finished(&self) -> bool {
        self.session().is_some_and(Session::is_finished)
    }

    pub fn connections(&self) -> usize {
        self.conns.iter().filter(|conn| !conn.dead).count()
    }

    /// Последняя ошибка записи автосохранения.
    pub fn save_error(&self) -> Option<&str> {
        self.save_error.as_deref()
    }

    /// Принять новое соединение.
    pub fn accept(&mut self, link: Box<dyn Transport>, now: u64) {
        self.now = now;
        let id = self.next_conn;
        self.next_conn += 1;
        let mut conn = Conn {
            id,
            link,
            player: None,
            opened: now,
            heard: now,
            pinged: now,
            limiter: RateLimiter::new(self.config.limits.rate, self.config.limits.burst, now),
            strikes: 0,
            dead: false,
            quiet: false,
        };
        if self.connections() >= self.config.limits.max_connections {
            reject(&mut conn, Reject::Full, "room is full");
        }
        self.conns.push(conn);
    }

    /// Продвинуть сервер: прочитать сообщения, проверить сроки, дать ходить ботам,
    /// отправить накопленное. Возвращает, была ли работа (чтобы цикл не спал зря).
    pub fn poll(&mut self, now: u64) -> bool {
        self.now = now.max(self.now);
        let mut busy = self.read_all();
        self.check_connections();
        busy |= self.advance_stage();
        self.reap();
        for conn in &mut self.conns {
            if conn.link.flush().is_err() {
                conn.dead = true;
            }
        }
        self.reap();
        self.autosave(false);
        busy
    }

    /// Остановить сервер: всем сообщить, сохранить партию.
    pub fn shutdown(&mut self, now: u64) {
        self.now = now.max(self.now);
        for conn in &mut self.conns {
            reject(
                conn,
                Reject::Shutdown,
                "the server stopped; the game is saved",
            );
        }
        self.conns.clear();
        self.autosave(true);
    }

    // ---- соединения ----

    fn read_all(&mut self) -> bool {
        let mut busy = false;
        for index in 0..self.conns.len() {
            for _ in 0..64 {
                let conn = &mut self.conns[index];
                if conn.dead {
                    break;
                }
                match conn.link.recv() {
                    Ok(Some(payload)) => {
                        busy = true;
                        conn.heard = self.now;
                        self.on_payload(index, &payload);
                    }
                    Ok(None) => break,
                    Err(LinkError::Frame(error)) => {
                        reject(conn, Reject::Violation, &error.to_string());
                        break;
                    }
                    Err(_) => {
                        conn.dead = true;
                        break;
                    }
                }
            }
        }
        busy
    }

    fn check_connections(&mut self) {
        let limits = self.config.limits.clone();
        let now = self.now;
        for conn in &mut self.conns {
            if conn.dead {
                continue;
            }
            if conn.player.is_none() && now.saturating_sub(conn.opened) > limits.handshake_ms {
                reject(conn, Reject::Handshake, "no hello in time");
            } else if now.saturating_sub(conn.heard) > limits.idle_ms {
                reject(conn, Reject::Timeout, "no answer in time");
            } else if conn.player.is_some() && now.saturating_sub(conn.pinged) >= limits.ping_ms {
                conn.pinged = now;
                send(conn, &ServerMsg::Ping { id: now });
            }
        }
    }

    /// Убрать закрытые соединения; уход игрока обрабатывается здесь.
    fn reap(&mut self) {
        while let Some(index) = self.conns.iter().position(|conn| conn.dead) {
            let mut conn = self.conns.swap_remove(index);
            conn.link.close();
            if conn.quiet {
                continue;
            }
            let Some(player) = conn.player else {
                continue;
            };
            let Some(record) = self.players.iter_mut().find(|p| p.id == player) else {
                continue;
            };
            if record.conn != Some(conn.id) {
                continue;
            }
            record.conn = None;
            self.player_left(player);
        }
    }

    fn conn_mut(&mut self, id: u64) -> Option<&mut Conn> {
        self.conns
            .iter_mut()
            .find(|conn| conn.id == id && !conn.dead)
    }

    fn send_to_player(&mut self, player: PlayerId, message: &ServerMsg) {
        let conn = self
            .players
            .iter()
            .find(|p| p.id == player)
            .and_then(|p| p.conn);
        if let Some(conn) = conn.and_then(|id| self.conn_mut(id)) {
            send(conn, message);
        }
    }

    fn broadcast(&mut self, message: &ServerMsg) {
        let payload = protocol::encode(message);
        for conn in &mut self.conns {
            if conn.player.is_some() && !conn.dead {
                send_raw(conn, &payload);
            }
        }
    }

    fn on_payload(&mut self, index: usize, payload: &[u8]) {
        let now = self.now;
        let max_strikes = self.config.limits.max_strikes;
        let conn = &mut self.conns[index];
        if !conn.limiter.allow(now) {
            conn.strikes += 1;
            if conn.strikes > max_strikes {
                reject(conn, Reject::Violation, "too many messages");
            }
            return;
        }
        let message: ClientMsg = match protocol::decode(payload) {
            Ok(message) => message,
            Err(error) => {
                conn.strikes += 1;
                if conn.player.is_none() || conn.strikes > max_strikes {
                    reject(conn, Reject::Violation, "malformed message");
                } else {
                    send(conn, &error_msg("malformed", &error));
                }
                return;
            }
        };
        let conn_id = conn.id;
        match (conn.player, message) {
            (None, ClientMsg::Hello(hello)) => self.on_hello(conn_id, hello),
            (None, _) => reject(conn, Reject::Handshake, "say hello first"),
            (Some(_), ClientMsg::Hello(_)) => send(conn, &error_msg("phase", "already greeted")),
            (Some(_), ClientMsg::Ping { id }) => send(conn, &ServerMsg::Pong { id }),
            (Some(_), ClientMsg::Pong { .. }) => {}
            (Some(_), ClientMsg::Bye) => conn.dead = true,
            (Some(player), message) => self.on_message(player, message),
        }
    }

    // ---- рукопожатие ----

    fn on_hello(&mut self, conn_id: u64, hello: Hello) {
        let check = self.check_hello(&hello);
        let Some(conn) = self.conn_mut(conn_id) else {
            return;
        };
        if let Err((reason, message)) = check {
            reject(conn, reason, &message);
            return;
        }
        let is_host = hello.host_key.is_some();
        // Возврат по токену или по ключу хозяина.
        let known = self
            .players
            .iter()
            .find(|player| {
                hello
                    .token
                    .as_deref()
                    .is_some_and(|token| secret_eq(&player.token, token))
                    || (is_host && player.host)
            })
            .map(|player| player.id);
        if let Some(player) = known {
            self.reattach(conn_id, player);
            return;
        }
        if self.in_game() {
            let (reason, message) = if hello.token.is_some() {
                (Reject::Token, "unknown seat token")
            } else {
                (Reject::Started, "the game has started")
            };
            if let Some(conn) = self.conn_mut(conn_id) {
                reject(conn, reason, message);
            }
            return;
        }
        let id = self.next_player;
        self.next_player += 1;
        let fallback = format!("Player {id}");
        let mut name = sanitize_name(&hello.name, &fallback);
        if self.players.iter().any(|p| p.name == name) {
            name = sanitize_name(&format!("{name} {id}"), &fallback);
        }
        if let Stage::Lobby(lobby) = &mut self.stage {
            lobby.add_member(id, name.clone(), is_host);
        }
        let token = new_token();
        self.players.push(Player {
            id,
            name: name.clone(),
            token: token.clone(),
            host: is_host,
            conn: Some(conn_id),
        });
        if let Some(conn) = self.conn_mut(conn_id) {
            conn.player = Some(id);
            send(conn, &welcome(token, is_host, id));
        }
        self.broadcast(&ServerMsg::Notice {
            kind: NoticeKind::Joined,
            seat: None,
            name,
        });
        self.broadcast_lobby();
    }

    fn check_hello(&self, hello: &Hello) -> Result<(), (Reject, String)> {
        if hello.protocol != PROTOCOL_VERSION {
            return Err((
                Reject::Protocol,
                format!(
                    "protocol {} here, {} on the server",
                    hello.protocol, PROTOCOL_VERSION
                ),
            ));
        }
        if hello.core_version != stars_core::VERSION {
            return Err((
                Reject::CoreVersion,
                format!(
                    "rules core {} here, {} on the server",
                    hello.core_version,
                    stars_core::VERSION
                ),
            ));
        }
        if hello.content_hash != protocol::content_hash() {
            return Err((Reject::Content, "game data differ from the server's".into()));
        }
        if let Some(password) = &self.config.password
            && !hello
                .password
                .as_deref()
                .is_some_and(|given| secret_eq(password, given))
        {
            return Err((Reject::Password, "wrong room password".into()));
        }
        if let Some(key) = &hello.host_key
            && !self
                .config
                .host_key
                .as_deref()
                .is_some_and(|host| secret_eq(host, key))
        {
            return Err((Reject::Password, "wrong host key".into()));
        }
        Ok(())
    }

    /// Игрок вернулся: старое соединение вытесняется, место снова его.
    fn reattach(&mut self, conn_id: u64, player: PlayerId) {
        let Some(index) = self.players.iter().position(|p| p.id == player) else {
            return;
        };
        if let Some(old) = self.players[index].conn.take()
            && let Some(conn) = self.conn_mut(old)
        {
            conn.quiet = true;
            reject(conn, Reject::Replaced, "connected from elsewhere");
        }
        self.players[index].conn = Some(conn_id);
        let record = self.players[index].clone();
        if let Some(conn) = self.conn_mut(conn_id) {
            conn.player = Some(player);
            send(conn, &welcome(record.token.clone(), record.host, player));
        }
        if let Stage::Lobby(lobby) = &mut self.stage {
            if lobby.member(player).is_none() {
                lobby.add_member(player, record.name.clone(), record.host);
            }
            self.broadcast_lobby();
            return;
        }
        let returned = match &mut self.stage {
            Stage::Game(game) => game
                .seats
                .iter()
                .position(|seat| seat.owner == Owner::Human(player))
                .map(|seat| {
                    let slot = &mut game.seats[seat];
                    slot.bot = None;
                    (seat, slot.away_since.take().is_some())
                }),
            Stage::Lobby(_) => None,
        };
        if let Some((seat, was_away)) = returned {
            self.sync(seat);
            if was_away {
                self.broadcast(&ServerMsg::Notice {
                    kind: NoticeKind::Returned,
                    seat: Some(seat_u8(seat)),
                    name: record.name,
                });
            }
        }
        self.broadcast_presence();
        self.broadcast_timers();
    }

    /// Игрок пропал со связи (или ушёл сам).
    fn player_left(&mut self, player: PlayerId) {
        let name = self
            .players
            .iter()
            .find(|p| p.id == player)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let now = self.now;
        if let Stage::Lobby(lobby) = &mut self.stage {
            // В лобби место не держится: вернувшийся садится заново.
            lobby.remove_member(player);
            self.players.retain(|p| p.id != player);
            self.broadcast(&ServerMsg::Notice {
                kind: NoticeKind::Left,
                seat: None,
                name,
            });
            self.broadcast_lobby();
            return;
        }
        let seat = match &mut self.stage {
            Stage::Game(game) => game
                .seats
                .iter()
                .position(|seat| seat.owner == Owner::Human(player))
                .inspect(|&seat| game.seats[seat].away_since = Some(now)),
            Stage::Lobby(_) => None,
        };
        if let Some(seat) = seat {
            self.broadcast(&ServerMsg::Notice {
                kind: NoticeKind::Left,
                seat: Some(seat_u8(seat)),
                name,
            });
            self.broadcast_presence();
            self.broadcast_timers();
        }
    }

    // ---- лобби ----

    fn broadcast_lobby(&mut self) {
        let Stage::Lobby(lobby) = &self.stage else {
            return;
        };
        let views: Vec<(PlayerId, ServerMsg)> = lobby
            .members()
            .iter()
            .map(|member| {
                (
                    member.id,
                    ServerMsg::Lobby {
                        lobby: Box::new(lobby.view(member.id)),
                    },
                )
            })
            .collect();
        for (player, message) in views {
            self.send_to_player(player, &message);
        }
    }

    fn on_message(&mut self, player: PlayerId, message: ClientMsg) {
        if self.in_game() {
            match message {
                ClientMsg::Submit { serial, command } => {
                    self.on_submit(player, serial, Reply::Command(command));
                }
                ClientMsg::RestartOrder { serial } => {
                    self.on_submit(player, serial, Reply::Restart);
                }
                ClientMsg::Undo { serial } => self.on_submit(player, serial, Reply::Undo),
                _ => self.send_to_player(player, &error_msg("phase", "the game is running")),
            }
            return;
        }
        let result = match message {
            ClientMsg::Start => {
                if self.lobby(|lobby| Ok(lobby.is_host(player))) == Ok(true) {
                    self.start_game()
                } else {
                    Err(LobbyError::NotHost)
                }
            }
            ClientMsg::Kick { seat } => {
                self.lobby(|lobby| lobby.kick(player, seat)).map(|kicked| {
                    self.kick(kicked);
                })
            }
            ClientMsg::Configure { settings } => {
                let result = self.lobby(|lobby| lobby.configure(player, settings.clone()));
                if result.is_ok() {
                    self.settings = settings;
                }
                result
            }
            ClientMsg::TakeSeat { seat } => self.lobby(|lobby| lobby.take_seat(player, seat)),
            ClientMsg::LeaveSeat => self.lobby(|lobby| lobby.leave_seat(player)),
            ClientMsg::SetFaction { faction } => {
                self.lobby(|lobby| lobby.set_faction(player, faction))
            }
            ClientMsg::SetReady { ready } => self.lobby(|lobby| lobby.set_ready(player, ready)),
            ClientMsg::SetSeat { seat, occupant } => {
                self.lobby(|lobby| lobby.set_seat(player, seat, occupant))
            }
            ClientMsg::AssignFaction {
                seat,
                faction,
                locked,
            } => self.lobby(|lobby| lobby.assign_faction(player, seat, faction, locked)),
            ClientMsg::Submit { .. } | ClientMsg::RestartOrder { .. } | ClientMsg::Undo { .. } => {
                self.send_to_player(player, &error_msg("phase", "the game has not started"));
                return;
            }
            ClientMsg::Hello(_)
            | ClientMsg::Ping { .. }
            | ClientMsg::Pong { .. }
            | ClientMsg::Bye => return,
        };
        match result {
            Ok(()) => self.broadcast_lobby(),
            Err(error) => {
                self.send_to_player(player, &error_msg(&error.kind(), &error.to_string()));
            }
        }
    }

    fn lobby<T>(
        &mut self,
        action: impl FnOnce(&mut Lobby) -> Result<T, LobbyError>,
    ) -> Result<T, LobbyError> {
        match &mut self.stage {
            Stage::Lobby(lobby) => action(lobby),
            Stage::Game(_) => Err(LobbyError::CannotStart("started")),
        }
    }

    fn kick(&mut self, player: PlayerId) {
        let Some(index) = self.players.iter().position(|p| p.id == player) else {
            return;
        };
        let record = self.players.remove(index);
        if let Some(conn) = record.conn.and_then(|id| self.conn_mut(id)) {
            conn.quiet = true;
            reject(conn, Reject::Kicked, "removed by the host");
        }
        self.broadcast(&ServerMsg::Notice {
            kind: NoticeKind::Kicked,
            seat: None,
            name: record.name,
        });
    }

    /// Начать партию по лобби. Игроки без места отключаются: партия уже без них.
    fn start_game(&mut self) -> Result<(), LobbyError> {
        let Stage::Lobby(lobby) = &self.stage else {
            return Ok(());
        };
        let seed = self.settings.seed.unwrap_or_else(random_u64);
        let plan = lobby.plan(seed)?;
        let controllers = plan.seats.iter().map(|_| Controller::External).collect();
        let session = Session::start(self.content.clone(), plan.config.clone(), controllers)
            .map_err(|error| LobbyError::BadSettings(error.to_string()))?;
        let reserve = self
            .settings
            .timer
            .map_or(0, |timer| u64::from(timer.reserve_secs) * 1000);
        let seats = plan
            .seats
            .iter()
            .enumerate()
            .map(|(index, planned)| {
                let (owner, bot) = match *planned {
                    PlannedSeat::Human(player) => (Owner::Human(player), None),
                    PlannedSeat::Bot(kind) => (
                        Owner::Bot(kind),
                        Some(Bot(kind.create(&self.content, seed, seat_u8(index)))),
                    ),
                };
                MatchSeat {
                    owner,
                    bot,
                    away_since: None,
                    issued: None,
                    reserve_ms: reserve,
                }
            })
            .collect::<Vec<_>>();
        let seated: Vec<PlayerId> = plan
            .seats
            .iter()
            .filter_map(|seat| match seat {
                PlannedSeat::Human(player) => Some(*player),
                PlannedSeat::Bot(_) => None,
            })
            .collect();
        // Игроки без места: партия идёт без них.
        let unseated: Vec<PlayerId> = self
            .players
            .iter()
            .map(|p| p.id)
            .filter(|id| !seated.contains(id))
            .collect();
        for player in unseated {
            let index = self.players.iter().position(|p| p.id == player);
            if let Some(record) = index.map(|index| self.players.remove(index))
                && let Some(conn) = record.conn.and_then(|id| self.conn_mut(id))
            {
                conn.quiet = true;
                reject(conn, Reject::Started, "the game started without you");
            }
        }
        let now = self.now;
        self.stage = Stage::Game(Box::new(Match {
            session,
            seats,
            last_bot_move: now,
            dirty: true,
            last_save: 0,
            finished_saved: false,
        }));
        self.refresh_requests(None);
        let count = self.seat_count();
        for seat in 0..count {
            self.sync(seat);
        }
        self.broadcast_presence();
        self.broadcast_timers();
        Ok(())
    }

    fn seat_count(&self) -> usize {
        match &self.stage {
            Stage::Game(game) => game.seats.len(),
            Stage::Lobby(_) => 0,
        }
    }

    // ---- партия ----

    fn status(session: &Session, seat: Seat) -> SeatStatus {
        let to_move = match session.game().pending() {
            Pending::Decisions(requests) => requests.iter().map(|r| r.seat.0).collect(),
            Pending::GameOver => Vec::new(),
        };
        SeatStatus {
            finished: session.is_finished(),
            you_to_move: to_move.contains(&seat.0),
            to_move,
            can_restart_order: session.can_restart_order(seat),
            can_undo: session.can_undo(seat),
            final_options: session.final_options(seat),
        }
    }

    /// Полное положение места его человеку (если он на связи).
    fn sync(&mut self, seat: usize) {
        let Stage::Game(game) = &mut self.stage else {
            return;
        };
        let Owner::Human(player) = game.seats[seat].owner else {
            return;
        };
        let place = Seat(seat_u8(seat));
        let events = game.session.take_events(place);
        let message = ServerMsg::Sync {
            seat: place.0,
            events,
            view: Box::new(game.session.view(place)),
            request: game.seats[seat].issued.as_ref().map(|i| i.request.clone()),
            serial: game.seats[seat].issued.as_ref().map_or(0, |i| i.serial),
            status: Self::status(&game.session, place),
        };
        self.send_to_player(player, &message);
    }

    /// Сверить выданные запросы с ядром: новый или изменившийся запрос получает новый номер
    /// и запускает часы. `actor` — место, которое только что ответило: его запрос
    /// выдаётся заново, даже если совпал с прежним.
    fn refresh_requests(&mut self, actor: Option<usize>) {
        let now = self.now;
        let timer = self.settings.timer;
        let Stage::Game(game) = &mut self.stage else {
            return;
        };
        for (index, slot) in game.seats.iter_mut().enumerate() {
            let request = game.session.request(Seat(seat_u8(index)));
            let same = match (&slot.issued, &request) {
                (Some(issued), Some(request)) => &issued.request == request,
                (None, None) => true,
                _ => false,
            };
            if same && actor != Some(index) {
                continue;
            }
            // Часы: время сверх положенного на решение уходит из запаса.
            if let (Some(issued), Some(timer)) = (&slot.issued, timer)
                && matches!(slot.owner, Owner::Human(_))
                && slot.bot.is_none()
            {
                let used = now.saturating_sub(issued.at);
                let allowed = u64::from(timer.decision_secs) * 1000;
                slot.reserve_ms = slot.reserve_ms.saturating_sub(used.saturating_sub(allowed));
            }
            slot.issued = request.map(|request| {
                self.serial += 1;
                Issued {
                    serial: self.serial,
                    request,
                    at: now,
                }
            });
        }
    }

    /// После команды или возврата приказа: новые запросы, события и вид каждому месту.
    fn after_change(&mut self, actor: Option<usize>) {
        self.refresh_requests(actor);
        let Stage::Game(game) = &mut self.stage else {
            return;
        };
        game.dirty = true;
        let mut outgoing = Vec::new();
        for (index, slot) in game.seats.iter().enumerate() {
            let place = Seat(seat_u8(index));
            let events = game.session.take_events(place);
            if let Owner::Human(player) = slot.owner {
                outgoing.push((
                    player,
                    ServerMsg::Update {
                        events,
                        view: Box::new(game.session.view(place)),
                        request: slot.issued.as_ref().map(|i| i.request.clone()),
                        serial: slot.issued.as_ref().map_or(0, |i| i.serial),
                        status: Self::status(&game.session, place),
                    },
                ));
            }
        }
        game.session.take_public_events();
        for (player, message) in outgoing {
            let connected = self
                .players
                .iter()
                .any(|p| p.id == player && p.conn.is_some());
            if connected {
                self.send_to_player(player, &message);
            }
        }
        self.broadcast_timers();
        if self.is_finished() {
            self.autosave(true);
        }
    }

    /// Ответ человека на открытый запрос: команда, отмена последнего действия или
    /// просьба начать приказ заново.
    fn on_submit(&mut self, player: PlayerId, serial: u64, reply: Reply) {
        let Stage::Game(game) = &mut self.stage else {
            return;
        };
        let Some(seat) = game
            .seats
            .iter()
            .position(|slot| slot.owner == Owner::Human(player))
        else {
            self.send_to_player(player, &error_msg("phase", "no seat"));
            return;
        };
        let current = game.seats[seat].issued.as_ref().map(|i| i.serial);
        if current != Some(serial) {
            self.send_to_player(
                player,
                &error_msg("stale", "this decision is no longer open"),
            );
            return;
        }
        let place = Seat(seat_u8(seat));
        let result = match reply {
            Reply::Command(command) => game
                .session
                .submit(place, command)
                .map(|_| ())
                .map_err(|error| error_msg("rule", &error.to_string())),
            Reply::Restart => game
                .session
                .restart_order(place)
                .map(|_| ())
                .map_err(|error| error_msg("no_restart", &error.to_string())),
            Reply::Undo => game
                .session
                .undo(place)
                .map(|_| ())
                .map_err(|error| error_msg("no_undo", &error.to_string())),
        };
        match result {
            Ok(()) => self.after_change(Some(seat)),
            Err(message) => self.send_to_player(player, &message),
        }
    }

    fn advance_stage(&mut self) -> bool {
        let now = self.now;
        match &mut self.stage {
            Stage::Lobby(lobby) => {
                if self.config.autostart && lobby.blocker().is_none() {
                    let _ = self.start_game();
                    return true;
                }
                false
            }
            Stage::Game(_) => {
                self.check_absent(now);
                self.check_timers(now) || self.bot_move(now)
            }
        }
    }

    /// Отключившийся дольше срока ожидания: за него ходит бот, пока он не вернётся.
    fn check_absent(&mut self, now: u64) {
        let grace = u64::from(self.settings.grace_secs) * 1000;
        let takeover = self.settings.takeover.0;
        let Stage::Game(game) = &mut self.stage else {
            return;
        };
        let seed = game.session.config().seed;
        let mut took = Vec::new();
        for (index, slot) in game.seats.iter_mut().enumerate() {
            if slot.bot.is_none()
                && let Some(since) = slot.away_since
                && now.saturating_sub(since) >= grace
            {
                let seat = seat_u8(index);
                let made = decisions_of(game.session.log(), Seat(seat));
                slot.bot = Some(Bot(takeover.resume(&self.content, seed, seat, made)));
                took.push(index);
            }
        }
        for seat in took {
            let name = self.seat_name(seat);
            self.broadcast(&ServerMsg::Notice {
                kind: NoticeKind::BotTookOver,
                seat: Some(seat_u8(seat)),
                name,
            });
            self.broadcast_presence();
            self.broadcast_timers();
        }
    }

    /// Истекли часы человека: за это решение отвечает бот подмены.
    fn check_timers(&mut self, now: u64) -> bool {
        let Some(timer) = self.settings.timer else {
            return false;
        };
        let takeover = self.settings.takeover.0;
        let allowed = u64::from(timer.decision_secs) * 1000;
        let Stage::Game(game) = &mut self.stage else {
            return false;
        };
        let expired = game.seats.iter().position(|slot| {
            matches!(slot.owner, Owner::Human(_))
                && slot.bot.is_none()
                && slot
                    .issued
                    .as_ref()
                    .is_some_and(|issued| now >= issued.at + allowed + slot.reserve_ms)
        });
        let Some(index) = expired else {
            return false;
        };
        let seat = seat_u8(index);
        let seed = game.session.config().seed;
        let made = decisions_of(game.session.log(), Seat(seat));
        let mut bot = takeover.resume(&self.content, seed, seat, made);
        let request = game.seats[index]
            .issued
            .clone()
            .expect("checked above")
            .request;
        game.seats[index].reserve_ms = 0;
        // Часы уже учтены: запаса больше нет.
        game.seats[index].issued.as_mut().expect("checked above").at = now;
        let view = game.session.view(Seat(seat));
        let command = legal_answer(bot.decide(&request, &view), &request);
        if game.session.submit(Seat(seat), command).is_err() {
            return false;
        }
        let name = self.seat_name(index);
        self.broadcast(&ServerMsg::Notice {
            kind: NoticeKind::TimerExpired,
            seat: Some(seat),
            name,
        });
        self.after_change(Some(index));
        true
    }

    /// Один ход бота, если ждут бота и пауза прошла.
    fn bot_move(&mut self, now: u64) -> bool {
        let pace = self.config.bot_pace_ms;
        let Stage::Game(game) = &mut self.stage else {
            return false;
        };
        if now.saturating_sub(game.last_bot_move) < pace {
            return false;
        }
        let Some((index, request)) = game.seats.iter().enumerate().find_map(|(index, slot)| {
            let issued = slot.issued.as_ref()?;
            slot.bot.as_ref()?;
            Some((index, issued.request.clone()))
        }) else {
            return false;
        };
        let seat = Seat(seat_u8(index));
        let view = game.session.view(seat);
        let bot = game.seats[index].bot.as_mut().expect("found above");
        let command = legal_answer(bot.0.decide(&request, &view), &request);
        if game.session.submit(seat, command).is_err() {
            return false;
        }
        game.last_bot_move = now;
        self.after_change(Some(index));
        true
    }

    fn seat_name(&self, seat: usize) -> String {
        let Stage::Game(game) = &self.stage else {
            return String::new();
        };
        match game.seats[seat].owner {
            Owner::Human(player) => self
                .players
                .iter()
                .find(|p| p.id == player)
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            Owner::Bot(kind) => kind.to_string(),
        }
    }

    fn presence(&self) -> Vec<PresenceView> {
        let Stage::Game(game) = &self.stage else {
            return Vec::new();
        };
        game.seats
            .iter()
            .enumerate()
            .map(|(index, slot)| match slot.owner {
                Owner::Human(player) => {
                    let record = self.players.iter().find(|p| p.id == player);
                    PresenceView {
                        seat: seat_u8(index),
                        name: record.map(|p| p.name.clone()),
                        human: true,
                        connected: record.is_some_and(|p| p.conn.is_some()),
                        bot: slot.bot.as_ref().map(|_| self.settings.takeover),
                    }
                }
                Owner::Bot(kind) => PresenceView {
                    seat: seat_u8(index),
                    name: None,
                    human: false,
                    connected: false,
                    bot: Some(BotName(kind)),
                },
            })
            .collect()
    }

    fn broadcast_presence(&mut self) {
        let seats = self.presence();
        self.broadcast(&ServerMsg::Presence { seats });
    }

    fn timers(&self) -> Vec<TimerView> {
        let (Some(timer), Stage::Game(game)) = (self.settings.timer, &self.stage) else {
            return Vec::new();
        };
        let allowed = u64::from(timer.decision_secs) * 1000;
        game.seats
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let issued = slot.issued.as_ref()?;
                if !matches!(slot.owner, Owner::Human(_)) || slot.bot.is_some() {
                    return None;
                }
                let used = self.now.saturating_sub(issued.at);
                Some(TimerView {
                    seat: seat_u8(index),
                    turn_ms: allowed.saturating_sub(used),
                    reserve_ms: slot.reserve_ms.saturating_sub(used.saturating_sub(allowed)),
                })
            })
            .collect()
    }

    fn broadcast_timers(&mut self) {
        if self.settings.timer.is_none() {
            return;
        }
        let timers = self.timers();
        self.broadcast(&ServerMsg::Timers { timers });
    }

    // ---- сохранение ----

    /// Сохранение партии сервера (только когда партия идёт).
    pub fn net_save(&self) -> Option<NetSave> {
        let Stage::Game(game) = &self.stage else {
            return None;
        };
        let seats = game
            .seats
            .iter()
            .map(|slot| SavedSeat {
                player: match slot.owner {
                    Owner::Human(player) => Some(player),
                    Owner::Bot(_) => None,
                },
                bot: match slot.owner {
                    Owner::Bot(kind) => Some(BotName(kind)),
                    Owner::Human(_) => None,
                },
                reserve_ms: slot.reserve_ms,
            })
            .collect();
        let players = self
            .players
            .iter()
            .map(|p| SavedPlayer {
                id: p.id,
                name: p.name.clone(),
                token: p.token.clone(),
                host: p.host,
            })
            .collect();
        Some(NetSave {
            format: NET_SAVE_FORMAT,
            settings: self.settings.clone(),
            players,
            seats,
            game: game.session.save(),
        })
    }

    fn autosave(&mut self, force: bool) {
        let Some(path) = self.config.autosave.clone() else {
            return;
        };
        let interval = self.config.limits.autosave_ms;
        let now = self.now;
        let Stage::Game(game) = &mut self.stage else {
            return;
        };
        let finished = game.session.is_finished();
        if finished && game.finished_saved {
            return;
        }
        let due = game.dirty && now.saturating_sub(game.last_save) >= interval;
        if !(force || due) {
            return;
        }
        game.dirty = false;
        game.last_save = now;
        game.finished_saved = finished;
        let save = self.net_save().expect("in game");
        let bytes = serde_json::to_vec_pretty(&save).expect("saves serialize");
        self.save_error = write_atomic(&path, &bytes).err().map(|e| e.to_string());
    }
}

/// Команда бота, если она среди вариантов; иначе первый вариант.
fn legal_answer(command: Command, request: &DecisionRequest) -> Command {
    if request.options.contains(&command) {
        command
    } else {
        request.options[0].clone()
    }
}

fn welcome(token: String, host: bool, player: PlayerId) -> ServerMsg {
    ServerMsg::Welcome {
        token,
        host,
        player,
        core_version: stars_core::VERSION.to_owned(),
    }
}

fn error_msg(kind: &str, message: &str) -> ServerMsg {
    ServerMsg::Error {
        kind: kind.to_owned(),
        message: message.to_owned(),
    }
}

fn send(conn: &mut Conn, message: &ServerMsg) {
    send_raw(conn, &protocol::encode(message));
}

fn send_raw(conn: &mut Conn, payload: &[u8]) {
    if conn.dead {
        return;
    }
    if conn.link.send(payload).is_err() {
        conn.dead = true;
    }
}

/// Отказать и закрыть: сообщение уходит, соединение закрывается.
fn reject(conn: &mut Conn, reason: Reject, message: &str) {
    send(
        conn,
        &ServerMsg::Rejected {
            reason,
            message: message.to_owned(),
        },
    );
    let _ = conn.link.flush();
    conn.dead = true;
}

/// Записать файл целиком: сначала во временный, затем переименовать.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Что видно о сервере, работающем в потоке.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerStatus {
    pub in_game: bool,
    pub finished: bool,
    pub connections: usize,
    pub stopped: bool,
    pub save_error: Option<String>,
}

/// Сервер в своём потоке, слушающий порт TCP.
#[derive(Debug)]
pub struct ServerHandle {
    port: u16,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<ServerStatus>>,
    thread: Option<JoinHandle<()>>,
}

impl ServerHandle {
    /// Слушать `bind` (например `0.0.0.0:7777` или `127.0.0.1:0` — свободный порт)
    /// и запустить сервер, который соберёт `build` уже в потоке сервера.
    pub fn spawn(
        bind: &str,
        build: impl FnOnce(u64) -> Result<Server, String> + Send + 'static,
    ) -> Result<Self, String> {
        let listener =
            TcpListener::bind(bind).map_err(|e| format!("cannot listen on {bind}: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(ServerStatus::default()));
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = {
            let stop = stop.clone();
            let status = status.clone();
            std::thread::Builder::new()
                .name("stars-server".into())
                .spawn(move || {
                    let started = Instant::now();
                    let clock = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                    let mut server = match build(clock()) {
                        Ok(server) => {
                            let _ = ready_tx.send(Ok(()));
                            server
                        }
                        Err(error) => {
                            let _ = ready_tx.send(Err(error));
                            return;
                        }
                    };
                    run(&listener, &mut server, &stop, &status, clock);
                })
                .map_err(|e| e.to_string())?
        };
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                port,
                stop,
                status,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => Err("the server thread failed to start".into()),
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn status(&self) -> ServerStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Остановить сервер (с сохранением партии) и дождаться потока.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    listener: &TcpListener,
    server: &mut Server,
    stop: &AtomicBool,
    status: &Mutex<ServerStatus>,
    clock: impl Fn() -> u64,
) {
    let max_out = server.config.limits.max_outbound;
    while !stop.load(Ordering::SeqCst) {
        let now = clock();
        let mut busy = false;
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    busy = true;
                    if let Ok(link) = TcpTransport::new(stream, MAX_CLIENT_FRAME, max_out) {
                        server.accept(Box::new(link), now);
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        busy |= server.poll(now);
        if let Ok(mut shared) = status.lock() {
            *shared = ServerStatus {
                in_game: server.in_game(),
                finished: server.is_finished(),
                connections: server.connections(),
                stopped: false,
                save_error: server.save_error().map(str::to_owned),
            };
        }
        if !busy {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    server.shutdown(clock());
    if let Ok(mut shared) = status.lock() {
        shared.stopped = true;
        shared.connections = 0;
    }
}
