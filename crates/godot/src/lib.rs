//! Мост между ядром правил и Godot.
//!
//! Граница намеренно узкая: Godot передаёт команды и получает события строками JSON.
//! Те же сообщения ходят по сети, поэтому одиночная и сетевая игра для клиента выглядят
//! одинаково: `StarsSession` (партия в процессе) и `StarsNetClient` (партия на сервере)
//! отвечают теми же методами. Игровой логики здесь нет и быть не должно; сеть живёт
//! в `stars-net`.

mod host;
mod texts;

use std::sync::{Arc, OnceLock};

use godot::prelude::*;
use stars_core::content::Content;
use stars_core::dice::{DicePool, DieSpec, MAX_DICE};
use stars_core::rng::Rng;

use stars_net::remote::{HostedServer, RemoteSession};

use crate::host::{Host, error_json};

struct StarsExtension;

#[gdextension]
unsafe impl ExtensionLibrary for StarsExtension {}

/// Точка входа в ядро правил из GDScript.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct StarsCore {
    base: Base<RefCounted>,
}

#[godot_api]
impl StarsCore {
    /// Версия ядра правил.
    #[func]
    fn version() -> GString {
        GString::from(stars_core::VERSION)
    }

    /// Бросок боевых кубиков. Возвращает JSON-массив граней, например `["offence","morale"]`.
    /// Нужен только для проверки связки Godot и Rust; уйдёт, когда появится автомат партии.
    #[func]
    fn roll_dice(seed: i64, count: i64) -> GString {
        let count = usize::try_from(count).unwrap_or(0).min(MAX_DICE);
        let mut rng = Rng::from_seed(seed.cast_unsigned());
        let pool = DicePool::roll(count, &DieSpec::standard(), &mut rng);
        let json = serde_json::to_string(pool.dice()).expect("faces always serialize");
        GString::from(json.as_str())
    }
}

/// Данные игры загружаются один раз на процесс.
fn content() -> Arc<Content> {
    static CONTENT: OnceLock<Arc<Content>> = OnceLock::new();
    CONTENT
        .get_or_init(|| Arc::new(Content::builtin().expect("builtin content is valid")))
        .clone()
}

fn gstring(text: &str) -> GString {
    GString::from(text)
}

/// Выполнить вызов ядра, поймав панику: вместо падения — ошибка `internal` в JSON.
fn guarded(call: impl FnOnce() -> String) -> String {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)) {
        Ok(answer) => answer,
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown failure".to_owned());
            godot_error!("rules core failure: {message}");
            error_json("internal", &message)
        }
    }
}

/// Партия для клиента: место человека, боты, события и сохранение. Все методы обмениваются
/// строками JSON; форматы описаны в `docs/client.md`, разбор и сборка — в `host.rs`.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct StarsSession {
    host: Option<Host>,
    base: Base<RefCounted>,
}

impl StarsSession {
    /// Вызов партии. Паника ядра не уходит в движок: клиент получает ошибку `internal`
    /// с понятным текстом и показывает её игроку, подробности остаются в журнале Godot.
    fn with_host(&mut self, call: impl FnOnce(&mut Host) -> String) -> GString {
        match self.host.as_mut() {
            Some(host) => gstring(&guarded(|| call(host))),
            None => gstring(&error_json("no_game", "start or resume a game first")),
        }
    }

    fn install(&mut self, host: Result<Host, String>, kind: &str) -> GString {
        match host {
            Ok(host) => {
                self.host = Some(host);
                gstring(r#"{"ok":true}"#)
            }
            Err(message) => gstring(&error_json(kind, &message)),
        }
    }
}

#[godot_api]
impl StarsSession {
    /// Новая партия. Настройки: `{"seed", "seats": ["human","random"], "setup"?,
    /// "factions"?, "first_player"?}`. Ответ `{"ok": true}` или ошибка.
    #[func]
    fn start(&mut self, config: GString) -> GString {
        let config = config.to_string();
        let host = std::panic::catch_unwind(|| Host::start(content(), &config))
            .unwrap_or_else(|_| Err("internal failure while starting the game".to_owned()));
        self.install(host, "config")
    }

    /// Продолжить партию из строки, которую вернул [`StarsSession::save`].
    #[func]
    fn resume(&mut self, save: GString) -> GString {
        let save = save.to_string();
        let host = std::panic::catch_unwind(|| Host::resume(content(), &save))
            .unwrap_or_else(|_| Err("internal failure while loading the save".to_owned()));
        self.install(host, "save")
    }

    #[func]
    fn is_started(&self) -> bool {
        self.host.is_some()
    }

    /// Место человека или -1, если партии нет.
    #[func]
    fn human_seat(&self) -> i64 {
        self.host
            .as_ref()
            .map_or(-1, |host| i64::from(host.human().0))
    }

    /// Вид партии глазами человека.
    #[func]
    fn view(&mut self) -> GString {
        self.with_host(|host| host.view())
    }

    /// Запрос решения к человеку с перечисленными вариантами или `null`.
    #[func]
    fn request(&mut self) -> GString {
        self.with_host(|host| host.request())
    }

    /// `{"finished", "human_to_move", "bot_to_move", "human"}`.
    #[func]
    fn status(&mut self) -> GString {
        self.with_host(|host| host.status())
    }

    /// Ответ человека одним из вариантов запроса. `{"ok": true, "events": [...]}` или
    /// `{"ok": false, "error": {...}}`.
    #[func]
    fn submit(&mut self, command: GString) -> GString {
        let command = command.to_string();
        self.with_host(|host| host.submit(&command))
    }

    /// Ответ человека вариантом текущего запроса по его номеру в `options`; ответ как
    /// у [`StarsSession::submit`].
    #[func]
    fn submit_option(&mut self, index: i64) -> GString {
        let Ok(index) = usize::try_from(index) else {
            return gstring(&error_json("index", "negative option index"));
        };
        self.with_host(|host| host.submit_option(index))
    }

    /// Подсказка обучения: номер варианта текущего запроса, который выбрал бы бот
    /// уровня «обычный» за человека, или `-1`. См. `Host::suggest`.
    #[func]
    fn suggest(&self) -> i64 {
        self.host.as_ref().map_or(-1, |host| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| host.suggest())).unwrap_or(-1)
        })
    }

    /// Начать текущий приказ человека заново (его перемещения и покупки отменяются), когда
    /// `status().can_restart_order`. Ответ как у [`StarsSession::submit`].
    #[func]
    fn restart_order(&mut self) -> GString {
        self.with_host(|host| host.restart_order())
    }

    /// Отменить последнее действие человека (выкладку, перемещение или покупку), когда
    /// `status().can_undo`. Ответ как у [`StarsSession::submit`].
    #[func]
    fn undo(&mut self) -> GString {
        self.with_host(|host| host.undo())
    }

    /// Ход одного бота: `{"progress": "applied", "seat", "events"}`, `"waiting"`,
    /// `"game_over"` или `"error"`.
    #[func]
    fn step_bot(&mut self) -> GString {
        self.with_host(|host| host.step_bot())
    }

    /// Забрать накопленные события, видимые человеку.
    #[func]
    fn take_events(&mut self) -> GString {
        self.with_host(|host| host.take_events())
    }

    #[func]
    fn save(&mut self) -> GString {
        self.with_host(|host| host.save())
    }

    /// Данные игры для показа: фракции, отряды, постройки, карты, раскладки.
    #[func]
    fn content() -> GString {
        gstring(&host::content_json(&content()))
    }

    /// Языки, для которых есть тексты: JSON-массив кодов.
    #[func]
    fn locales() -> GString {
        let codes: Vec<&str> = texts::LOCALES.iter().map(|(code, _)| *code).collect();
        gstring(&serde_json::to_string(&codes).expect("strings serialize"))
    }

    /// Тексты языка плоским словарем `"таблица.ключ" → строка`; `{}` для неизвестного языка.
    #[func]
    fn texts(locale: GString) -> GString {
        let flat = texts::flat(&locale.to_string()).unwrap_or_default();
        gstring(&serde_json::to_string(&flat).expect("strings serialize"))
    }
}

/// Клиент сетевой партии: те же методы, что у [`StarsSession`] (`view`, `request`,
/// `status`, `submit_option`, `restart_order`, `take_events`), плюс опрос сети, пачки
/// событий, лобби и присутствие. Разбор и сборка JSON — в `stars_net::remote`.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct StarsNetClient {
    remote: Option<RemoteSession>,
    base: Base<RefCounted>,
}

impl StarsNetClient {
    fn with_remote(&mut self, call: impl FnOnce(&mut RemoteSession) -> String) -> GString {
        match self.remote.as_mut() {
            Some(remote) => gstring(&call(remote)),
            None => gstring(&error_json("no_game", "connect first")),
        }
    }
}

#[godot_api]
impl StarsNetClient {
    /// Подключиться: `{"address", "port", "name", "password"?, "token"?, "host_key"?}`.
    /// Ответ `{"ok": true}` или ошибка; итог подключения приходит в `poll()`.
    #[func]
    fn open(&mut self, options: GString) -> GString {
        match RemoteSession::connect(&options.to_string()) {
            Ok(remote) => {
                self.remote = Some(remote);
                gstring(r#"{"ok":true}"#)
            }
            Err(message) => gstring(&error_json("config", &message)),
        }
    }

    /// Прочитать сеть: `{"phase", "lobby_changed", "presence_changed", "timers_changed",
    /// "notices", "closed"}`.
    #[func]
    fn poll(&mut self) -> GString {
        self.with_remote(RemoteSession::poll)
    }

    /// Пачки партии: `[{"events", "view", "sync"}]`.
    #[func]
    fn take_updates(&mut self) -> GString {
        self.with_remote(RemoteSession::take_updates)
    }

    #[func]
    fn is_started(&self) -> bool {
        self.remote.as_ref().is_some_and(RemoteSession::is_started)
    }

    #[func]
    fn human_seat(&self) -> i64 {
        self.remote.as_ref().map_or(-1, RemoteSession::human_seat)
    }

    #[func]
    fn view(&mut self) -> GString {
        self.with_remote(|remote| remote.view())
    }

    #[func]
    fn request(&mut self) -> GString {
        self.with_remote(|remote| remote.request())
    }

    #[func]
    fn status(&mut self) -> GString {
        self.with_remote(|remote| remote.status())
    }

    #[func]
    fn submit(&mut self, command: GString) -> GString {
        let command = command.to_string();
        self.with_remote(|remote| remote.submit(&command))
    }

    #[func]
    fn submit_option(&mut self, index: i64) -> GString {
        self.with_remote(|remote| remote.submit_option(index))
    }

    #[func]
    fn restart_order(&mut self) -> GString {
        self.with_remote(RemoteSession::restart_order)
    }

    #[func]
    fn undo(&mut self) -> GString {
        self.with_remote(RemoteSession::undo)
    }

    #[func]
    fn take_events(&mut self) -> GString {
        self.with_remote(|remote| remote.take_events())
    }

    /// Лобби глазами игрока или `null`.
    #[func]
    fn lobby(&mut self) -> GString {
        self.with_remote(|remote| remote.lobby())
    }

    /// Действие в лобби: `{"action": ..., ...}`.
    #[func]
    fn lobby_action(&mut self, action: GString) -> GString {
        let action = action.to_string();
        self.with_remote(|remote| remote.lobby_action(&action))
    }

    #[func]
    fn presence(&mut self) -> GString {
        self.with_remote(|remote| remote.presence())
    }

    #[func]
    fn timers(&mut self) -> GString {
        self.with_remote(|remote| remote.timers())
    }

    /// Токен своего места: вернуться в партию после перезапуска игры.
    #[func]
    fn token(&self) -> GString {
        gstring(
            &self
                .remote
                .as_ref()
                .map(RemoteSession::token)
                .unwrap_or_default(),
        )
    }

    #[func]
    fn is_host(&self) -> bool {
        self.remote.as_ref().is_some_and(RemoteSession::is_host)
    }

    /// Уйти: сервер узнаёт об этом сразу.
    #[func]
    fn leave(&mut self) {
        if let Some(remote) = self.remote.as_mut() {
            remote.leave();
        }
    }

    /// Оборвать связь без прощания: проверка переподключения.
    #[func]
    fn drop_connection(&mut self) {
        if let Some(remote) = self.remote.as_mut() {
            remote.drop_connection();
        }
    }
}

/// Сервер партии в процессе игры хозяина (отдельный поток).
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct StarsNetHost {
    server: Option<HostedServer>,
    base: Base<RefCounted>,
}

#[godot_api]
impl StarsNetHost {
    /// Запустить сервер: `{"room", "port", "bind"?, "password"?, "autosave"?, "resume"?,
    /// "bot_pace_ms"?}`. Ответ `{"ok": true, "port", "host_key"}` или ошибка.
    #[func]
    fn start(&mut self, options: GString) -> GString {
        match HostedServer::start(content(), &options.to_string()) {
            Ok(server) => {
                let answer = serde_json::json!({
                    "ok": true,
                    "port": server.port(),
                    "host_key": server.host_key(),
                });
                self.server = Some(server);
                gstring(&answer.to_string())
            }
            Err(message) => gstring(&error_json("host", &message)),
        }
    }

    #[func]
    fn port(&self) -> i64 {
        self.server
            .as_ref()
            .map_or(-1, |server| i64::from(server.port()))
    }

    /// `{"in_game", "finished", "connections", "stopped", "save_error"}`.
    #[func]
    fn status(&self) -> GString {
        match &self.server {
            Some(server) => gstring(&server.status()),
            None => gstring(&error_json("no_server", "not started")),
        }
    }

    /// Остановить сервер: партия сохраняется, игроки получают сообщение.
    #[func]
    fn stop(&mut self) {
        if let Some(mut server) = self.server.take() {
            server.stop();
        }
    }

    /// Версии этой сборки для показа: протокол, ядро, отпечаток данных.
    #[func]
    fn versions() -> GString {
        gstring(
            &serde_json::json!({
                "protocol": stars_net::PROTOCOL_VERSION,
                "core_version": stars_core::VERSION,
                "content_hash": stars_net::content_hash(),
            })
            .to_string(),
        )
    }
}
