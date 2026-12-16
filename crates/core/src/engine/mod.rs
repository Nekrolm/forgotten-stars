//! Автомат партии: запрос решения, команда, события, вид партии для игрока.
//!
//! Интерфейс описан в `docs/architecture.md`: [`Game::pending`], [`Game::apply`],
//! [`Game::view`]. Устройство стека шагов описано в [`frame`].

pub(crate) mod driver;
pub(crate) mod frame;

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::decision::{Command, Pending};
use crate::error::{RuleError, SetupError};
use crate::event::Event;
use crate::player::Seat;
use crate::setup;
use crate::state::GameState;
use crate::view::GameView;

use frame::{Ctx, Step};

/// Как строится поле партии.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupMode {
    /// Готовая раскладка из `content/setups.toml`: быстрый старт.
    #[default]
    Preset,
    /// Полная процедура подготовки по правилам: игроки сами выкладывают системы, силы,
    /// цели и штормы.
    Full,
}

/// Настройки новой партии.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameConfig {
    pub seed: u64,
    /// Идентификатор готовой раскладки из `content/setups.toml`. Пустая строка — раскладка
    /// по умолчанию для этого числа игроков. В полной процедуре не используется.
    #[serde(default)]
    pub setup: String,
    /// Фракции по местам за столом, начиная с места 0.
    pub factions: Vec<String>,
    /// Первый игрок. Если не задан, выбирается случайно, как в правилах.
    #[serde(default)]
    pub first_player: Option<Seat>,
    /// Готовая раскладка или полная процедура подготовки.
    #[serde(default)]
    pub mode: SetupMode,
}

impl GameConfig {
    /// Партия по готовой раскладке со случайным первым игроком.
    pub fn new(seed: u64, setup: &str, factions: &[&str]) -> Self {
        Self {
            seed,
            setup: setup.to_owned(),
            factions: factions.iter().map(|&f| f.to_owned()).collect(),
            first_player: None,
            mode: SetupMode::Preset,
        }
    }

    /// Партия по готовой раскладке по умолчанию для этого числа игроков.
    pub fn preset(seed: u64, factions: &[&str]) -> Self {
        Self::new(seed, "", factions)
    }

    /// Партия с полной процедурой подготовки.
    pub fn full(seed: u64, factions: &[&str]) -> Self {
        Self {
            mode: SetupMode::Full,
            ..Self::new(seed, "", factions)
        }
    }
}

/// Партия: данные игры и состояние. Единственный способ изменить состояние — [`Game::apply`].
#[derive(Debug, Clone)]
pub struct Game {
    pub(crate) content: Arc<Content>,
    pub(crate) state: GameState,
}

impl Game {
    /// Начать партию. Возвращает партию и события подготовки.
    pub fn start(
        content: Arc<Content>,
        config: &GameConfig,
    ) -> Result<(Self, Vec<Event>), SetupError> {
        let mut events = Vec::new();
        let state = setup::build(&content, config, &mut events)?;
        let mut game = Self { content, state };
        driver::drive(&game.content, &mut game.state, &mut events);
        Ok((game, events))
    }

    /// Продолжить сохранённую партию.
    pub fn resume(content: Arc<Content>, state: GameState) -> Self {
        Self { content, state }
    }

    pub fn content(&self) -> &Content {
        &self.content
    }

    /// Полное состояние, включая скрытое. Для сохранения и тестов, но не для клиента.
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// Чего ядро ждёт сейчас.
    pub fn pending(&self) -> Pending {
        if self.state.finished {
            return Pending::GameOver;
        }
        let top = self
            .state
            .stack
            .last()
            .expect("an unfinished game always has a step");
        let requests = top.requests(&self.content, &self.state);
        debug_assert!(
            !requests.is_empty() && requests.iter().all(|r| !r.options.is_empty()),
            "a waiting step must ask something: {top:?}"
        );
        Pending::Decisions(requests)
    }

    /// Применить команду игрока. При ошибке состояние не меняется.
    pub fn apply(&mut self, seat: Seat, command: Command) -> Result<Vec<Event>, RuleError> {
        let pending = self.pending();
        let Pending::Decisions(requests) = pending else {
            return Err(RuleError::GameOver);
        };
        let request = requests
            .iter()
            .find(|request| request.seat == seat)
            .ok_or(RuleError::NotYourDecision { seat })?;
        if !request.options.contains(&command) {
            return Err(RuleError::IllegalCommand);
        }
        let mut events = Vec::new();
        let mut frame = self.state.stack.pop().expect("checked by pending");
        frame.answer(
            &mut Ctx::new(&self.content, &mut self.state, &mut events),
            seat,
            command,
        );
        self.state.stack.push(frame);
        driver::drive(&self.content, &mut self.state, &mut events);
        Ok(events)
    }

    /// Итог партии, когда она окончена.
    pub fn result(&self) -> Option<&crate::victory::GameResult> {
        self.state.result()
    }

    /// Партия глазами игрока, без скрытой информации.
    pub fn view(&self, seat: Seat) -> GameView {
        GameView::new(&self.content, &self.state, &self.pending(), seat)
    }
}
