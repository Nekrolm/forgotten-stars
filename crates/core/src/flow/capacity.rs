//! Проверка вместимости после приказа: каждый игрок уничтожает свои отряды сверх
//! вместимости области, выбирая их сам.
//!
//! Игроки выбирают независимо друг от друга и в любом порядке: выбор одного не влияет на
//! выбор другого, поэтому запросы выдаются всем сразу. Если выбирать не из чего (все
//! лишние отряды одного вида и в одном состоянии), отряды уничтожаются без запроса.
//!
//! Та же проверка, ограниченная одной областью и одним игроком, идёт сразу после
//! отступления: отступивший уничтожает свои отряды сверх вместимости области, куда отступил.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step};
use crate::event::DestroyCause;
use crate::modifiers;
use crate::pieces::UnitId;
use crate::player::Seat;
use crate::state::GameState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CapacityFrame {
    /// Проверить только эту область и только этого игрока. Пусто — все области и все игроки.
    scope: Option<(Seat, AreaId)>,
}

impl CapacityFrame {
    /// Проверка после приказа: все игроки, все области.
    pub fn after_order() -> Self {
        Self { scope: None }
    }

    /// Проверка после отступления: только область, куда отступил игрок.
    pub fn after_retreat(seat: Seat, area: AreaId) -> Self {
        Self {
            scope: Some((seat, area)),
        }
    }

    fn seats(&self, state: &GameState) -> Vec<Seat> {
        match self.scope {
            Some((seat, _)) => vec![seat],
            None => state.turn_order(),
        }
    }

    fn excess(&self, state: &GameState, seat: Seat) -> Vec<(AreaId, u8)> {
        excess(state, seat)
            .into_iter()
            .filter(|&(area, _)| self.scope.is_none_or(|(_, only)| only == area))
            .collect()
    }
}

/// Области, где у игрока отрядов больше вместимости, и сколько лишних.
pub(crate) fn excess(state: &GameState, seat: Seat) -> Vec<(AreaId, u8)> {
    state
        .board()
        .areas()
        .iter()
        .filter_map(|area| {
            let count = state.pieces().unit_count(seat, area.id);
            let capacity = usize::from(modifiers::unit_capacity(state, seat, area.id));
            (count > capacity).then(|| {
                let extra = u8::try_from(count - capacity).expect("few units in an area");
                (area.id, extra)
            })
        })
        .collect()
}

/// Различимые варианты выбора в области: по одному отряду каждого вида и состояния.
fn choices(state: &GameState, seat: Seat, area: AreaId) -> Vec<UnitId> {
    let mut groups: BTreeMap<(&str, bool), UnitId> = BTreeMap::new();
    for unit in state.pieces().units_in(area).filter(|u| u.owner == seat) {
        groups
            .entry((unit.kind.as_str(), unit.routed))
            .or_insert(unit.id);
    }
    groups.into_values().collect()
}

impl Step for CapacityFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        let mut waiting = false;
        for seat in self.seats(ctx.state) {
            for (area, extra) in self.excess(ctx.state, seat) {
                if choices(ctx.state, seat, area).len() > 1 {
                    waiting = true;
                    continue;
                }
                let doomed: Vec<UnitId> = ctx
                    .state
                    .pieces
                    .units_in(area)
                    .filter(|u| u.owner == seat)
                    .map(|u| u.id)
                    .take(usize::from(extra))
                    .collect();
                for unit in doomed {
                    effects::destroy_unit(ctx, unit, DestroyCause::Capacity);
                }
            }
        }
        if waiting {
            Flow::Await
        } else {
            Flow::Done(FrameResult::Finished)
        }
    }

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        self.seats(state)
            .into_iter()
            .filter_map(|seat| {
                let (area, extra) = self.excess(state, seat).into_iter().next()?;
                Some(DecisionRequest {
                    seat,
                    kind: DecisionKind::DestroyExcess {
                        area,
                        excess: extra,
                    },
                    options: choices(state, seat, area)
                        .into_iter()
                        .map(|unit| Command::DestroyUnit { unit })
                        .collect(),
                })
            })
            .collect()
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, _seat: Seat, command: Command) {
        let Command::DestroyUnit { unit } = command else {
            unreachable!("capacity check got {command:?}");
        };
        effects::destroy_unit(ctx, unit, DestroyCause::Capacity);
    }
}
