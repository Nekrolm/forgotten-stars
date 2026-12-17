//! Сообщения сетевой игры. Каждое сообщение — объект JSON `{"msg": вид, "data": поля}`
//! в кадре с длиной впереди ([`crate::frame`]). Поле `msg` идёт первым, поэтому `data`
//! разбирается сразу в нужный тип, без промежуточного буфера (у буфера serde ключи
//! словарей с номерами мест не разбираются обратно в числа). Команды, запросы решений, события и вид партии
//! идут в том же JSON, что и у локального клиента: формы задаёт ядро.
//!
//! Порядок: клиент шлёт [`ClientMsg::Hello`]; сервер отвечает [`ServerMsg::Welcome`] или
//! [`ServerMsg::Rejected`] и закрывает соединение. В лобби сервер рассылает
//! [`ServerMsg::Lobby`] при каждом изменении; на старте и при переподключении место
//! получает [`ServerMsg::Sync`], дальше после каждой команды — [`ServerMsg::Update`].

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use stars_ai::BotKind;
use stars_core::content::builtin;
use stars_core::event::Event;
use stars_core::view::GameView;
use stars_core::{Command, DecisionRequest};

use crate::lobby::{LobbyView, RoomSettings};

/// Версия протокола. Растёт при любом несовместимом изменении сообщений.
pub const PROTOCOL_VERSION: u32 = 2;
/// Предел кадра от клиента: команды и лобби короткие.
pub const MAX_CLIENT_FRAME: usize = 64 * 1024;
/// Предел кадра от сервера: вид партии занимает десятки килобайт.
pub const MAX_SERVER_FRAME: usize = 16 * 1024 * 1024;

/// Отпечаток данных правил: FNV-1a от встроенных файлов `content/` (системы, фракции,
/// раскладки, карты событий, боевые карты, улучшения приказов). Тексты для игрока
/// не входят: они не влияют на правила. Шестнадцатеричная строка.
pub fn content_hash() -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [
        builtin::SYSTEMS,
        builtin::FACTIONS,
        builtin::SETUPS,
        builtin::EVENTS,
        builtin::COMBAT_CARDS,
        builtin::ORDER_UPGRADES,
    ] {
        for byte in part.bytes().chain(std::iter::once(0)) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

/// Вид бота в сообщениях: его имя (`easy`, `normal`, `hard`, `random`, `aggressive`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotName(pub BotKind);

impl Serialize for BotName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for BotName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        name.parse().map(BotName).map_err(serde::de::Error::custom)
    }
}

/// Первое сообщение клиента: версии, имя и, если есть, пароль комнаты, токен места
/// (переподключение) и ключ хозяина (клиент в процессе, который держит сервер).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub core_version: String,
    pub content_hash: String,
    pub name: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub host_key: Option<String>,
}

impl Hello {
    /// Приветствие с версиями этой сборки.
    pub fn new(name: &str) -> Self {
        Self {
            protocol: PROTOCOL_VERSION,
            core_version: stars_core::VERSION.to_owned(),
            content_hash: content_hash(),
            name: name.to_owned(),
            password: None,
            token: None,
            host_key: None,
        }
    }
}

/// Кто сядет на место по воле хозяина.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SeatChoice {
    /// Свободное место для человека.
    Open,
    Bot {
        bot: BotName,
    },
}

/// Сообщение клиента.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "msg", content = "data", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello(Hello),
    /// Лобби: сесть на свободное место.
    TakeSeat {
        seat: u8,
    },
    /// Лобби: встать с места.
    LeaveSeat,
    /// Лобби: своя фракция; `null` — случайная из свободных.
    SetFaction {
        faction: Option<String>,
    },
    SetReady {
        ready: bool,
    },
    /// Хозяин: настройки комнаты.
    Configure {
        settings: RoomSettings,
    },
    /// Хозяин: открыть место или посадить на него бота.
    SetSeat {
        seat: u8,
        occupant: SeatChoice,
    },
    /// Хозяин: назначить фракцию месту и, если `locked`, запретить её менять.
    AssignFaction {
        seat: u8,
        faction: Option<String>,
        locked: bool,
    },
    /// Хозяин: убрать игрока с места и из комнаты.
    Kick {
        seat: u8,
    },
    /// Хозяин: начать партию.
    Start,
    /// Ответ на запрос решения с номером `serial`: команда из его вариантов.
    Submit {
        serial: u64,
        command: Command,
    },
    /// Начать текущий приказ заново (когда `status.can_restart_order`).
    RestartOrder {
        serial: u64,
    },
    /// Отменить своё последнее действие (когда `status.can_undo`).
    Undo {
        serial: u64,
    },
    Ping {
        id: u64,
    },
    Pong {
        id: u64,
    },
    /// Клиент уходит сам.
    Bye,
}

/// Почему сервер не принял подключение или закрыл его.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reject {
    /// Другая версия протокола.
    Protocol,
    /// Другая версия ядра правил.
    CoreVersion,
    /// Другие данные правил.
    Content,
    /// Неверный пароль комнаты.
    Password,
    /// Комната переполнена.
    Full,
    /// Партия уже идёт, а свободных мест нет (нужен токен своего места).
    Started,
    /// Неизвестный токен места.
    Token,
    /// Хозяин убрал игрока.
    Kicked,
    /// Нет приветствия, неверное первое сообщение или слишком долгое рукопожатие.
    Handshake,
    /// Нарушение протокола: испорченные сообщения, превышена частота или размер.
    Violation,
    /// Подключение с тем же токеном вытеснило это.
    Replaced,
    /// Долго нет ответа.
    Timeout,
    /// Сервер останавливается: хозяин вышел или партия сохранена.
    Shutdown,
}

impl fmt::Display for Reject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = serde_json::to_value(self)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default();
        f.write_str(&text)
    }
}

/// Состояние партии для места.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatStatus {
    pub finished: bool,
    /// Чьих ответов ждёт ядро.
    pub to_move: Vec<u8>,
    /// Ждёт ли ядро ответа этого места.
    pub you_to_move: bool,
    pub can_restart_order: bool,
    /// Можно ли отменить своё последнее действие.
    #[serde(default)]
    pub can_undo: bool,
    /// Номера вариантов открытого запроса, после которых отменить будет нечего.
    #[serde(default)]
    pub final_options: Vec<usize>,
}

/// Кто за местом сейчас.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceView {
    pub seat: u8,
    /// Имя человека; у места бота — `null`.
    pub name: Option<String>,
    /// Место человека (пусть сейчас за него и ходит бот).
    pub human: bool,
    /// Человек на связи.
    pub connected: bool,
    /// Бот, который ходит за место сейчас: бот места или подмена отключившегося.
    pub bot: Option<BotName>,
}

/// Часы хода места, которого сейчас ждут.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerView {
    pub seat: u8,
    /// Сколько осталось на это решение до запаса, мс.
    pub turn_ms: u64,
    /// Запас места, мс.
    pub reserve_ms: u64,
}

/// Краткое сообщение о людях за столом.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    /// Игрок пришёл в лобби.
    Joined,
    /// Игрок отключился (место держится, пока не выйдет срок).
    Left,
    /// За отключившегося ходит бот.
    BotTookOver,
    /// Игрок вернулся на своё место.
    Returned,
    /// Время на решение вышло, за место ответил бот.
    TimerExpired,
    /// Хозяин убрал игрока.
    Kicked,
}

/// Сообщение сервера.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "msg", content = "data", rename_all = "snake_case")]
pub enum ServerMsg {
    /// Подключение принято. Токен нужен для возврата на место после обрыва.
    Welcome {
        token: String,
        host: bool,
        player: u32,
        core_version: String,
    },
    /// Подключение не принято или закрывается; дальше сервер закрывает соединение.
    Rejected {
        reason: Reject,
        message: String,
    },
    Lobby {
        lobby: Box<LobbyView>,
    },
    /// Полное положение места: на старте (с событиями начала партии) и после
    /// переподключения (без событий: клиент строит картину по виду партии).
    Sync {
        seat: u8,
        events: Vec<Event>,
        view: Box<GameView>,
        request: Option<DecisionRequest>,
        serial: u64,
        status: SeatStatus,
    },
    /// Новые события места после команды и вид партии после них.
    Update {
        events: Vec<Event>,
        view: Box<GameView>,
        request: Option<DecisionRequest>,
        serial: u64,
        status: SeatStatus,
    },
    Presence {
        seats: Vec<PresenceView>,
    },
    /// Идущие часы хода; пустой список — сейчас никто не на часах.
    Timers {
        timers: Vec<TimerView>,
    },
    Notice {
        kind: NoticeKind,
        seat: Option<u8>,
        name: String,
    },
    /// Отклонённое сообщение; соединение остаётся. `kind`: `malformed`, `phase`,
    /// `not_host`, `stale`, `rule`, `no_restart`, `lobby.*`.
    Error {
        kind: String,
        message: String,
    },
    Ping {
        id: u64,
    },
    Pong {
        id: u64,
    },
}

/// Разобрать сообщение из кадра.
pub fn decode<T: for<'de> Deserialize<'de>>(payload: &[u8]) -> Result<T, String> {
    serde_json::from_slice(payload).map_err(|error| error.to_string())
}

/// Записать сообщение для кадра.
pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    serde_json::to_vec(message).expect("protocol messages always serialize")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_have_a_stable_json_shape() {
        let hello = ClientMsg::Hello(Hello::new("Ada"));
        let json = serde_json::to_value(&hello).unwrap();
        assert_eq!(json["msg"], "hello");
        assert_eq!(json["data"]["protocol"], PROTOCOL_VERSION);
        assert_eq!(json["data"]["content_hash"], content_hash());
        let submit: ClientMsg =
            decode(br#"{"msg":"submit","data":{"serial":4,"command":{"command":"execute"}}}"#)
                .unwrap();
        assert_eq!(
            submit,
            ClientMsg::Submit {
                serial: 4,
                command: Command::Execute
            }
        );
        let seat: ClientMsg = decode(
            br#"{"msg":"set_seat","data":{"seat":1,"occupant":{"kind":"bot","bot":"hard"}}}"#,
        )
        .unwrap();
        assert_eq!(
            seat,
            ClientMsg::SetSeat {
                seat: 1,
                occupant: SeatChoice::Bot {
                    bot: BotName(BotKind::Hard)
                }
            }
        );
        assert!(decode::<ClientMsg>(br#"{"msg":"set_seat","data":{"seat":900}}"#).is_err());
        assert_eq!(
            decode::<ClientMsg>(br#"{"msg":"start"}"#),
            Ok(ClientMsg::Start)
        );
        assert!(decode::<ClientMsg>(br#"{"msg":"format_disk"}"#).is_err());
        assert!(decode::<ClientMsg>(b"\xff\xfe").is_err());
        assert_eq!(Reject::CoreVersion.to_string(), "core_version");
    }

    #[test]
    fn the_content_hash_is_stable_within_a_build() {
        assert_eq!(content_hash(), content_hash());
        assert_eq!(content_hash().len(), 16);
    }
}
