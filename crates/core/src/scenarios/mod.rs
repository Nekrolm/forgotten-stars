//! Сценарные тесты: заданная позиция, последовательность команд, ожидаемые события.
//!
//! Позиция готовится через `testkit::Scenario`. Партия на двоих по раскладке `duel`:
//!
//! ```text
//!   (0,0) home-wardens  (1,0) n01  ║ (2,0) n02
//!   (0,1) n03          ║ (1,1) n04    (2,1) home-choir
//! ```
//!
//! Штормы (║) лежат между n01 и n02 и между n03 и n04.

mod abilities;
mod advance;
mod capacity;
mod cards;
mod clans;
mod combat;
mod deploy;
mod dominate;
mod engine;
mod events;
mod multiplayer;
mod operations;
mod orbital;
mod order_upgrades;
mod planning;
mod refresh;
mod remnant;
mod schemes;
mod setup;
mod upgrade_cards;
mod upgrades;
mod victory;
mod view;
