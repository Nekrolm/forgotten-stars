//! Приказ господства: ресурсы со своих миров активной системы, затем способность фракции.

use serde::{Deserialize, Serialize};

use crate::abilities;
use crate::board::{AreaId, SystemId};
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::economy::{AssetKind, MAX_ASSETS_PER_KIND};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step};
use crate::pieces::AreaStatus;
use crate::player::Seat;
use crate::state::GameState;
use crate::system::AssetIcon;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    Collect,
    /// Миры со значком «на выбор», за которые игрок ещё не выбрал жетон.
    Choose {
        worlds: Vec<AreaId>,
    },
    Ability,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DominateFrame {
    seat: Seat,
    system: SystemId,
    stage: Stage,
}

impl DominateFrame {
    pub fn new(seat: Seat, system: SystemId) -> Self {
        Self {
            seat,
            system,
            stage: Stage::Collect,
        }
    }
}

/// Какие жетоны игрок ещё может получить: четвёртый жетон вида не выдаётся.
fn open_kinds(state: &GameState, seat: Seat) -> Vec<AssetKind> {
    let assets = state.player(seat).assets;
    AssetKind::ALL
        .into_iter()
        .filter(|&kind| assets.count(kind) < MAX_ASSETS_PER_KIND)
        .collect()
}

impl Step for DominateFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        let (seat, system) = (self.seat, self.system);
        loop {
            match &mut self.stage {
                Stage::Collect => {
                    let mut choices = Vec::new();
                    let worlds: Vec<(AreaId, Option<AssetIcon>)> = ctx
                        .state
                        .board
                        .areas_of(system)
                        .filter_map(|area| area.world().map(|world| (area.id, world.asset)))
                        .collect();
                    for (area, icon) in worlds {
                        if ctx.state.pieces.status(area, seat) != AreaStatus::Friendly {
                            continue;
                        }
                        match icon.map(AssetIcon::fixed) {
                            Some(Some(kind)) => effects::gain_asset(ctx, seat, kind),
                            Some(None) => choices.push(area),
                            None => {}
                        }
                    }
                    self.stage = Stage::Choose { worlds: choices };
                }
                Stage::Choose { worlds } => {
                    if worlds.is_empty() || open_kinds(ctx.state, seat).is_empty() {
                        // Выбирать не из чего: все виды жетонов уже на пределе.
                        self.stage = Stage::Ability;
                    } else {
                        return Flow::Await;
                    }
                }
                Stage::Ability => {
                    self.stage = Stage::Finished;
                    if let Some(frame) = abilities::dominate_ability(ctx, seat, system) {
                        return Flow::Push(frame);
                    }
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            }
        }
    }

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let Stage::Choose { worlds } = &self.stage else {
            return Vec::new();
        };
        let Some(&world) = worlds.first() else {
            return Vec::new();
        };
        vec![DecisionRequest {
            seat: self.seat,
            kind: DecisionKind::ChooseAsset { world },
            options: open_kinds(state, self.seat)
                .into_iter()
                .map(|kind| Command::ChooseAsset { kind })
                .collect(),
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        let (Stage::Choose { worlds }, Command::ChooseAsset { kind }) = (&mut self.stage, &command)
        else {
            unreachable!("dominate got {command:?}");
        };
        worlds.remove(0);
        effects::gain_asset(ctx, seat, *kind);
    }
}
