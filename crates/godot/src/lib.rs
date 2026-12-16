//! Мост между ядром правил и Godot.
//!
//! Граница намеренно узкая: Godot передаёт команды и получает события строками JSON.
//! Тот же формат сообщений пойдёт по сети, поэтому одиночная и сетевая игра
//! для клиента выглядят одинаково. Игровой логики здесь нет и быть не должно.

mod host;
mod texts;

use std::sync::{Arc, OnceLock};

use godot::prelude::*;
use stars_core::content::Content;
use stars_core::dice::{DicePool, DieSpec, MAX_DICE};
use stars_core::rng::Rng;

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

/// Партия для клиента: место человека, боты, события и сохранение. Все методы обмениваются
/// строками JSON; форматы описаны в `docs/client.md`, разбор и сборка — в `host.rs`.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct StarsSession {
    host: Option<Host>,
    base: Base<RefCounted>,
}

impl StarsSession {
    fn with_host(&mut self, call: impl FnOnce(&mut Host) -> String) -> GString {
        match self.host.as_mut() {
            Some(host) => gstring(&call(host)),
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
        let host = Host::start(content(), &config.to_string());
        self.install(host, "config")
    }

    /// Продолжить партию из строки, которую вернул [`StarsSession::save`].
    #[func]
    fn resume(&mut self, save: GString) -> GString {
        let host = Host::resume(content(), &save.to_string());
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

    /// Начать текущий приказ человека заново (его перемещения и покупки отменяются), когда
    /// `status().can_restart_order`. Ответ как у [`StarsSession::submit`].
    #[func]
    fn restart_order(&mut self) -> GString {
        self.with_host(|host| host.restart_order())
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
