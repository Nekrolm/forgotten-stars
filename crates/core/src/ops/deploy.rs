//! Приказ развёртывания: покупка отрядов, затем не больше одной постройки.

use serde::{Deserialize, Serialize};

use crate::abilities::{UpgradePlace, upgrades};
use crate::board::{AreaId, SystemId};
use crate::content::{Content, UnitDef};
use crate::decision::{
    Command, DecisionKind, DecisionRequest, StructureOffer, Unavailable, UnitOffer,
};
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
    /// Начало приказа: улучшения, которые меняют предел развёртывания.
    Start,
    Limit,
    Units {
        remaining: u8,
    },
    Structure,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DeployFrame {
    seat: Seat,
    system: SystemId,
    stage: Stage,
    /// Постройка уже куплена: раньше отрядов, по способности.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    built: bool,
}

impl DeployFrame {
    pub fn new(seat: Seat, system: SystemId) -> Self {
        Self {
            seat,
            system,
            stage: Stage::Start,
            built: false,
        }
    }
}

/// Сколько отрядов игрок может купить этим приказом: предел развёртывания, если есть
/// своя фабрика в системе или способность разрешает обойтись без неё.
pub(crate) fn unit_limit(state: &GameState, seat: Seat, system: SystemId) -> u8 {
    let bastions = modifiers::bastions_as_factories(state, seat);
    let has_factory = state.board().areas_of(system).any(|area| {
        state.pieces().structures_in(area.id).any(|s| {
            s.owner == seat
                && (s.kind == StructureKind::Factory
                    || (bastions && s.kind == StructureKind::Bastion))
        })
    });
    if !has_factory && modifiers::factory_required(state, seat) {
        return 0;
    }
    modifiers::deploy_limit(state, seat, system)
}

/// Витрина отрядов: каждый отряд фракции с ценой и все допустимые покупки его вида
/// (область и способ оплаты). Если покупок нет, в предложении указано почему.
pub(crate) fn unit_offers(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<(UnitOffer, Vec<Command>)> {
    let faction = faction_of(content, state, seat);
    faction
        .units
        .iter()
        .map(|unit| {
            let cost = modifiers::unit_cost(state, seat, unit);
            let scheme_cost =
                scheme_discount(content, state, seat).map(|discount| cost.saturating_sub(discount));
            let mut offer = UnitOffer {
                unit: unit.id.clone(),
                cost,
                cache_cost: cache_price(state, seat, cost),
                scheme_cost,
                scheme_cache_cost: scheme_cost.and_then(|cost| cache_price(state, seat, cost)),
                command: modifiers::command_requirement(state, seat, unit),
                forge: unit.forge,
                unavailable: None,
            };
            let options = match unit_purchases(content, state, seat, system, unit) {
                Ok(options) => options,
                Err(reason) => {
                    offer.unavailable = Some(reason);
                    Vec::new()
                }
            };
            (offer, options)
        })
        .collect()
}

/// Допустимые покупки одного отряда или причина, по которой их нет.
fn unit_purchases(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
    unit: &UnitDef,
) -> Result<Vec<Command>, Unavailable> {
    if state.pieces().figures_on_board(seat, &unit.id) >= usize::from(unit.figures) {
        return Err(Unavailable::NoFigures);
    }
    let payments = payments(content, state, seat, unit)?;
    let areas = placement_areas(state, seat, system, unit.class);
    if areas.is_empty() {
        return Err(Unavailable::NoArea);
    }
    let mut options = Vec::new();
    for UnitPayment {
        forge_for_level,
        cache,
        scheme,
    } in payments
    {
        for &area in &areas {
            options.push(Command::BuyUnit {
                unit: unit.id.clone(),
                area,
                cache,
                forge_for_level,
                scheme,
            });
        }
    }
    Ok(options)
}

/// Все допустимые покупки отрядов: вид, область и способ оплаты.
pub(crate) fn unit_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<Command> {
    unit_offers(content, state, seat, system)
        .into_iter()
        .flat_map(|(_, options)| options)
        .collect()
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

/// Способ оплаты отряда.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnitPayment {
    /// Кузня восполняет недостающий уровень командования.
    pub forge_for_level: bool,
    /// Тайник снижает цену.
    pub cache: bool,
    /// Замысел покупки снижает цену.
    pub scheme: bool,
}

/// Скидка замысла покупки, если он в игре у игрока: по числу его жетонов подкрепления.
pub(crate) fn scheme_discount(content: &Content, state: &GameState, seat: Seat) -> Option<u8> {
    let card = state.player(seat).scheme.as_ref()?;
    matches!(
        content.event(card).effect,
        Some(crate::content::EventEffect::CheapUnit)
    )
    .then(|| state.player(seat).assets.count(AssetKind::Reinforcement))
    .filter(|&discount| discount > 0)
}

/// Допустимые способы оплаты отряда. Если способа нет — почему.
pub(crate) fn payments(
    content: &Content,
    state: &GameState,
    seat: Seat,
    unit: &UnitDef,
) -> Result<Vec<UnitPayment>, Unavailable> {
    let player = state.player(seat);
    let level = state.pieces().command_level(seat);
    let requirement = modifiers::command_requirement(state, seat, unit);
    let cost = modifiers::unit_cost(state, seat, unit);
    let mut result = Vec::new();
    // Кузню ради уровня предлагаем только тогда, когда без неё не хватает уровня.
    let forge_for_level = match requirement {
        r if r <= level => false,
        r if r - 1 <= level => true,
        _ => return Err(Unavailable::CommandLevel),
    };
    let forges = u8::from(unit.forge) + u8::from(forge_for_level);
    if forges > player.assets.count(AssetKind::Forge) {
        return Err(Unavailable::Forge);
    }
    let discount = scheme_discount(content, state, seat);
    for scheme in [false, true] {
        if scheme && discount.is_none() {
            continue;
        }
        let cost = cost.saturating_sub(if scheme { discount.unwrap_or(0) } else { 0 });
        for cache in [false, true] {
            if cache && (cost == 0 || player.assets.count(AssetKind::Cache) == 0) {
                continue;
            }
            if price(cost, cache) <= player.materiel.amount() {
                result.push(UnitPayment {
                    forge_for_level,
                    cache,
                    scheme,
                });
            }
        }
    }
    if result.is_empty() {
        return Err(Unavailable::Materiel);
    }
    Ok(result)
}

/// Цена с тайником, если у игрока есть тайник и покупка чего-то стоит.
fn cache_price(state: &GameState, seat: Seat, cost: u8) -> Option<u8> {
    (cost > 0 && state.player(seat).assets.count(AssetKind::Cache) > 0).then(|| price(cost, true))
}

fn price(cost: u8, cache: bool) -> u8 {
    if cache {
        cost.saturating_sub(CACHE_DISCOUNT)
    } else {
        cost
    }
}

/// Витрина построек: каждый вид с ценой и все допустимые покупки (свой мир системы,
/// тайник). Если покупок нет, в предложении указано почему.
pub(crate) fn structure_offers(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<(StructureOffer, Vec<Command>)> {
    let faction = faction_of(content, state, seat);
    let player = state.player(seat);
    let pieces = state.pieces();
    // Маркеры контроля конечны: без свободного маркера построить нельзя.
    let markers_left = pieces.structures_of(seat).count() < usize::from(faction.control_markers);
    let per_world = usize::from(modifiers::structures_per_world(state, seat));
    StructureKind::ALL
        .into_iter()
        .map(|kind| {
            let cost = modifiers::structure_cost(state, seat, faction, kind);
            let mut offer = StructureOffer {
                structure: kind,
                cost,
                cache_cost: cache_price(state, seat, cost),
                unavailable: None,
            };
            let mut options = Vec::new();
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
            let mut affordable = false;
            for cache in [false, true] {
                if cache && (cost == 0 || player.assets.count(AssetKind::Cache) == 0) {
                    continue;
                }
                if price(cost, cache) > player.materiel.amount() {
                    continue;
                }
                affordable = true;
                for &area in &worlds {
                    options.push(Command::BuyStructure {
                        structure: kind,
                        area,
                        cache,
                    });
                }
            }
            offer.unavailable = if !markers_left {
                Some(Unavailable::NoMarkers)
            } else if pieces.structures_on_board(kind) >= usize::from(kind.supply()) {
                Some(Unavailable::NoFigures)
            } else if !affordable {
                Some(Unavailable::Materiel)
            } else if worlds.is_empty() {
                Some(Unavailable::NoArea)
            } else {
                None
            };
            if offer.unavailable.is_some() {
                options.clear();
            }
            (offer, options)
        })
        .collect()
}

/// Все допустимые покупки постройки: вид, свой мир системы, тайник.
pub(crate) fn structure_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<Command> {
    structure_offers(content, state, seat, system)
        .into_iter()
        .flat_map(|(_, options)| options)
        .collect()
}

impl DeployFrame {
    /// Постройки, которые способность разрешает купить раньше отрядов.
    fn early_structures(&self, content: &Content, state: &GameState) -> Vec<Command> {
        if self.built || !modifiers::allows(state, self.seat, modifiers::Rule::StructureBeforeUnits)
        {
            return Vec::new();
        }
        structure_options(content, state, self.seat, self.system)
    }
}

impl Step for DeployFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        let (seat, system) = (self.seat, self.system);
        loop {
            match self.stage {
                Stage::Start => {
                    self.stage = Stage::Limit;
                    if let Some(frame) = upgrades::offer(ctx, seat, system, UpgradePlace::Deploy) {
                        return Flow::Push(frame);
                    }
                }
                Stage::Limit => {
                    self.stage = Stage::Units {
                        remaining: unit_limit(ctx.state, seat, system),
                    };
                }
                Stage::Units { remaining } => {
                    let units = remaining > 0
                        && !unit_options(ctx.content, ctx.state, seat, system).is_empty();
                    if units || !self.early_structures(ctx.content, ctx.state).is_empty() {
                        return Flow::Await;
                    }
                    self.stage = Stage::Structure;
                }
                Stage::Structure => {
                    if !self.built
                        && !structure_options(ctx.content, ctx.state, seat, system).is_empty()
                    {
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
            Stage::Units { remaining } => {
                let (offers, options): (Vec<_>, Vec<_>) = unit_offers(content, state, seat, system)
                    .into_iter()
                    .unzip();
                let mut options: Vec<Command> = if remaining > 0 {
                    options.into_iter().flatten().collect()
                } else {
                    Vec::new()
                };
                options.extend(self.early_structures(content, state));
                (
                    DecisionKind::DeployUnits {
                        system,
                        remaining,
                        offers,
                    },
                    options,
                )
            }
            Stage::Structure => {
                let (offers, options): (Vec<_>, Vec<_>) =
                    structure_offers(content, state, seat, system)
                        .into_iter()
                        .unzip();
                (
                    DecisionKind::DeployStructure { system, offers },
                    options.into_iter().flatten().collect::<Vec<_>>(),
                )
            }
            Stage::Start | Stage::Limit | Stage::Finished => return Vec::new(),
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
                    scheme,
                },
            ) => {
                let payment = UnitPayment {
                    forge_for_level,
                    cache,
                    scheme,
                };
                buy_unit(ctx, seat, &unit, area, payment);
                self.stage = Stage::Units {
                    remaining: remaining - 1,
                };
            }
            (
                Stage::Units { .. },
                Command::BuyStructure {
                    structure,
                    area,
                    cache,
                },
            ) => {
                buy_structure(ctx, seat, structure, area, cache);
                self.built = true;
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

pub(crate) fn buy_unit(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    unit: &str,
    area: AreaId,
    payment: UnitPayment,
) {
    let UnitPayment {
        forge_for_level,
        cache,
        scheme,
    } = payment;
    let def = ctx
        .faction(seat)
        .unit(unit)
        .expect("option names an own unit");
    let discount = if scheme {
        scheme_discount(ctx.content, ctx.state, seat).unwrap_or(0)
    } else {
        0
    };
    let cost = modifiers::unit_cost(ctx.state, seat, def).saturating_sub(discount);
    let materiel = price(cost, cache);
    if scheme {
        crate::abilities::discard_scheme(ctx, seat);
    }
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
