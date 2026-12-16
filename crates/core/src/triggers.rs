//! Шина событий для триггеров способностей.
//!
//! Каждое событие ядра проходит через [`Triggers::matching`]. Сработавший триггер не
//! разыгрывается сразу посреди чужого шага: он ставит реакцию в очередь состояния, и автомат
//! разыгрывает её, как только текущий шаг вернёт управление (см. `engine::driver`). Реакция
//! превращается в шаг розыгрыша через `abilities::reaction_frame`.

use serde::{Deserialize, Serialize};

use crate::event::{Event, EventKind};
use crate::modifiers::{Duration, Source};
use crate::player::Seat;

/// Чьё событие интересует триггер относительно его владельца.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whose {
    Own,
    Opponent,
    Any,
}

impl Whose {
    fn accepts(self, owner: Seat, subject: Seat) -> bool {
        match self {
            Whose::Own => owner == subject,
            Whose::Opponent => owner != subject,
            Whose::Any => true,
        }
    }
}

/// На какие события подписан триггер. Список взят из `docs/effect-hooks.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case")]
pub enum TriggerEvent {
    UnitDestroyed {
        whose: Whose,
    },
    AssetGained {
        whose: Whose,
    },
    /// Область стала спорной не из-за наступления.
    AreaContestedByEffect,
    OrderRevealed {
        whose: Whose,
    },
    /// Отряд или жетон подкрепления в бою стал дрогнувшим.
    UnitRouted {
        whose: Whose,
    },
    /// Игрок получил боевой жетон.
    CombatTokenGained {
        whose: Whose,
    },
    /// Игрок передвинул шторм в фазе обновления.
    StormMoved {
        whose: Whose,
    },
}

impl TriggerEvent {
    fn matches(self, owner: Seat, event: &EventKind) -> bool {
        match (self, event) {
            (
                TriggerEvent::UnitDestroyed { whose },
                EventKind::UnitDestroyed { owner: subject, .. },
            )
            | (TriggerEvent::AssetGained { whose }, EventKind::AssetGained { seat: subject, .. })
            | (
                TriggerEvent::OrderRevealed { whose },
                EventKind::OrderRevealed { seat: subject, .. },
            )
            | (TriggerEvent::UnitRouted { whose }, EventKind::UnitRouted { owner: subject, .. })
            | (
                TriggerEvent::CombatTokenGained { whose },
                EventKind::CombatTokenGained {
                    seat: subject,
                    mirrored: false,
                    ..
                },
            )
            | (TriggerEvent::StormMoved { whose }, EventKind::StormMoved { seat: subject, .. }) => {
                whose.accepts(owner, *subject)
            }
            (
                TriggerEvent::AreaContestedByEffect,
                EventKind::AreaContested {
                    by_advance: false, ..
                },
            ) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub owner: Seat,
    pub source: Source,
    pub duration: Duration,
    pub on: TriggerEvent,
}

/// Сработавший триггер вместе с событием, которое его вызвало.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    pub owner: Seat,
    pub source: Source,
    pub event: EventKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Triggers {
    active: Vec<Trigger>,
}

impl Triggers {
    pub fn add(&mut self, trigger: Trigger) {
        self.active.push(trigger);
    }

    pub fn expire(&mut self, duration: Duration) {
        self.active.retain(|trigger| trigger.duration != duration);
    }

    pub fn iter(&self) -> impl Iterator<Item = &Trigger> {
        self.active.iter()
    }

    /// Реакции на событие в порядке добавления триггеров. Личные события триггеры не видят:
    /// иначе по реакции можно было бы догадаться о скрытом.
    pub fn matching(&self, event: &Event) -> Vec<Reaction> {
        if event.visibility != crate::event::Visibility::Public {
            return Vec::new();
        }
        self.active
            .iter()
            .filter(|trigger| trigger.on.matches(trigger.owner, &event.kind))
            .map(|trigger| Reaction {
                owner: trigger.owner,
                source: trigger.source.clone(),
                event: event.kind.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::AreaId;
    use crate::event::{DestroyCause, Visibility};
    use crate::pieces::UnitId;

    fn destroyed(owner: u8) -> Event {
        Event {
            visibility: Visibility::Public,
            kind: EventKind::UnitDestroyed {
                unit: UnitId(1),
                owner: Seat(owner),
                kind: "x".into(),
                area: AreaId(0),
                cause: DestroyCause::Combat,
            },
        }
    }

    fn trigger(on: TriggerEvent, duration: Duration) -> Trigger {
        Trigger {
            owner: Seat(0),
            source: Source::Card("test".into()),
            duration,
            on,
        }
    }

    #[test]
    fn trigger_fires_only_for_the_chosen_side() {
        let mut triggers = Triggers::default();
        triggers.add(trigger(
            TriggerEvent::UnitDestroyed {
                whose: Whose::Opponent,
            },
            Duration::Combat,
        ));
        assert_eq!(triggers.matching(&destroyed(1)).len(), 1);
        assert!(triggers.matching(&destroyed(0)).is_empty());
        triggers.expire(Duration::Combat);
        assert!(triggers.matching(&destroyed(1)).is_empty());
    }

    #[test]
    fn contested_trigger_ignores_advances() {
        let mut triggers = Triggers::default();
        triggers.add(trigger(
            TriggerEvent::AreaContestedByEffect,
            Duration::Permanent,
        ));
        let contested = |by_advance| Event {
            visibility: Visibility::Public,
            kind: EventKind::AreaContested {
                area: AreaId(3),
                by_advance,
            },
        };
        assert!(triggers.matching(&contested(true)).is_empty());
        assert_eq!(triggers.matching(&contested(false)).len(), 1);
    }

    #[test]
    fn storm_trigger_fires_when_another_player_moves_a_storm() {
        let mut triggers = Triggers::default();
        triggers.add(trigger(
            TriggerEvent::StormMoved {
                whose: Whose::Opponent,
            },
            Duration::Permanent,
        ));
        let moved = |seat| Event {
            visibility: Visibility::Public,
            kind: EventKind::StormMoved {
                seat: Seat(seat),
                from: crate::board::Border::Vertical { x: 1, y: 0 },
                to: crate::board::Border::Vertical { x: 2, y: 0 },
                direction: crate::storm::Direction::East,
            },
        };
        assert_eq!(triggers.matching(&moved(1)).len(), 1);
        assert!(triggers.matching(&moved(0)).is_empty());
    }

    #[test]
    fn private_events_never_trigger() {
        let mut triggers = Triggers::default();
        triggers.add(trigger(
            TriggerEvent::UnitDestroyed { whose: Whose::Any },
            Duration::Permanent,
        ));
        let mut event = destroyed(1);
        event.visibility = Visibility::Private(Seat(1));
        assert!(triggers.matching(&event).is_empty());
    }
}
