//! События ядра. Клиент строит по ним анимации, триггеры способностей подписываются на них.
//!
//! Событие либо общее, либо личное для одного игрока. Сессия раздаёт каждому только то,
//! что ему положено видеть, см. [`Event::is_visible_to`].

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, SystemId};
use crate::economy::AssetKind;
use crate::orders::OrderKind;
use crate::pieces::{StructureId, StructureKind, UnitId};
use crate::player::Seat;
use crate::round::Phase;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "to", content = "seat", rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Private(Seat),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub visibility: Visibility,
    #[serde(flatten)]
    pub kind: EventKind,
}

impl Event {
    pub fn is_visible_to(&self, seat: Seat) -> bool {
        match self.visibility {
            Visibility::Public => true,
            Visibility::Private(owner) => owner == seat,
        }
    }
}

/// Отобрать события, которые видит игрок.
pub fn visible_to(events: &[Event], seat: Seat) -> Vec<Event> {
    events
        .iter()
        .filter(|event| event.is_visible_to(seat))
        .cloned()
        .collect()
}

/// Почему отряд или постройка уничтожены.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DestroyCause {
    /// Сверх вместимости области после приказа.
    Capacity,
    Combat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EventKind {
    GameStarted {
        first_player: Seat,
    },
    RoundStarted {
        round: u8,
    },
    PhaseStarted {
        phase: Phase,
    },
    /// Игрок положил приказ лицом вниз. Вид приказа скрыт.
    OrderPlaced {
        seat: Seat,
        system: SystemId,
    },
    /// Личное событие для того, кто положил приказ: какой это приказ.
    OwnOrderPlaced {
        system: SystemId,
        kind: OrderKind,
    },
    /// У игрока нет приказа сверху ни одной стопки, его ход пропущен.
    TurnSkipped {
        seat: Seat,
    },
    OrderRevealed {
        seat: Seat,
        system: SystemId,
        kind: OrderKind,
    },
    /// Приказ не исполнен, жетон лёг на колоду событий.
    OrderDeferred {
        seat: Seat,
        system: SystemId,
        kind: OrderKind,
    },
    OrderResolved {
        seat: Seat,
        system: SystemId,
        kind: OrderKind,
        /// Жетон лёг на колоду событий, а не вернулся в запас.
        to_event_deck: bool,
    },
    UnitPurchased {
        seat: Seat,
        unit: UnitId,
        kind: String,
        area: AreaId,
        materiel: u8,
        cache: bool,
        forge: u8,
    },
    StructurePurchased {
        seat: Seat,
        structure: StructureId,
        kind: StructureKind,
        area: AreaId,
        materiel: u8,
        cache: bool,
    },
    AssetGained {
        seat: Seat,
        kind: AssetKind,
    },
    /// Жетон не выдан: у игрока уже три жетона этого вида.
    AssetAtLimit {
        seat: Seat,
        kind: AssetKind,
    },
    UnitMoved {
        unit: UnitId,
        from: AreaId,
        to: AreaId,
    },
    /// В области оказались фигуры двух фракций.
    AreaContested {
        area: AreaId,
        /// Спор возник из-за наступления, а не из-за способности.
        by_advance: bool,
    },
    CombatStarted {
        area: AreaId,
        attacker: Seat,
        defender: Seat,
    },
    CombatEnded {
        area: AreaId,
        winner: Seat,
    },
    UnitDestroyed {
        unit: UnitId,
        owner: Seat,
        kind: String,
        area: AreaId,
        cause: DestroyCause,
    },
    RoundEnded {
        round: u8,
    },
    GameEnded,
}
