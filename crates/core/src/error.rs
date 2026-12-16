//! Ошибки ядра: команда не по правилам и некорректная подготовка партии.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::player::Seat;

/// Команда отвергнута. Состояние партии при этом не меняется.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum RuleError {
    GameOver,
    /// От этого игрока сейчас решения не ждут.
    NotYourDecision {
        seat: Seat,
    },
    /// Такой команды нет среди допустимых вариантов.
    IllegalCommand,
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleError::GameOver => write!(f, "the game is over"),
            RuleError::NotYourDecision { seat } => {
                write!(f, "no decision is expected from seat {}", seat.0)
            }
            RuleError::IllegalCommand => write!(f, "the command is not among the legal options"),
        }
    }
}

impl std::error::Error for RuleError {}

/// Партию нельзя начать с такими настройками.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupError {
    UnknownSetup(String),
    UnknownFaction(String),
    /// Раскладка рассчитана на другой набор фракций.
    FactionsMismatch {
        setup: String,
    },
    /// Первый игрок задан местом, которого нет за столом.
    FirstPlayerNotSeated(Seat),
    /// Играют от двух до четырёх игроков.
    PlayerCount(usize),
    /// В каталоге не хватает нейтральных систем, чтобы раздать каждому по две.
    NotEnoughSystems,
}

impl fmt::Display for SetupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetupError::UnknownSetup(id) => write!(f, "unknown setup `{id}`"),
            SetupError::UnknownFaction(id) => write!(f, "unknown faction `{id}`"),
            SetupError::FactionsMismatch { setup } => {
                write!(f, "setup `{setup}` is made for a different set of factions")
            }
            SetupError::FirstPlayerNotSeated(seat) => {
                write!(f, "first player seat {} is not at the table", seat.0)
            }
            SetupError::PlayerCount(count) => {
                write!(f, "{count} players, a game takes two to four")
            }
            SetupError::NotEnoughSystems => {
                f.write_str("not enough neutral systems to deal two to every player")
            }
        }
    }
}

impl std::error::Error for SetupError {}
