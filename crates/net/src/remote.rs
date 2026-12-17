//! Сетевая партия для моста в Godot: тот же клиент ([`NetClient`]) и сервер в потоке
//! ([`ServerHandle`]), но со строками JSON, как у локальной `StarsSession`. Типов Godot
//! здесь нет: формы ответов проверяются тестами Rust.
//!
//! [`RemoteSession`] отвечает теми же методами, что и локальная сессия (`view`, `request`,
//! `status`, `submit_option`, `restart_order`, `take_events`), поэтому `GameClient`
//! работает с обеими одинаково. Отличие одно: события приходят не в ответе на ход, а пачками
//! с вида партии в [`RemoteSession::take_updates`]. Вид и запрос, которые отдаёт сессия, —
//! те, до которых клиент дочитал пачки: запрос показывается, только когда все пачки
//! перед ним забраны.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use stars_core::content::Content;
use stars_core::event::Event;
use stars_core::view::GameView;

use crate::client::{ClientEvent, ClientLimits, JoinOptions, NetClient, Phase};
use crate::lobby::RoomSettings;
use crate::protocol::{BotName, SeatChoice};
use crate::server::{Limits, NetSave, Server, ServerConfig, ServerHandle};
use crate::util::new_token;

fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("protocol values always serialize")
}

/// Ответ об ошибке в общем виде моста.
pub fn error_json(kind: &str, message: &str) -> String {
    to_json(&json!({"ok": false, "error": {"kind": kind, "message": message}}))
}

fn ok_json() -> String {
    to_json(&json!({"ok": true, "events": []}))
}

/// Пачка событий с видом партии после них.
#[derive(Debug)]
struct Batch {
    events: Vec<Event>,
    view: Box<GameView>,
    sync: bool,
}

/// Клиент сетевой партии со строками JSON.
#[derive(Debug)]
pub struct RemoteSession {
    client: NetClient,
    batches: VecDeque<Batch>,
    /// Вид, до которого дочитаны пачки.
    shown: Option<Box<GameView>>,
    /// Сообщения для интерфейса с прошлого опроса.
    notices: Vec<Value>,
}

impl RemoteSession {
    /// Подключиться: `{"address", "port", "name", "password"?, "token"?, "host_key"?}`.
    pub fn connect(options_json: &str) -> Result<Self, String> {
        let options: JoinOptions = serde_json::from_str(options_json).map_err(|e| e.to_string())?;
        if options.address.trim().is_empty() {
            return Err("no address".into());
        }
        Ok(Self::with_client(NetClient::connect(
            options,
            ClientLimits::default(),
        )))
    }

    pub fn with_client(client: NetClient) -> Self {
        Self {
            client,
            batches: VecDeque::new(),
            shown: None,
            notices: Vec::new(),
        }
    }

    pub fn client(&self) -> &NetClient {
        &self.client
    }

    /// Прочитать сеть. Ответ: `{"phase", "lobby_changed", "presence_changed",
    /// "timers_changed", "notices": [...], "closed": null | {"reason", "message"}}`.
    /// Пачки партии остаются в очереди до [`RemoteSession::take_updates`].
    pub fn poll(&mut self) -> String {
        self.client.poll();
        let mut lobby = false;
        let mut presence = false;
        let mut timers = false;
        let mut closed = Value::Null;
        for event in self.client.take_events() {
            match event {
                ClientEvent::Update { events, view, sync } => {
                    if self.shown.is_none() {
                        self.shown = Some(view.clone());
                    }
                    self.batches.push_back(Batch { events, view, sync });
                }
                ClientEvent::Lobby => lobby = true,
                ClientEvent::Presence => presence = true,
                ClientEvent::Timers => timers = true,
                ClientEvent::Welcome { host } => {
                    self.notices.push(json!({"kind": "welcome", "host": host}));
                }
                ClientEvent::Notice { kind, seat, name } => {
                    self.notices
                        .push(json!({"kind": kind, "seat": seat, "name": name}));
                }
                ClientEvent::Error { kind, message } => {
                    self.notices
                        .push(json!({"kind": "error", "error": kind, "message": message}));
                }
                ClientEvent::ConnectionLost => {
                    self.notices.push(json!({"kind": "connection_lost"}))
                }
                ClientEvent::Reconnected => self.notices.push(json!({"kind": "reconnected"})),
                ClientEvent::Closed { reason, message } => {
                    // Причина пустой строкой, если её нет (связь просто пропала).
                    let reason = reason.map(|r| r.to_string()).unwrap_or_default();
                    closed = json!({"reason": reason, "message": message});
                    self.notices
                        .push(json!({"kind": "closed", "reason": reason, "message": message}));
                }
            }
        }
        let notices = std::mem::take(&mut self.notices);
        to_json(&json!({
            "phase": self.client.phase(),
            "lobby_changed": lobby,
            "presence_changed": presence,
            "timers_changed": timers,
            "notices": notices,
            "closed": closed,
        }))
    }

    /// Забрать пачки партии: `[{"events": [...], "view": {...}, "sync": bool}]`.
    pub fn take_updates(&mut self) -> String {
        let batches: Vec<Value> = self
            .batches
            .drain(..)
            .map(|batch| {
                self.shown = Some(batch.view.clone());
                json!({"events": batch.events, "view": batch.view, "sync": batch.sync})
            })
            .collect();
        to_json(&batches)
    }

    pub fn phase(&self) -> Phase {
        self.client.phase()
    }

    pub fn is_started(&self) -> bool {
        self.shown.is_some()
    }

    pub fn human_seat(&self) -> i64 {
        self.client.seat().map_or(-1, i64::from)
    }

    /// Вид партии, до которого дочитаны пачки, или `null`.
    pub fn view(&self) -> String {
        to_json(&self.shown)
    }

    /// Открытый запрос решения, когда все пачки перед ним забраны и ответ не в пути.
    pub fn request(&self) -> String {
        if self.batches.is_empty() {
            to_json(&self.client.request())
        } else {
            "null".into()
        }
    }

    /// `{"finished", "human_to_move", "bot_to_move", "others_to_move", "human",
    /// "can_restart_order", "can_undo", "final_options", "serial", "phase"}`. `bot_to_move` всегда `false`: боты ходят
    /// на сервере.
    pub fn status(&self) -> String {
        let caught_up = self.batches.is_empty();
        let status = self.client.status();
        let seat = self.client.seat();
        let finished = caught_up && self.shown.as_ref().is_some_and(|view| view.finished);
        let others = status.is_some_and(|s| s.to_move.iter().any(|&m| Some(m) != seat));
        to_json(&json!({
            "finished": finished,
            "human_to_move": caught_up && self.client.request().is_some(),
            "bot_to_move": false,
            "others_to_move": caught_up && others,
            "human": seat,
            "can_restart_order": caught_up && status.is_some_and(|s| s.can_restart_order),
            "can_undo": caught_up && status.is_some_and(|s| s.can_undo),
            "final_options": status.filter(|_| caught_up).map(|s| s.final_options.clone()).unwrap_or_default(),
            "serial": self.client.serial(),
            "phase": self.client.phase(),
        }))
    }

    /// События приходят пачками в [`RemoteSession::take_updates`]; здесь всегда пусто.
    pub fn take_events(&self) -> String {
        "[]".into()
    }

    fn answer(result: Result<(), String>, kind: &str) -> String {
        match result {
            Ok(()) => ok_json(),
            Err(message) => error_json(kind, &message),
        }
    }

    /// Ответ вариантом открытого запроса. `{"ok": true, "events": []}`: события придут
    /// пачкой с сервера.
    pub fn submit_option(&mut self, index: i64) -> String {
        if !self.batches.is_empty() {
            return error_json("no_decision", "updates are pending");
        }
        let Ok(index) = usize::try_from(index) else {
            return error_json("index", "negative option index");
        };
        Self::answer(self.client.submit_option(index), "index")
    }

    /// Ответ командой в JSON.
    pub fn submit(&mut self, command_json: &str) -> String {
        match serde_json::from_str(command_json) {
            Ok(command) => Self::answer(self.client.submit(command), "no_decision"),
            Err(error) => error_json("parse", &error.to_string()),
        }
    }

    pub fn restart_order(&mut self) -> String {
        Self::answer(self.client.restart_order(), "no_restart")
    }

    pub fn undo(&mut self) -> String {
        Self::answer(self.client.undo(), "no_undo")
    }

    /// Лобби глазами игрока или `null`.
    pub fn lobby(&self) -> String {
        to_json(&self.client.lobby())
    }

    /// Кто за местами: `[{"seat", "name", "human", "connected", "bot"}]`.
    pub fn presence(&self) -> String {
        to_json(&self.client.presence())
    }

    /// Часы хода на сейчас: `[{"seat", "turn_ms", "reserve_ms"}]`.
    pub fn timers(&self) -> String {
        to_json(&self.client.timers())
    }

    pub fn token(&self) -> String {
        self.client.token().unwrap_or_default().to_owned()
    }

    pub fn is_host(&self) -> bool {
        self.client.is_host()
    }

    /// Действие в лобби: `{"action": "take_seat"|"leave_seat"|"set_faction"|"set_ready"|
    /// "configure"|"set_seat"|"assign_faction"|"kick"|"start", ...поля сообщения}`.
    /// Поля — как у сообщений клиента в `docs/network.md`.
    pub fn lobby_action(&mut self, action_json: &str) -> String {
        let mut value: Value = match serde_json::from_str(action_json) {
            Ok(value) => value,
            Err(error) => return error_json("parse", &error.to_string()),
        };
        let Some(action) = value
            .as_object_mut()
            .and_then(|object| object.remove("action"))
            .and_then(|action| action.as_str().map(str::to_owned))
        else {
            return error_json("parse", "no action");
        };
        let allowed = [
            "take_seat",
            "leave_seat",
            "set_faction",
            "set_ready",
            "configure",
            "set_seat",
            "assign_faction",
            "kick",
            "start",
        ];
        if !allowed.contains(&action.as_str()) {
            return error_json("parse", "unknown action");
        }
        let unit = value.as_object().is_some_and(serde_json::Map::is_empty);
        let message = if unit {
            json!({"msg": action})
        } else {
            json!({"msg": action, "data": value})
        };
        match serde_json::from_value(message) {
            Ok(message) => {
                self.client.send(&message);
                to_json(&json!({"ok": true}))
            }
            Err(error) => error_json("parse", &error.to_string()),
        }
    }

    /// Уйти из партии или лобби.
    pub fn leave(&mut self) {
        self.client.leave();
    }

    /// Оборвать связь без прощания: проверка переподключения.
    pub fn drop_connection(&mut self) {
        self.client.drop_connection();
    }
}

/// Настройки сервера хозяина.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct HostOptions {
    /// Настройки комнаты; при продолжении партии не нужны.
    #[serde(default)]
    room: Option<RoomSettings>,
    /// Порт; 0 — любой свободный.
    #[serde(default)]
    port: u16,
    /// Адрес, который слушать: по умолчанию все сети компьютера.
    #[serde(default)]
    bind: Option<String>,
    #[serde(default)]
    password: Option<String>,
    /// Файл автосохранения сервера.
    #[serde(default)]
    autosave: Option<String>,
    /// Сохранение сервера, из которого продолжить партию.
    #[serde(default)]
    resume: Option<String>,
    #[serde(default)]
    bot_pace_ms: Option<u64>,
}

/// Сервер в процессе игры хозяина.
#[derive(Debug)]
pub struct HostedServer {
    handle: ServerHandle,
    host_key: String,
}

impl HostedServer {
    /// Запустить сервер: `{"room": RoomSettings, "port", "bind"?, "password"?,
    /// "autosave"?, "resume"?, "bot_pace_ms"?}`. С `resume` партия продолжается из файла
    /// сохранения сервера, `room` не нужен.
    pub fn start(content: Arc<Content>, options_json: &str) -> Result<Self, String> {
        let options: HostOptions = serde_json::from_str(options_json).map_err(|e| e.to_string())?;
        let host_key = new_token();
        let config = ServerConfig {
            password: options.password.filter(|p| !p.is_empty()),
            host_key: Some(host_key.clone()),
            autostart: false,
            autosave: options.autosave.map(PathBuf::from),
            bot_pace_ms: options.bot_pace_ms.unwrap_or(300),
            limits: Limits::default(),
        };
        let bind = format!(
            "{}:{}",
            options.bind.as_deref().unwrap_or("0.0.0.0"),
            options.port
        );
        let handle = match options.resume {
            Some(path) => {
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
                let save: NetSave = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                ServerHandle::spawn(&bind, move |now| {
                    Server::resume(content, config, &save, now)
                })?
            }
            None => {
                let room = options.room.ok_or("no room settings")?;
                ServerHandle::spawn(&bind, move |_| Server::new(content, config, room))?
            }
        };
        Ok(Self { handle, host_key })
    }

    pub fn port(&self) -> u16 {
        self.handle.port()
    }

    /// Ключ хозяина для своего клиента.
    pub fn host_key(&self) -> &str {
        &self.host_key
    }

    /// `{"in_game", "finished", "connections", "stopped", "save_error"}`.
    pub fn status(&self) -> String {
        let status = self.handle.status();
        to_json(&json!({
            "in_game": status.in_game,
            "finished": status.finished,
            "connections": status.connections,
            "stopped": status.stopped,
            "save_error": status.save_error,
        }))
    }

    /// Остановить сервер: партия сохраняется, игроки получают сообщение.
    pub fn stop(&mut self) {
        self.handle.stop();
    }
}

/// Выбор места хозяином из строки: `open` или вид бота.
pub fn seat_choice(text: &str) -> Result<SeatChoice, String> {
    match text {
        "open" => Ok(SeatChoice::Open),
        bot => bot
            .parse()
            .map(|kind| SeatChoice::Bot { bot: BotName(kind) }),
    }
}
