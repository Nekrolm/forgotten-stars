//! Сессия партии: владеет партией, связывает её с участниками, раздаёт события и ведёт
//! журнал команд. См. раздел «Сессия партии» в `docs/architecture.md`.
//!
//! Участник реализует один интерфейс [`Participant`]: получил свой запрос решения и свой вид
//! партии, вернул команду. Бот (`stars-ai`) подключается как [`Controller::Agent`] и отвечает
//! сам, когда сессию просят продвинуться ([`Session::step`], [`Session::run`]). Человек
//! и удалённый игрок подключаются как [`Controller::External`]: их ответы приходят снаружи
//! через [`Session::submit`], когда клиент соберёт ввод. Сессия не делает ввода-вывода,
//! поэтому годится и консоли, и мосту в Godot, и будущему серверу.
//!
//! Участник видит только свой запрос и [`GameView`], без скрытого. События копятся
//! для каждого места отдельно ([`Session::take_events`]): каждый получает только то, что ему
//! положено видеть.
//!
//! Перемещения и покупки приказа можно отменить, пока приказ не дошёл до боя, удара
//! или конца: сессия помнит партию в начале исполнения приказа и по просьбе игрока
//! возвращается к ней ([`Session::restart_order`]).
//!
//! Сохранение ([`SaveGame`]) — это настройки партии и журнал команд. Партия
//! восстанавливается повтором журнала ([`replay`]), а отпечаток состояния ([`state_hash`])
//! подтверждает, что повтор привёл туда же.

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::board::SystemId;
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest, Pending};
use crate::engine::{Game, GameConfig};
use crate::error::{RuleError, SetupError};
use crate::event::{Event, EventKind, Visibility};
use crate::player::Seat;
use crate::state::GameState;
use crate::victory::GameResult;
use crate::view::GameView;

/// Участник партии: отвечает на запрос решения командой из его вариантов.
pub trait Participant {
    fn decide(&mut self, request: &DecisionRequest, view: &GameView) -> Command;
}

/// Кто сидит на месте.
pub enum Controller {
    /// Ответы приходят снаружи через [`Session::submit`]: человек или удалённый игрок.
    External,
    /// Отвечает сам, когда сессия продвигается.
    Agent(Box<dyn Participant>),
}

impl fmt::Debug for Controller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Controller::External => f.write_str("External"),
            Controller::Agent(_) => f.write_str("Agent"),
        }
    }
}

/// Команда в журнале партии.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoggedCommand {
    pub seat: Seat,
    #[serde(flatten)]
    pub command: Command,
}

/// Номер формата сохранения. Растёт при несовместимых изменениях формата.
pub const SAVE_FORMAT: u32 = 1;

/// Сохранение партии: из него партия восстанавливается повтором журнала.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveGame {
    pub format: u32,
    /// Версия ядра, которое записало сохранение.
    pub core_version: String,
    /// Зерно, раскладка, фракции и первый игрок.
    pub config: GameConfig,
    pub commands: Vec<LoggedCommand>,
    /// Отпечаток состояния после последней команды, шестнадцатеричный.
    pub state_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    Setup(SetupError),
    /// Участник ответил командой, которой нет среди вариантов.
    IllegalAnswer {
        seat: Seat,
        command: Command,
        error: RuleError,
    },
    /// Число участников не совпадает с числом фракций.
    SeatsMismatch {
        seats: usize,
        factions: usize,
    },
    Replay(ReplayError),
    /// Начать приказ заново сейчас нельзя: см. [`Session::can_restart_order`].
    NothingToRestart,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Setup(error) => write!(f, "setup: {error}"),
            SessionError::IllegalAnswer {
                seat,
                command,
                error,
            } => write!(f, "seat {} answered {command:?}: {error}", seat.0),
            SessionError::SeatsMismatch { seats, factions } => {
                write!(f, "{seats} participants for {factions} factions")
            }
            SessionError::Replay(error) => write!(f, "replay: {error}"),
            SessionError::NothingToRestart => f.write_str("no order to restart"),
        }
    }
}

impl std::error::Error for SessionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    Setup(SetupError),
    UnsupportedFormat(u32),
    /// Команда журнала не подошла: журнал не от этой версии правил или испорчен.
    IllegalCommand {
        index: usize,
        seat: Seat,
        error: RuleError,
    },
    /// Повтор прошёл, но состояние отличается от записанного.
    HashMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReplayError::Setup(error) => write!(f, "setup: {error}"),
            ReplayError::UnsupportedFormat(format) => {
                write!(f, "save format {format}, supported {SAVE_FORMAT}")
            }
            ReplayError::IllegalCommand { index, seat, error } => {
                write!(f, "command #{index} by seat {}: {error}", seat.0)
            }
            ReplayError::HashMismatch { expected, actual } => {
                write!(f, "state hash {actual}, recorded {expected}")
            }
        }
    }
}

impl std::error::Error for ReplayError {}

/// Что произошло за один шаг сессии.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// Участник ответил; все события этого ответа.
    Applied {
        seat: Seat,
        command: Command,
        events: Vec<Event>,
    },
    /// Ждём ответа внешнего участника.
    WaitingForExternal(Vec<Seat>),
    GameOver,
}

/// Отпечаток полного состояния: FNV-1a от его записи в JSON. Порядок полей и коллекций
/// в записи не зависит от запуска, поэтому одинаковые состояния дают одинаковый отпечаток.
pub fn state_hash(state: &GameState) -> u64 {
    let bytes = serde_json::to_vec(state).expect("game state always serializes");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn hex(hash: u64) -> String {
    format!("{hash:016x}")
}

/// Восстановить партию из сохранения и проверить отпечаток состояния.
pub fn replay(content: Arc<Content>, save: &SaveGame) -> Result<Game, ReplayError> {
    let game = replay_unchecked(content, save)?;
    let actual = hex(state_hash(game.state()));
    if actual != save.state_hash {
        return Err(ReplayError::HashMismatch {
            expected: save.state_hash.clone(),
            actual,
        });
    }
    Ok(game)
}

/// Повторить журнал без сверки отпечатка.
pub fn replay_unchecked(content: Arc<Content>, save: &SaveGame) -> Result<Game, ReplayError> {
    if save.format != SAVE_FORMAT {
        return Err(ReplayError::UnsupportedFormat(save.format));
    }
    let (mut game, _) = Game::start(content, &save.config).map_err(ReplayError::Setup)?;
    for (index, logged) in save.commands.iter().enumerate() {
        game.apply(logged.seat, logged.command.clone())
            .map_err(|error| ReplayError::IllegalCommand {
                index,
                seat: logged.seat,
                error,
            })?;
    }
    Ok(game)
}

/// Партия в начале исполнения приказа: к ней можно вернуться, пока игрок только
/// перемещает отряды или покупает.
#[derive(Debug)]
struct OrderCheckpoint {
    seat: Seat,
    system: SystemId,
    /// Длина журнала команд в этой точке.
    log_len: usize,
    game: Game,
}

/// Шаг приказа, который можно переиграть: перемещение или покупка. Здесь игрок не узнаёт
/// ничего скрытого, а бой, удар и конец приказа лежат уже за этими шагами.
fn restartable_step(request: &DecisionRequest) -> Option<SystemId> {
    match request.kind {
        DecisionKind::MoveShips { system }
        | DecisionKind::MoveGroundUnits { system }
        | DecisionKind::DeployUnits { system, .. }
        | DecisionKind::DeployStructure { system, .. } => Some(system),
        _ => None,
    }
}

/// Сессия партии.
#[derive(Debug)]
pub struct Session {
    game: Game,
    config: GameConfig,
    controllers: Vec<Controller>,
    log: Vec<LoggedCommand>,
    /// Ещё не забранные события каждого места.
    inboxes: Vec<Vec<Event>>,
    /// Ещё не забранные общие события: для зрителя и журнала.
    public: Vec<Event>,
    /// Начало исполнения текущего приказа, если его можно переиграть.
    checkpoint: Option<OrderCheckpoint>,
}

impl Session {
    /// Начать партию. Участников столько же, сколько фракций, по местам.
    pub fn start(
        content: Arc<Content>,
        config: GameConfig,
        controllers: Vec<Controller>,
    ) -> Result<Self, SessionError> {
        if controllers.len() != config.factions.len() {
            return Err(SessionError::SeatsMismatch {
                seats: controllers.len(),
                factions: config.factions.len(),
            });
        }
        let (game, events) = Game::start(content, &config).map_err(SessionError::Setup)?;
        let mut session = Self {
            game,
            config,
            inboxes: vec![Vec::new(); controllers.len()],
            controllers,
            log: Vec::new(),
            public: Vec::new(),
            checkpoint: None,
        };
        session.distribute(&events);
        Ok(session)
    }

    /// Продолжить сохранённую партию: журнал повторяется, отпечаток сверяется.
    /// События прошлого не раздаются: клиент получает свежий вид партии.
    pub fn resume(
        content: Arc<Content>,
        save: &SaveGame,
        controllers: Vec<Controller>,
    ) -> Result<Self, SessionError> {
        if controllers.len() != save.config.factions.len() {
            return Err(SessionError::SeatsMismatch {
                seats: controllers.len(),
                factions: save.config.factions.len(),
            });
        }
        let game = replay(content, save).map_err(SessionError::Replay)?;
        Ok(Self {
            game,
            config: save.config.clone(),
            inboxes: vec![Vec::new(); controllers.len()],
            controllers,
            log: save.commands.clone(),
            public: Vec::new(),
            checkpoint: None,
        })
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn config(&self) -> &GameConfig {
        &self.config
    }

    pub fn log(&self) -> &[LoggedCommand] {
        &self.log
    }

    pub fn is_finished(&self) -> bool {
        self.game.pending() == Pending::GameOver
    }

    pub fn result(&self) -> Option<&GameResult> {
        self.game.result()
    }

    /// Запрос решения к этому месту, если он есть.
    pub fn request(&self, seat: Seat) -> Option<DecisionRequest> {
        self.game.pending().for_seat(seat).cloned()
    }

    pub fn view(&self, seat: Seat) -> GameView {
        self.game.view(seat)
    }

    /// Забрать накопленные события, которые видит это место.
    pub fn take_events(&mut self, seat: Seat) -> Vec<Event> {
        self.inboxes
            .get_mut(seat.index())
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Забрать накопленные общие события.
    pub fn take_public_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.public)
    }

    fn distribute(&mut self, events: &[Event]) {
        for (index, inbox) in self.inboxes.iter_mut().enumerate() {
            let seat = Seat(u8::try_from(index).expect("few seats"));
            inbox.extend(events.iter().filter(|e| e.is_visible_to(seat)).cloned());
        }
        self.public.extend(
            events
                .iter()
                .filter(|e| e.visibility == crate::event::Visibility::Public)
                .cloned(),
        );
    }

    /// Применить ответ места. Годится для любого места; внешние участники отвечают только так.
    pub fn submit(&mut self, seat: Seat, command: Command) -> Result<Vec<Event>, RuleError> {
        let events = self.game.apply(seat, command.clone())?;
        let execute = command == Command::Execute;
        self.log.push(LoggedCommand { seat, command });
        self.distribute(&events);
        self.update_checkpoint(seat, execute);
        Ok(events)
    }

    /// Запомнить начало исполнения приказа или забыть его, когда приказ ушёл дальше
    /// перемещений и покупок.
    fn update_checkpoint(&mut self, seat: Seat, execute: bool) {
        let step = self.request(seat).as_ref().and_then(restartable_step);
        if execute {
            self.checkpoint = step.map(|system| OrderCheckpoint {
                seat,
                system,
                log_len: self.log.len(),
                game: self.game.clone(),
            });
            return;
        }
        let keep = self
            .checkpoint
            .as_ref()
            .is_some_and(|point| point.seat == seat && step == Some(point.system));
        if !keep {
            self.checkpoint = None;
        }
    }

    /// Можно ли этому месту начать текущий приказ заново: оно уже что-то переместило
    /// или купило этим приказом, приказ ещё не дошёл до боя, удара или конца, никто
    /// другой с тех пор не ходил и случайность не тратилась.
    pub fn can_restart_order(&self, seat: Seat) -> bool {
        self.checkpoint.as_ref().is_some_and(|point| {
            point.seat == seat
                && self.log.len() > point.log_len
                && self.log[point.log_len..]
                    .iter()
                    .all(|logged| logged.seat == seat)
                && point.game.state().rng == self.game.state().rng
        })
    }

    /// Начать текущий приказ заново: партия возвращается в начало его исполнения,
    /// отменённые команды уходят из журнала. Все получают событие
    /// [`EventKind::OrderRestarted`]; положение фигур клиент берёт из свежего вида.
    pub fn restart_order(&mut self, seat: Seat) -> Result<Vec<Event>, SessionError> {
        if !self.can_restart_order(seat) {
            return Err(SessionError::NothingToRestart);
        }
        let point = self.checkpoint.as_ref().expect("checked above");
        self.game = point.game.clone();
        self.log.truncate(point.log_len);
        let events = vec![Event {
            visibility: Visibility::Public,
            kind: EventKind::OrderRestarted {
                seat,
                system: point.system,
            },
        }];
        self.distribute(&events);
        Ok(events)
    }

    /// Дать ответить одному боту, которого ждёт ядро. Если ждут только внешних участников,
    /// ничего не меняется.
    pub fn step(&mut self) -> Result<Progress, SessionError> {
        let Pending::Decisions(requests) = self.game.pending() else {
            return Ok(Progress::GameOver);
        };
        let agent = requests.iter().find(|request| {
            matches!(
                self.controllers.get(request.seat.index()),
                Some(Controller::Agent(_))
            )
        });
        let Some(request) = agent else {
            return Ok(Progress::WaitingForExternal(
                requests.iter().map(|r| r.seat).collect(),
            ));
        };
        let seat = request.seat;
        let view = self.game.view(seat);
        let Some(Controller::Agent(participant)) = self.controllers.get_mut(seat.index()) else {
            unreachable!("found above");
        };
        let command = participant.decide(request, &view);
        let events =
            self.submit(seat, command.clone())
                .map_err(|error| SessionError::IllegalAnswer {
                    seat,
                    command: command.clone(),
                    error,
                })?;
        Ok(Progress::Applied {
            seat,
            command,
            events,
        })
    }

    /// Продвигать партию, пока отвечают боты: до конца партии или до запроса к внешнему
    /// участнику.
    pub fn run(&mut self) -> Result<Progress, SessionError> {
        loop {
            match self.step()? {
                Progress::Applied { .. } => {}
                other => return Ok(other),
            }
        }
    }

    /// Сохранение партии в текущем положении.
    pub fn save(&self) -> SaveGame {
        SaveGame {
            format: SAVE_FORMAT,
            core_version: crate::VERSION.to_owned(),
            config: self.config.clone(),
            commands: self.log.clone(),
            state_hash: hex(state_hash(self.game.state())),
        }
    }
}
