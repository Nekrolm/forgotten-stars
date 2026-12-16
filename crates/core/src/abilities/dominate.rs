//! Способности фракций на втором шаге приказа господства.
//!
//! Способность описана в данных фракции (`content/factions.toml`, [`DominateAbility`]).
//! Игрок применяет её не больше раза за приказ или отказывается (`Command::Done`).
//!
//! - **Замена** (`promote`): заплатить снабжение и заменить свой отряд на мире активной
//!   системы на отряд следующей ступени из запаса. Заменённый отряд уходит в запас, новый
//!   встаёт в строй, даже если прежний дрогнул. Нужна свободная фигурка нового вида.
//! - **Переброска** (`relocate`): перевести свой отряд заданного вида с мира активной системы
//!   на свой или ничей мир соседней системы. Это перемещение, поэтому шторм на границе систем
//!   его запрещает, если способности не разрешают пересекать шторм. Дрогнувший отряд тоже
//!   можно перевести, он остаётся дрогнувшим: ограничение на дрогнувших относится к движению
//!   приказом наступления.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, SystemId};
use crate::content::{Content, DominateAbility};
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step, faction_of};
use crate::event::EventKind;
use crate::modifiers;
use crate::pieces::{AreaStatus, UnitClass, UnitId};
use crate::player::Seat;
use crate::state::GameState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FactionAbilityFrame {
    seat: Seat,
    system: SystemId,
    used: bool,
}

impl FactionAbilityFrame {
    pub fn new(seat: Seat, system: SystemId) -> Self {
        Self {
            seat,
            system,
            used: false,
        }
    }
}

/// Варианты применения способности. Отряды одного вида и состояния в одной области
/// неразличимы, поэтому каждый такой набор даёт один вариант.
pub(crate) fn options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<Command> {
    let faction = faction_of(content, state, seat);
    let Some(ability) = &faction.dominate else {
        return Vec::new();
    };
    let board = state.board();
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    let own_units = board
        .areas_of(system)
        .filter(|area| area.is_world())
        .flat_map(|area| state.pieces().units_in(area.id))
        .filter(|unit| unit.owner == seat);
    match ability {
        DominateAbility::Promote { materiel, steps } => {
            if state.player(seat).materiel.amount() < *materiel {
                return Vec::new();
            }
            for unit in own_units {
                for step in steps.iter().filter(|step| step.from == unit.kind) {
                    if !effects::figure_available(state, faction, seat, &step.to) {
                        continue;
                    }
                    if seen.insert((unit.area, unit.kind.clone(), unit.routed, step.to.clone())) {
                        result.push(Command::ReplaceUnit {
                            unit: unit.id,
                            with: step.to.clone(),
                        });
                    }
                }
            }
        }
        DominateAbility::Relocate { unit: kind } => {
            let destinations = relocation_targets(state, seat, system);
            for unit in own_units.filter(|unit| unit.kind == *kind) {
                if !seen.insert((unit.area, unit.kind.clone(), unit.routed, String::new())) {
                    continue;
                }
                for &to in &destinations {
                    result.push(Command::MoveUnit { unit: unit.id, to });
                }
            }
        }
    }
    result
}

/// Свои и ничьи миры соседних систем, куда можно перевести отряд с учётом штормов.
fn relocation_targets(state: &GameState, seat: Seat, system: SystemId) -> Vec<AreaId> {
    let board = state.board();
    let mut targets = Vec::new();
    for neighbour in board.adjacent_systems(system) {
        let border = board
            .border_between(system, neighbour)
            .expect("adjacent systems share a border");
        if board.has_storm(border) && !modifiers::can_cross_storm(state, seat, UnitClass::Ground) {
            continue;
        }
        for area in board.areas_of(neighbour).filter(|area| area.is_world()) {
            let status = state.pieces().status(area.id, seat);
            if matches!(status, AreaStatus::Friendly | AreaStatus::Uncontrolled) {
                targets.push(area.id);
            }
        }
    }
    targets
}

fn replace(ctx: &mut Ctx<'_>, seat: Seat, old: UnitId, with: &str) {
    let faction = ctx.faction(seat);
    let Some(DominateAbility::Promote { materiel, .. }) = &faction.dominate else {
        unreachable!("replacement is offered only by the promote ability");
    };
    effects::spend_materiel(ctx, seat, *materiel);
    let removed = ctx
        .state
        .pieces
        .remove_unit(old)
        .expect("option names a unit on the board");
    let class = faction.unit(with).expect("validated ability").class;
    let unit = ctx.state.pieces.add_unit(seat, with, class, removed.area);
    ctx.emit(EventKind::UnitReplaced {
        seat,
        old,
        old_kind: removed.kind,
        unit,
        kind: with.to_owned(),
        area: removed.area,
    });
}

impl Step for FactionAbilityFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        if self.used || options(ctx.content, ctx.state, self.seat, self.system).is_empty() {
            return Flow::Done(FrameResult::Finished);
        }
        Flow::Await
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        if self.used {
            return Vec::new();
        }
        let mut options = options(content, state, self.seat, self.system);
        options.push(Command::Done);
        vec![DecisionRequest {
            seat: self.seat,
            kind: DecisionKind::FactionAbility {
                system: self.system,
            },
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        self.used = true;
        let used = |ctx: &mut Ctx<'_>| {
            let faction = ctx.faction(seat).id.clone();
            ctx.emit(EventKind::FactionAbilityUsed { seat, faction });
        };
        match command {
            Command::Done => {}
            Command::ReplaceUnit { unit, with } => {
                used(ctx);
                replace(ctx, seat, unit, &with);
            }
            Command::MoveUnit { unit, to } => {
                used(ctx);
                effects::move_unit(ctx, unit, to);
            }
            other => unreachable!("faction ability got {other:?}"),
        }
    }
}
