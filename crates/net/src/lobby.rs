//! Лобби комнаты: настройки, места, фракции, готовность и условия старта. Чистая логика
//! без сети: сервер передаёт сюда действия игроков и рассылает [`LobbyView`].
//!
//! Место бывает свободным, занятым человеком или ботом. Фракция принадлежит месту:
//! хозяин может назначить её и закрепить, игрок на месте выбирает сам, если она не
//! закреплена. Одна фракция не бывает у двух мест; место без фракции получает случайную
//! из свободных при старте (по зерну партии). Партия начинается, когда свободных мест нет,
//! за столом есть человек и все люди готовы. Любое изменение настроек или состава
//! снимает готовность: игрок подтверждает то, что видит.

use std::fmt;

use serde::{Deserialize, Serialize};
use stars_ai::BotKind;
use stars_core::rng::Rng;
use stars_core::{GameConfig, SetupMode};

use crate::protocol::{BotName, SeatChoice};

pub type PlayerId = u32;

pub const MIN_PLAYERS: u8 = 2;
pub const MAX_PLAYERS: u8 = 4;

/// Часы хода: время на каждое решение и запас на всю партию.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerSettings {
    pub decision_secs: u32,
    pub reserve_secs: u32,
}

/// Настройки комнаты.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomSettings {
    /// Мест за столом, от двух до четырёх.
    pub players: u8,
    #[serde(default)]
    pub mode: SetupMode,
    /// Зерно партии; без него сервер выберет случайное при старте.
    #[serde(default)]
    pub seed: Option<u64>,
    /// Часы хода; `null` — без часов (по умолчанию).
    #[serde(default)]
    pub timer: Option<TimerSettings>,
    /// Сколько секунд место отключившегося ждёт его, прежде чем за него начнёт ходить бот.
    #[serde(default = "default_grace")]
    pub grace_secs: u32,
    /// Бот, который ходит за отключившегося и отвечает, когда вышло время.
    #[serde(default = "default_takeover")]
    pub takeover: BotName,
}

fn default_grace() -> u32 {
    60
}

fn default_takeover() -> BotName {
    BotName(BotKind::Normal)
}

impl Default for RoomSettings {
    fn default() -> Self {
        Self {
            players: 2,
            mode: SetupMode::Preset,
            seed: None,
            timer: None,
            grace_secs: default_grace(),
            takeover: default_takeover(),
        }
    }
}

impl RoomSettings {
    pub fn validate(&self) -> Result<(), LobbyError> {
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&self.players) {
            return Err(LobbyError::BadSettings("players must be 2 to 4".into()));
        }
        if let Some(timer) = self.timer
            && (!(5..=3600).contains(&timer.decision_secs) || timer.reserve_secs > 36_000)
        {
            return Err(LobbyError::BadSettings(
                "timer: 5 to 3600 s per decision, reserve up to 36000 s".into(),
            ));
        }
        if self.grace_secs > 3600 {
            return Err(LobbyError::BadSettings("grace up to 3600 s".into()));
        }
        Ok(())
    }
}

/// Отказ в действии лобби.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyError {
    NotHost,
    NoSuchSeat,
    SeatTaken,
    NotSeated,
    FactionTaken,
    FactionLocked,
    UnknownFaction,
    BadSettings(String),
    /// Нельзя убрать с места бота, свободное место или самого хозяина.
    CannotKick,
    /// Старт невозможен: см. [`Lobby::blocker`].
    CannotStart(&'static str),
}

impl LobbyError {
    /// Вид ошибки для сообщения [`crate::protocol::ServerMsg::Error`].
    pub fn kind(&self) -> String {
        let name = match self {
            LobbyError::NotHost => "not_host",
            LobbyError::NoSuchSeat => "no_such_seat",
            LobbyError::SeatTaken => "seat_taken",
            LobbyError::NotSeated => "not_seated",
            LobbyError::FactionTaken => "faction_taken",
            LobbyError::FactionLocked => "faction_locked",
            LobbyError::UnknownFaction => "unknown_faction",
            LobbyError::BadSettings(_) => "bad_settings",
            LobbyError::CannotKick => "cannot_kick",
            LobbyError::CannotStart(_) => "cannot_start",
        };
        format!("lobby.{name}")
    }
}

impl fmt::Display for LobbyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LobbyError::BadSettings(text) => write!(f, "bad settings: {text}"),
            LobbyError::CannotStart(reason) => write!(f, "cannot start: {reason}"),
            other => f.write_str(&other.kind()),
        }
    }
}

impl std::error::Error for LobbyError {}

/// Кто на месте.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Occupant {
    Open,
    Human { player: PlayerId, ready: bool },
    Bot(BotKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbySeat {
    pub occupant: Occupant,
    pub faction: Option<String>,
    pub locked: bool,
}

impl LobbySeat {
    fn open() -> Self {
        Self {
            occupant: Occupant::Open,
            faction: None,
            locked: false,
        }
    }
}

/// Игрок в комнате.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: PlayerId,
    pub name: String,
    pub host: bool,
}

/// Кто сядет за место в начавшейся партии.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannedSeat {
    Human(PlayerId),
    Bot(BotKind),
}

/// Что нужно серверу, чтобы начать партию.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartPlan {
    pub config: GameConfig,
    pub seats: Vec<PlannedSeat>,
}

/// Место в виде лобби.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatView {
    pub seat: u8,
    /// `open`, `human` или `bot`.
    pub kind: String,
    pub player: Option<PlayerId>,
    pub name: Option<String>,
    pub bot: Option<BotName>,
    pub faction: Option<String>,
    pub locked: bool,
    pub ready: bool,
}

/// Игрок в виде лобби.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberView {
    pub player: PlayerId,
    pub name: String,
    pub host: bool,
    pub seat: Option<u8>,
}

/// Лобби глазами игрока.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyView {
    pub settings: RoomSettings,
    pub seats: Vec<SeatView>,
    pub members: Vec<MemberView>,
    /// Кто смотрит.
    pub you: PlayerId,
    /// Все фракции игры.
    pub factions: Vec<String>,
    /// Почему старт сейчас невозможен (`open_seats`, `not_ready`, `no_humans`) или `null`.
    pub blocker: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Lobby {
    settings: RoomSettings,
    seats: Vec<LobbySeat>,
    members: Vec<Member>,
    factions: Vec<String>,
}

impl Lobby {
    /// Комната с настройками и списком фракций игры.
    pub fn new(settings: RoomSettings, factions: Vec<String>) -> Result<Self, LobbyError> {
        settings.validate()?;
        let seats = (0..settings.players).map(|_| LobbySeat::open()).collect();
        Ok(Self {
            settings,
            seats,
            members: Vec::new(),
            factions,
        })
    }

    pub fn settings(&self) -> &RoomSettings {
        &self.settings
    }

    pub fn seats(&self) -> &[LobbySeat] {
        &self.seats
    }

    pub fn members(&self) -> &[Member] {
        &self.members
    }

    pub fn member(&self, id: PlayerId) -> Option<&Member> {
        self.members.iter().find(|member| member.id == id)
    }

    /// Место игрока.
    pub fn seat_of(&self, id: PlayerId) -> Option<u8> {
        self.seats
            .iter()
            .position(
                |seat| matches!(seat.occupant, Occupant::Human { player, .. } if player == id),
            )
            .and_then(|index| u8::try_from(index).ok())
    }

    pub fn add_member(&mut self, id: PlayerId, name: String, host: bool) {
        self.members.push(Member { id, name, host });
    }

    /// Убрать игрока из комнаты; его место освобождается.
    pub fn remove_member(&mut self, id: PlayerId) {
        self.vacate(id);
        self.members.retain(|member| member.id != id);
    }

    pub fn is_host(&self, id: PlayerId) -> bool {
        self.member(id).is_some_and(|member| member.host)
    }

    fn require_host(&self, id: PlayerId) -> Result<(), LobbyError> {
        if self.is_host(id) {
            Ok(())
        } else {
            Err(LobbyError::NotHost)
        }
    }

    fn seat_mut(&mut self, seat: u8) -> Result<&mut LobbySeat, LobbyError> {
        self.seats
            .get_mut(usize::from(seat))
            .ok_or(LobbyError::NoSuchSeat)
    }

    /// Снять готовность со всех: состав или настройки изменились.
    fn unready_all(&mut self) {
        for seat in &mut self.seats {
            if let Occupant::Human { ready, .. } = &mut seat.occupant {
                *ready = false;
            }
        }
    }

    /// Освободить место игрока, если он сидит. Незакреплённая фракция уходит с ним.
    fn vacate(&mut self, id: PlayerId) {
        if let Some(index) = self.seat_of(id) {
            let seat = &mut self.seats[usize::from(index)];
            seat.occupant = Occupant::Open;
            if !seat.locked {
                seat.faction = None;
            }
            self.unready_all();
        }
    }

    pub fn take_seat(&mut self, id: PlayerId, seat: u8) -> Result<(), LobbyError> {
        if self.member(id).is_none() {
            return Err(LobbyError::NotSeated);
        }
        if self.seat_mut(seat)?.occupant != Occupant::Open {
            return Err(LobbyError::SeatTaken);
        }
        self.vacate(id);
        self.seat_mut(seat)?.occupant = Occupant::Human {
            player: id,
            ready: false,
        };
        self.unready_all();
        Ok(())
    }

    pub fn leave_seat(&mut self, id: PlayerId) -> Result<(), LobbyError> {
        if self.seat_of(id).is_none() {
            return Err(LobbyError::NotSeated);
        }
        self.vacate(id);
        Ok(())
    }

    fn check_faction(&self, seat: u8, faction: Option<&str>) -> Result<(), LobbyError> {
        let Some(faction) = faction else {
            return Ok(());
        };
        if !self.factions.iter().any(|id| id == faction) {
            return Err(LobbyError::UnknownFaction);
        }
        let taken = self.seats.iter().enumerate().any(|(index, other)| {
            index != usize::from(seat) && other.faction.as_deref() == Some(faction)
        });
        if taken {
            return Err(LobbyError::FactionTaken);
        }
        Ok(())
    }

    /// Игрок выбирает фракцию своего места; `None` — случайная.
    pub fn set_faction(&mut self, id: PlayerId, faction: Option<String>) -> Result<(), LobbyError> {
        let seat = self.seat_of(id).ok_or(LobbyError::NotSeated)?;
        if self.seats[usize::from(seat)].locked {
            return Err(LobbyError::FactionLocked);
        }
        self.check_faction(seat, faction.as_deref())?;
        self.seats[usize::from(seat)].faction = faction;
        self.unready_all();
        Ok(())
    }

    pub fn set_ready(&mut self, id: PlayerId, ready: bool) -> Result<(), LobbyError> {
        let seat = self.seat_of(id).ok_or(LobbyError::NotSeated)?;
        if let Occupant::Human { ready: flag, .. } = &mut self.seats[usize::from(seat)].occupant {
            *flag = ready;
        }
        Ok(())
    }

    /// Хозяин меняет настройки. При изменении числа мест лишние места уходят вместе
    /// с теми, кто на них сидел (они остаются в комнате без места).
    pub fn configure(&mut self, id: PlayerId, settings: RoomSettings) -> Result<(), LobbyError> {
        self.require_host(id)?;
        settings.validate()?;
        let count = usize::from(settings.players);
        self.seats.truncate(count);
        while self.seats.len() < count {
            self.seats.push(LobbySeat::open());
        }
        self.settings = settings;
        self.unready_all();
        Ok(())
    }

    /// Хозяин открывает место или сажает на него бота. Человек с этого места остаётся
    /// в комнате без места.
    pub fn set_seat(
        &mut self,
        id: PlayerId,
        seat: u8,
        choice: SeatChoice,
    ) -> Result<(), LobbyError> {
        self.require_host(id)?;
        self.place(seat, choice)
    }

    /// Открыть место или посадить бота без проверки прав: настройка выделенного сервера.
    pub fn place(&mut self, seat: u8, choice: SeatChoice) -> Result<(), LobbyError> {
        let slot = self.seat_mut(seat)?;
        slot.occupant = match choice {
            SeatChoice::Open => Occupant::Open,
            SeatChoice::Bot { bot } => Occupant::Bot(bot.0),
        };
        self.unready_all();
        Ok(())
    }

    /// Хозяин назначает фракцию месту и может закрепить её.
    pub fn assign_faction(
        &mut self,
        id: PlayerId,
        seat: u8,
        faction: Option<String>,
        locked: bool,
    ) -> Result<(), LobbyError> {
        self.require_host(id)?;
        self.seat_mut(seat)?;
        self.check_faction(seat, faction.as_deref())?;
        let slot = self.seat_mut(seat)?;
        slot.faction = faction;
        slot.locked = locked;
        self.unready_all();
        Ok(())
    }

    /// Хозяин убирает человека с места; возвращает, кого убрать из комнаты.
    pub fn kick(&mut self, id: PlayerId, seat: u8) -> Result<PlayerId, LobbyError> {
        self.require_host(id)?;
        let Occupant::Human { player, .. } = self.seat_mut(seat)?.occupant else {
            return Err(LobbyError::CannotKick);
        };
        if player == id {
            return Err(LobbyError::CannotKick);
        }
        self.remove_member(player);
        Ok(player)
    }

    /// Почему нельзя начать: `open_seats`, `no_humans`, `not_ready`.
    pub fn blocker(&self) -> Option<&'static str> {
        if self
            .seats
            .iter()
            .any(|seat| seat.occupant == Occupant::Open)
        {
            return Some("open_seats");
        }
        let humans: Vec<bool> = self
            .seats
            .iter()
            .filter_map(|seat| match seat.occupant {
                Occupant::Human { ready, .. } => Some(ready),
                _ => None,
            })
            .collect();
        if humans.is_empty() {
            return Some("no_humans");
        }
        if humans.contains(&false) {
            return Some("not_ready");
        }
        None
    }

    /// План партии: места и настройки ядра. Места без фракции получают случайные
    /// из свободных, по зерну партии.
    pub fn plan(&self, seed: u64) -> Result<StartPlan, LobbyError> {
        if let Some(reason) = self.blocker() {
            return Err(LobbyError::CannotStart(reason));
        }
        let mut free: Vec<String> = self
            .factions
            .iter()
            .filter(|id| {
                !self
                    .seats
                    .iter()
                    .any(|seat| seat.faction.as_ref() == Some(id))
            })
            .cloned()
            .collect();
        Rng::from_seed(seed ^ 0x10bb_f0c7_1000_0000).shuffle(&mut free);
        let mut factions = Vec::new();
        let mut seats = Vec::new();
        for seat in &self.seats {
            let faction = match &seat.faction {
                Some(faction) => faction.clone(),
                None => free
                    .pop()
                    .ok_or(LobbyError::CannotStart("not_enough_factions"))?,
            };
            factions.push(faction);
            seats.push(match seat.occupant {
                Occupant::Human { player, .. } => PlannedSeat::Human(player),
                Occupant::Bot(kind) => PlannedSeat::Bot(kind),
                Occupant::Open => unreachable!("checked by blocker"),
            });
        }
        Ok(StartPlan {
            config: GameConfig {
                seed,
                setup: String::new(),
                factions,
                first_player: None,
                mode: self.settings.mode,
            },
            seats,
        })
    }

    /// Лобби глазами игрока `you`.
    pub fn view(&self, you: PlayerId) -> LobbyView {
        let name_of = |id: PlayerId| self.member(id).map(|member| member.name.clone());
        let seats = self
            .seats
            .iter()
            .enumerate()
            .map(|(index, seat)| {
                let (kind, player, bot, ready) = match seat.occupant {
                    Occupant::Open => ("open", None, None, false),
                    Occupant::Human { player, ready } => ("human", Some(player), None, ready),
                    Occupant::Bot(kind) => ("bot", None, Some(BotName(kind)), true),
                };
                SeatView {
                    seat: u8::try_from(index).expect("few seats"),
                    kind: kind.into(),
                    player,
                    name: player.and_then(name_of),
                    bot,
                    faction: seat.faction.clone(),
                    locked: seat.locked,
                    ready,
                }
            })
            .collect();
        let members = self
            .members
            .iter()
            .map(|member| MemberView {
                player: member.id,
                name: member.name.clone(),
                host: member.host,
                seat: self.seat_of(member.id),
            })
            .collect();
        LobbyView {
            settings: self.settings.clone(),
            seats,
            members,
            you,
            factions: self.factions.clone(),
            blocker: self.blocker().map(str::to_owned),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: PlayerId = 1;
    const GUEST: PlayerId = 2;
    const THIRD: PlayerId = 3;

    fn lobby(players: u8) -> Lobby {
        let settings = RoomSettings {
            players,
            ..RoomSettings::default()
        };
        let factions = ["wardens", "choir", "remnant", "clans"].map(String::from);
        let mut lobby = Lobby::new(settings, factions.to_vec()).unwrap();
        lobby.add_member(HOST, "Host".into(), true);
        lobby.add_member(GUEST, "Guest".into(), false);
        lobby.add_member(THIRD, "Third".into(), false);
        lobby
    }

    fn bot(kind: BotKind) -> SeatChoice {
        SeatChoice::Bot { bot: BotName(kind) }
    }

    #[test]
    fn seats_and_factions_do_not_collide() {
        let mut lobby = lobby(3);
        lobby.take_seat(HOST, 0).unwrap();
        assert_eq!(lobby.take_seat(GUEST, 0), Err(LobbyError::SeatTaken));
        lobby.take_seat(GUEST, 1).unwrap();
        assert_eq!(lobby.take_seat(GUEST, 7), Err(LobbyError::NoSuchSeat));
        lobby.set_faction(HOST, Some("choir".into())).unwrap();
        assert_eq!(
            lobby.set_faction(GUEST, Some("choir".into())),
            Err(LobbyError::FactionTaken)
        );
        assert_eq!(
            lobby.set_faction(GUEST, Some("pirates".into())),
            Err(LobbyError::UnknownFaction)
        );
        assert_eq!(
            lobby.set_faction(THIRD, Some("clans".into())),
            Err(LobbyError::NotSeated)
        );
        // Пересесть: прежнее место освобождается вместе с незакреплённой фракцией.
        lobby.set_faction(GUEST, Some("clans".into())).unwrap();
        lobby.take_seat(GUEST, 2).unwrap();
        assert_eq!(lobby.seats()[1].occupant, Occupant::Open);
        assert_eq!(lobby.seats()[1].faction, None);
        assert_eq!(lobby.seat_of(GUEST), Some(2));
    }

    #[test]
    fn only_the_host_configures_assigns_and_kicks() {
        let mut lobby = lobby(2);
        lobby.take_seat(GUEST, 1).unwrap();
        let settings = RoomSettings {
            players: 4,
            ..RoomSettings::default()
        };
        assert_eq!(
            lobby.configure(GUEST, settings.clone()),
            Err(LobbyError::NotHost)
        );
        assert_eq!(
            lobby.set_seat(GUEST, 0, bot(BotKind::Easy)),
            Err(LobbyError::NotHost)
        );
        assert_eq!(lobby.kick(GUEST, 1), Err(LobbyError::NotHost));
        lobby.configure(HOST, settings).unwrap();
        assert_eq!(lobby.seats().len(), 4);
        let bad = RoomSettings {
            players: 5,
            ..RoomSettings::default()
        };
        assert!(matches!(
            lobby.configure(HOST, bad),
            Err(LobbyError::BadSettings(_))
        ));
        // Назначенная и закреплённая фракция: игрок её не сменит, другой её не возьмёт.
        lobby
            .assign_faction(HOST, 1, Some("remnant".into()), true)
            .unwrap();
        assert_eq!(
            lobby.set_faction(GUEST, Some("wardens".into())),
            Err(LobbyError::FactionLocked)
        );
        lobby.take_seat(THIRD, 2).unwrap();
        assert_eq!(
            lobby.set_faction(THIRD, Some("remnant".into())),
            Err(LobbyError::FactionTaken)
        );
        // Убрать игрока: место свободно, игрока в комнате нет; себя и бота убрать нельзя.
        assert_eq!(lobby.kick(HOST, 2), Ok(THIRD));
        assert!(lobby.member(THIRD).is_none());
        assert_eq!(lobby.seats()[2].occupant, Occupant::Open);
        lobby.take_seat(HOST, 0).unwrap();
        assert_eq!(lobby.kick(HOST, 0), Err(LobbyError::CannotKick));
        lobby.set_seat(HOST, 3, bot(BotKind::Hard)).unwrap();
        assert_eq!(lobby.kick(HOST, 3), Err(LobbyError::CannotKick));
        // Посадить бота на место человека: человек остаётся в комнате без места.
        lobby.set_seat(HOST, 1, bot(BotKind::Easy)).unwrap();
        assert_eq!(lobby.seat_of(GUEST), None);
        assert!(lobby.member(GUEST).is_some());
        assert_eq!(lobby.seats()[1].faction.as_deref(), Some("remnant"));
    }

    #[test]
    fn the_game_starts_when_seats_are_filled_and_humans_ready() {
        let mut lobby = lobby(3);
        assert_eq!(lobby.blocker(), Some("open_seats"));
        lobby.set_seat(HOST, 0, bot(BotKind::Easy)).unwrap();
        lobby.set_seat(HOST, 1, bot(BotKind::Normal)).unwrap();
        lobby.set_seat(HOST, 2, bot(BotKind::Hard)).unwrap();
        assert_eq!(lobby.blocker(), Some("no_humans"));
        lobby.set_seat(HOST, 1, SeatChoice::Open).unwrap();
        lobby.take_seat(GUEST, 1).unwrap();
        assert_eq!(lobby.blocker(), Some("not_ready"));
        assert_eq!(lobby.plan(1), Err(LobbyError::CannotStart("not_ready")));
        lobby.set_ready(GUEST, true).unwrap();
        assert_eq!(lobby.blocker(), None);
        // Изменение состава снимает готовность.
        lobby
            .assign_faction(HOST, 0, Some("clans".into()), false)
            .unwrap();
        assert_eq!(lobby.blocker(), Some("not_ready"));
        lobby.set_ready(GUEST, true).unwrap();
        let plan = lobby.plan(77).unwrap();
        assert_eq!(plan.config.seed, 77);
        assert_eq!(plan.config.factions.len(), 3);
        assert_eq!(plan.config.factions[0], "clans");
        let mut unique = plan.config.factions.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 3);
        assert_eq!(
            plan.seats,
            vec![
                PlannedSeat::Bot(BotKind::Easy),
                PlannedSeat::Human(GUEST),
                PlannedSeat::Bot(BotKind::Hard)
            ]
        );
        // Случайные фракции выводятся из зерна.
        assert_eq!(lobby.plan(77).unwrap(), plan);
    }

    #[test]
    fn the_view_shows_names_and_the_blocker() {
        let mut lobby = lobby(2);
        lobby.take_seat(GUEST, 1).unwrap();
        let view = lobby.view(GUEST);
        assert_eq!(view.you, GUEST);
        assert_eq!(view.seats[1].name.as_deref(), Some("Guest"));
        assert_eq!(view.seats[0].kind, "open");
        assert_eq!(view.blocker.as_deref(), Some("open_seats"));
        assert_eq!(view.members.len(), 3);
        assert!(view.members.iter().any(|m| m.host && m.player == HOST));
        lobby.remove_member(GUEST);
        assert_eq!(lobby.seats()[1].occupant, Occupant::Open);
    }
}
