//! Приказ развёртывания: покупка отрядов, затем не больше одной постройки.

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, SystemId};
use crate::content::{Content, UnitDef};
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::economy::AssetKind;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step, faction_of};
use crate::event::EventKind;
use crate::modifiers;
use crate::pieces::{AreaStatus, StructureKind, UnitClass};
use crate::player::Seat;
use crate::state::GameState;

/// Тайник снижает цену одной покупки на столько.
pub const CACHE_DISCOUNT: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    Start,
    Units { remaining: u8 },
    Structure,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DeployFrame {
    seat: Seat,
    system: SystemId,
    stage: Stage,
}

impl DeployFrame {
    pub fn new(seat: Seat, system: SystemId) -> Self {
        Self {
            seat,
            system,
            stage: Stage::Start,
        }
    }
}

/// Сколько отрядов игрок может купить этим приказом: предел развёртывания, если есть
/// своя фабрика в системе или способность разрешает обойтись без неё.
pub(crate) fn unit_limit(state: &GameState, seat: Seat, system: SystemId) -> u8 {
    let has_factory = state.board().areas_of(system).any(|area| {
        state
            .pieces()
            .structures_in(area.id)
            .any(|s| s.owner == seat && s.kind == StructureKind::Factory)
    });
    if !has_factory && modifiers::factory_required(state, seat) {
        return 0;
    }
    modifiers::deploy_limit(state, seat, system)
}

/// Все допустимые покупки отрядов: вид, область и способ оплаты.
pub(crate) fn unit_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<Command> {
    let faction = faction_of(content, state, seat);
    let mut options = Vec::new();
    for unit in &faction.units {
        if state.pieces().figures_on_board(seat, &unit.id) >= usize::from(unit.figures) {
            continue;
        }
        let areas = placement_areas(state, seat, system, unit.class);
        for (forge_for_level, cache) in payments(state, seat, unit) {
            for &area in &areas {
                options.push(Command::BuyUnit {
                    unit: unit.id.clone(),
                    area,
                    cache,
                    forge_for_level,
                });
            }
        }
    }
    options
}

/// Свои и ничьи области системы подходящего вида: корабли в пустоты, наземные на миры.
fn placement_areas(
    state: &GameState,
    seat: Seat,
    system: SystemId,
    class: UnitClass,
) -> Vec<AreaId> {
    state
        .board()
        .areas_of(system)
        .filter(|area| area.is_void() == (class == UnitClass::Ship))
        .filter(|area| {
            matches!(
                state.pieces().status(area.id, seat),
                AreaStatus::Friendly | AreaStatus::Uncontrolled
            )
        })
        .map(|area| area.id)
        .collect()
}

/// Допустимые способы оплаты отряда: (кузня ради уровня, тайник).
fn payments(state: &GameState, seat: Seat, unit: &UnitDef) -> Vec<(bool, bool)> {
    let player = state.player(seat);
    let level = state.pieces().command_level(seat);
    let requirement = modifiers::command_requirement(state, seat, unit);
    let cost = modifiers::unit_cost(state, seat, unit);
    let mut result = Vec::new();
    // Кузню ради уровня предлагаем только тогда, когда без неё не хватает уровня.
    let forge_for_level = match requirement {
        r if r <= level => false,
        r if r - 1 <= level => true,
        _ => return result,
    };
    let forges = u8::from(unit.forge) + u8::from(forge_for_level);
    if forges > player.assets.count(AssetKind::Forge) {
        return result;
    }
    for cache in [false, true] {
        if cache && (cost == 0 || player.assets.count(AssetKind::Cache) == 0) {
            continue;
        }
        if price(cost, cache) <= player.materiel.amount() {
            result.push((forge_for_level, cache));
        }
    }
    result
}

fn price(cost: u8, cache: bool) -> u8 {
    if cache {
        cost.saturating_sub(CACHE_DISCOUNT)
    } else {
        cost
    }
}

/// Все допустимые покупки постройки: вид, свой мир системы, тайник.
pub(crate) fn structure_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<Command> {
    let faction = faction_of(content, state, seat);
    let player = state.player(seat);
    let pieces = state.pieces();
    // Маркеры контроля конечны: без свободного маркера построить нельзя.
    if pieces.structures_of(seat).count() >= usize::from(faction.control_markers) {
        return Vec::new();
    }
    let per_world = usize::from(modifiers::structures_per_world(state, seat));
    let mut options = Vec::new();
    for kind in StructureKind::ALL {
        if pieces.structures_on_board(kind) >= usize::from(kind.supply()) {
            continue;
        }
        let cost = modifiers::structure_cost(state, seat, faction, kind);
        let worlds: Vec<AreaId> = state
            .board()
            .areas_of(system)
            .filter(|area| area.is_world())
            .filter(|area| pieces.status(area.id, seat) == AreaStatus::Friendly)
            .filter(|area| {
                let here: Vec<_> = pieces.structures_in(area.id).collect();
                here.len() < per_world && here.iter().all(|s| s.kind != kind)
            })
            .map(|area| area.id)
            .collect();
        for cache in [false, true] {
            if cache && (cost == 0 || player.assets.count(AssetKind::Cache) == 0) {
                continue;
            }
            if price(cost, cache) > player.materiel.amount() {
                continue;
            }
            for &area in &worlds {
                options.push(Command::BuyStructure {
                    structure: kind,
                    area,
                    cache,
                });
            }
        }
    }
    options
}

impl Step for DeployFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        let (seat, system) = (self.seat, self.system);
        loop {
            match self.stage {
                Stage::Start => {
                    self.stage = Stage::Units {
                        remaining: unit_limit(ctx.state, seat, system),
                    };
                }
                Stage::Units { remaining } => {
                    if remaining > 0
                        && !unit_options(ctx.content, ctx.state, seat, system).is_empty()
                    {
                        return Flow::Await;
                    }
                    self.stage = Stage::Structure;
                }
                Stage::Structure => {
                    if !structure_options(ctx.content, ctx.state, seat, system).is_empty() {
                        return Flow::Await;
                    }
                    self.stage = Stage::Finished;
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let (seat, system) = (self.seat, self.system);
        let (kind, mut options) = match self.stage {
            Stage::Units { remaining } => (
                DecisionKind::DeployUnits { system, remaining },
                unit_options(content, state, seat, system),
            ),
            Stage::Structure => (
                DecisionKind::DeployStructure { system },
                structure_options(content, state, seat, system),
            ),
            Stage::Start | Stage::Finished => return Vec::new(),
        };
        options.push(Command::Done);
        vec![DecisionRequest {
            seat,
            kind,
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match (self.stage, command) {
            (
                Stage::Units { remaining },
                Command::BuyUnit {
                    unit,
                    area,
                    cache,
                    forge_for_level,
                },
            ) => {
                buy_unit(ctx, seat, &unit, area, cache, forge_for_level);
                self.stage = Stage::Units {
                    remaining: remaining - 1,
                };
            }
            (Stage::Units { .. }, Command::Done) => self.stage = Stage::Structure,
            (
                Stage::Structure,
                Command::BuyStructure {
                    structure,
                    area,
                    cache,
                },
            ) => {
                buy_structure(ctx, seat, structure, area, cache);
                self.stage = Stage::Finished;
            }
            (Stage::Structure, Command::Done) => self.stage = Stage::Finished,
            (stage, command) => unreachable!("deploy at {stage:?} got {command:?}"),
        }
    }
}

fn buy_unit(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    unit: &str,
    area: AreaId,
    cache: bool,
    forge_for_level: bool,
) {
    let def = ctx
        .faction(seat)
        .unit(unit)
        .expect("option names an own unit");
    let materiel = price(modifiers::unit_cost(ctx.state, seat, def), cache);
    let forge = u8::from(def.forge) + u8::from(forge_for_level);
    let class = def.class;
    let player = ctx.state.player_mut(seat);
    player
        .materiel
        .spend(materiel)
        .expect("option is affordable");
    if cache {
        player
            .assets
            .spend(AssetKind::Cache)
            .expect("option is affordable");
    }
    for _ in 0..forge {
        player
            .assets
            .spend(AssetKind::Forge)
            .expect("option is affordable");
    }
    let id = ctx.state.pieces.add_unit(seat, unit, class, area);
    ctx.emit(EventKind::UnitPurchased {
        seat,
        unit: id,
        kind: unit.to_owned(),
        area,
        materiel,
        cache,
        forge,
    });
}

fn buy_structure(ctx: &mut Ctx<'_>, seat: Seat, kind: StructureKind, area: AreaId, cache: bool) {
    let faction = ctx.faction(seat);
    let materiel = price(
        modifiers::structure_cost(ctx.state, seat, faction, kind),
        cache,
    );
    let player = ctx.state.player_mut(seat);
    player
        .materiel
        .spend(materiel)
        .expect("option is affordable");
    if cache {
        player
            .assets
            .spend(AssetKind::Cache)
            .expect("option is affordable");
    }
    let id = ctx.state.pieces.add_structure(seat, kind, area);
    ctx.emit(EventKind::StructurePurchased {
        seat,
        structure: id,
        kind,
        area,
        materiel,
        cache,
    });
}
