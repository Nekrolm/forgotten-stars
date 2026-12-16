//! Ядро правил.
//!
//! Чистая библиотека: никакого ввода-вывода, времени, потоков и зависимостей от движка.
//! Вся случайность идёт через [`rng::Rng`] с явным зерном, поэтому партия полностью
//! воспроизводится по зерну и журналу команд. Подробности в `docs/architecture.md`.
//!
//! Вход в ядро — [`Game`]: [`Game::pending`] говорит, какого решения ждёт партия,
//! [`Game::apply`] принимает команду и возвращает события, [`Game::view`] показывает
//! партию глазами игрока. Карта модулей приведена в `docs/architecture.md`.

pub mod board;
pub mod combat;
pub mod content;
pub mod decision;
pub mod dice;
pub mod economy;
pub mod error;
pub mod event;
pub mod invariants;
pub mod modifiers;
pub mod orbital;
pub mod orders;
pub mod pieces;
pub mod player;
pub mod rng;
pub mod round;
pub mod session;
pub mod state;
pub mod storm;
pub mod system;
pub mod triggers;
pub mod victory;
pub mod view;

mod abilities;
mod effects;
mod engine;
mod flow;
mod ops;
mod setup;

#[cfg(test)]
mod scenarios;
#[cfg(test)]
mod testkit;

pub use combat::{CombatOutcome, CombatSetup};
pub use decision::{Command, DecisionKind, DecisionRequest, Pending};
pub use engine::{Game, GameConfig, SetupMode};
pub use error::{RuleError, SetupError};
pub use event::{Event, EventKind, Visibility};
pub use flow::{SETUP_ORIGIN, SetupHand, SetupView, legal_cells, order_systems};

/// Версия ядра. Клиент и сервер сверяют её при подключении.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
