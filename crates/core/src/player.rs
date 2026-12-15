//! Идентификаторы участников партии.

use serde::{Deserialize, Serialize};

/// Наименьшее и наибольшее число игроков в партии.
pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 4;

/// Место за столом, от 0 по часовой стрелке. Порядок мест задаёт порядок хода.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Seat(pub u8);

impl Seat {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}
