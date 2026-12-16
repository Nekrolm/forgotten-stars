//! Приказ наступления: корабли, затем наземные отряды, затем бой или орбитальный удар.

use serde::{Deserialize, Serialize};

use super::movement::Movement;
use crate::abilities::{self, UpgradePlace, upgrades};
use crate::board::SystemId;
use crate::combat::{CombatFrame, CombatSetup};
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::EventKind;
use crate::modifiers;
use crate::orbital;
use crate::player::Seat;
use crate::state::GameState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    /// Начало приказа: улучшения приказа, затем окно замыслов.
    Start,
    Window,
    Ships,
    Ground,
    /// Движение закончено: бой, если есть спорная область, иначе орбитальный удар.
    Resolve,
    /// Бой закончился: улучшение может разрешить орбитальный удар.
    AfterCombat,
    /// Удар после боя, если улучшение его разрешило.
    StrikeAfterCombat,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AdvanceFrame {
    movement: Movement,
    stage: Stage,
}

impl AdvanceFrame {
    pub fn new(seat: Seat, system: SystemId) -> Self {
        Self {
            movement: Movement::new(seat, system),
            stage: Stage::Start,
        }
    }

    fn enter_ground_step(&mut self, state: &GameState) {
        self.movement.start_ground_step(state);
        self.stage = Stage::Ground;
    }

    fn moves(&self, state: &GameState) -> Vec<Command> {
        let moves = match self.stage {
            Stage::Ships => self.movement.ship_moves(state),
            Stage::Ground => self.movement.ground_moves(state),
            _ => Vec::new(),
        };
        moves
            .into_iter()
            .map(|(unit, to)| Command::MoveUnit { unit, to })
            .collect()
    }
}

impl Step for AdvanceFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match self.stage {
                Stage::Start => {
                    self.stage = Stage::Window;
                    let (seat, system) = (self.movement.seat, self.movement.active);
                    if let Some(frame) = upgrades::offer(ctx, seat, system, UpgradePlace::Advance) {
                        return Flow::Push(frame);
                    }
                }
                Stage::Window => {
                    self.stage = Stage::Ships;
                    let (seat, system) = (self.movement.seat, self.movement.active);
                    if let Some(frame) = abilities::advance_window(ctx, seat, system) {
                        return Flow::Push(frame);
                    }
                }
                Stage::Ships => {
                    if !self.moves(ctx.state).is_empty() {
                        return Flow::Await;
                    }
                    self.enter_ground_step(ctx.state);
                }
                Stage::Ground => {
                    if !self.moves(ctx.state).is_empty() {
                        return Flow::Await;
                    }
                    self.stage = Stage::Resolve;
                }
                Stage::Resolve => {
                    self.stage = Stage::Finished;
                    if let Some(area) = self.movement.contested {
                        self.stage = Stage::AfterCombat;
                        let (seat, system) = (self.movement.seat, self.movement.active);
                        upgrades::reinforce_abroad(ctx, seat, system);
                        let setup = CombatSetup::after_advance(ctx.state, area, &self.movement);
                        return Flow::Push(Frame::Combat(CombatFrame::new(setup)));
                    }
                    if let Some(frame) =
                        orbital::offer(ctx, self.movement.seat, self.movement.active)
                    {
                        return Flow::Push(frame);
                    }
                }
                Stage::AfterCombat => {
                    self.stage = Stage::StrikeAfterCombat;
                    let (seat, system) = (self.movement.seat, self.movement.active);
                    let place = UpgradePlace::AfterCombat;
                    if let Some(frame) = upgrades::offer(ctx, seat, system, place) {
                        return Flow::Push(frame);
                    }
                }
                Stage::StrikeAfterCombat => {
                    self.stage = Stage::Finished;
                    let (seat, system) = (self.movement.seat, self.movement.active);
                    if modifiers::allows(ctx.state, seat, modifiers::Rule::StrikeAfterCombat)
                        && let Some(frame) = orbital::offer(ctx, seat, system)
                    {
                        return Flow::Push(frame);
                    }
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            }
        }
    }

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let system = self.movement.active;
        let kind = match self.stage {
            Stage::Ships => DecisionKind::MoveShips { system },
            Stage::Ground => DecisionKind::MoveGroundUnits { system },
            _ => return Vec::new(),
        };
        let mut options = self.moves(state);
        options.push(Command::Done);
        vec![DecisionRequest {
            seat: self.movement.seat,
            kind,
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, _seat: Seat, command: Command) {
        match (self.stage, command) {
            (Stage::Ships | Stage::Ground, Command::MoveUnit { unit, to }) => {
                let from = ctx
                    .state
                    .pieces
                    .unit(unit)
                    .expect("option names a unit")
                    .area;
                let via = if self.stage == Stage::Ground {
                    self.movement
                        .ground_route(ctx.state, from, to)
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                effects::move_unit_via(ctx, unit, to, via);
                if self.movement.record(ctx.state, unit, from, to) {
                    ctx.emit(EventKind::AreaContested {
                        area: to,
                        by_advance: true,
                    });
                }
            }
            (Stage::Ships, Command::Done) => self.enter_ground_step(ctx.state),
            (Stage::Ground, Command::Done) => self.stage = Stage::Resolve,
            (stage, command) => unreachable!("advance at {stage:?} got {command:?}"),
        }
    }
}
