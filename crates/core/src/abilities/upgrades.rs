//! Улучшения приказов: где правила спрашивают о них и что они делают.
//!
//! Купленное улучшение применяется не чаще раза за раунд (`PlayerState::used_upgrades`,
//! сбрасывается в конце раунда) и только при исполнении приказа: отложенный приказ их
//! не открывает. Применение необязательно, кроме жетона подкрепления за бой вдали от своих
//! миров: его улучшение срабатывает само.
//!
//! Шаг [`UpgradeFrame`] держит очередь улучшений, о которых нужно спросить игрока в этом
//! месте приказа (`UpgradePlace`), и задаёт вопрос `DecisionKind::UseOrderUpgrade`.
//! Варианты зависят от улучшения: `Execute`, постройка для замены, отряд для покупки,
//! жетон приказа, кубик; `Done` отказывается. Улучшение без допустимых вариантов не
//! спрашивается.
//!
//! Места: начало исполнения приказа (`Execute`, замена постройки при стратегии), начало
//! развёртывания (`Deploy`, бастионы как фабрики), после приказа (`AfterOrder`, покупка
//! отряда и лишние жетоны на колоду событий), начало наступления (`Advance`, пересечение
//! штормов), орбитальный удар: объявление до броска (`StrikeBeforeRoll`), переворот
//! кубика после броска (`StrikeAfterRoll`), трата кубиков до урона (`StrikeSpend`).

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, SystemId};
use crate::combat::{self, CombatSetup};
use crate::content::{Content, OrderUpgradeEffect, OrderUpgradeId};
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step, faction_of};
use crate::event::{DestroyCause, EventKind, PlacementSource};
use crate::modifiers::{self, Duration, Effect, Modifier, Rule, Source};
use crate::orders::OrderKind;
use crate::pieces::{AreaStatus, StructureKind, UnitClass};
use crate::player::Seat;
use crate::state::GameState;

/// Где спрашивают об улучшениях.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum UpgradePlace {
    Execute,
    Deploy,
    AfterOrder,
    Advance,
    /// Бой, начатый наступлением, закончился.
    AfterCombat,
    StrikeAfterRoll,
    StrikeSpend,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    Ask,
    /// Лишние жетоны на колоду событий: осталось положить не больше `left`.
    Tokens {
        left: u8,
    },
    /// Противник выбирает, что уничтожить на мире `area`.
    Demolish {
        owner: Seat,
        area: AreaId,
    },
    /// Корабли уходят из системы удара: область назначения выбрана первым кораблём.
    Withdraw {
        to: Option<AreaId>,
    },
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UpgradeFrame {
    seat: Seat,
    system: SystemId,
    place: UpgradePlace,
    queue: VecDeque<OrderUpgradeId>,
    stage: Stage,
}

/// Шаг улучшений в этом месте приказа, если есть о чём спросить.
pub(crate) fn offer(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    system: SystemId,
    place: UpgradePlace,
) -> Option<Frame> {
    let (content, state) = (ctx.content, &*ctx.state);
    // Улучшение относится к одному виду приказа: к тому, каким исполняется текущий.
    let order = state
        .active_order
        .map(|(owner, _, printed)| modifiers::resolved_order_kind(state, owner, printed));
    let queue: VecDeque<OrderUpgradeId> = candidates(content, state, seat, place)
        .into_iter()
        .filter(|id| order == Some(content.order_upgrade(id).order))
        .filter(|id| !options(content, state, seat, system, place, id).is_empty())
        .collect();
    if queue.is_empty() {
        return None;
    }
    Some(Frame::Upgrade(UpgradeFrame {
        seat,
        system,
        place,
        queue,
        stage: Stage::Ask,
    }))
}

/// Улучшения игрока, которые относятся к этому месту: готовые к применению или уже
/// объявленные для идущего удара.
fn candidates(
    content: &Content,
    state: &GameState,
    seat: Seat,
    place: UpgradePlace,
) -> Vec<OrderUpgradeId> {
    let player = state.player(seat);
    let declared = state
        .orbital
        .as_ref()
        .map(|strike| strike.upgrades.clone())
        .unwrap_or_default();
    player
        .order_upgrades
        .iter()
        .filter(|id| match place {
            UpgradePlace::StrikeAfterRoll => declared.contains(id),
            UpgradePlace::StrikeSpend => declared.contains(id) || player.upgrade_ready(id),
            _ => player.upgrade_ready(id),
        })
        .filter(|id| fits(&content.order_upgrade(id).effect, place))
        .cloned()
        .collect()
}

fn fits(effect: &OrderUpgradeEffect, place: UpgradePlace) -> bool {
    use OrderUpgradeEffect as E;
    match place {
        UpgradePlace::Execute => matches!(
            effect,
            E::SwapStructure | E::StrategizeAbsent | E::OrderAsAny
        ),
        UpgradePlace::Deploy => matches!(
            effect,
            E::BastionFactories | E::ShareWorld | E::StructureFirst
        ),
        UpgradePlace::AfterOrder => {
            matches!(
                effect,
                E::SummonAfterOrder { .. } | E::ExtraEventTokens { .. }
            )
        }
        UpgradePlace::Advance => matches!(effect, E::CrossStorms { .. } | E::VoidBridge { .. }),
        UpgradePlace::AfterCombat => matches!(effect, E::StrikeAfterCombat),
        UpgradePlace::StrikeAfterRoll => matches!(effect, E::StrikeVolley { .. }),
        UpgradePlace::StrikeSpend => matches!(
            effect,
            E::StrikeLanding { .. }
                | E::StrikeDemolition { .. }
                | E::StrikeTerror { .. }
                | E::StrikeWithdraw { .. }
                | E::StrikeAim { .. }
                | E::StrikePlunder { .. }
                | E::StrikeSkim
        ),
    }
}

/// Варианты применения улучшения, без отказа.
fn options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
    place: UpgradePlace,
    id: &OrderUpgradeId,
) -> Vec<Command> {
    use OrderUpgradeEffect as E;
    let effect = &content.order_upgrade(id).effect;
    let pieces = state.pieces();
    match (place, effect) {
        (UpgradePlace::Execute, E::SwapStructure) => {
            let per_world = usize::from(modifiers::structures_per_world(state, seat));
            let mut result = Vec::new();
            for area in state.board().areas_of(system) {
                let here: Vec<_> = pieces.structures_in(area.id).collect();
                // Лишний бастион рядом с другой постройкой заменить нельзя: на мире
                // оказалось бы больше построек, чем разрешено.
                let extra_bastion = here.len() > per_world;
                let own = here
                    .iter()
                    .filter(|s| s.owner == seat)
                    .filter(|s| !(extra_bastion && s.kind == StructureKind::Bastion));
                for structure in own {
                    for to in StructureKind::ALL {
                        let taken = here.iter().any(|s| s.kind == to);
                        let supply = pieces.structures_on_board(to) < usize::from(to.supply());
                        if !taken && supply {
                            result.push(Command::SwapStructure {
                                area: area.id,
                                from: structure.kind,
                                to,
                            });
                        }
                    }
                }
            }
            result
        }
        (UpgradePlace::Deploy, E::BastionFactories) => {
            let bastion = state.board().areas_of(system).any(|area| {
                pieces.status(area.id, seat) == AreaStatus::Friendly
                    && pieces
                        .structures_in(area.id)
                        .any(|s| s.owner == seat && s.kind == StructureKind::Bastion)
            });
            if bastion && !modifiers::bastions_as_factories(state, seat) {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (
            UpgradePlace::AfterOrder,
            E::SummonAfterOrder {
                max_level,
                discount_per,
            },
        ) => summon_options(content, state, seat, system, *max_level, discount_per),
        (UpgradePlace::AfterOrder, E::ExtraEventTokens { .. }) => token_options(state, seat),
        (UpgradePlace::Advance, E::CrossStorms { class }) => {
            if storm_blocks(state, seat, system, *class) {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (UpgradePlace::Execute, E::StrategizeAbsent) => {
            if crate::ops::strategize::may_purchase_upgrades(state, seat, system) {
                Vec::new()
            } else {
                vec![Command::Execute]
            }
        }
        (UpgradePlace::Execute, E::OrderAsAny) => {
            [OrderKind::Deploy, OrderKind::Dominate, OrderKind::Advance]
                .into_iter()
                .map(|kind| Command::ExecuteAs { kind })
                .collect()
        }
        (UpgradePlace::Deploy, E::ShareWorld) => {
            let shared = modifiers::structures_per_world(state, seat) > 1;
            let world = state.board().areas_of(system).any(|area| {
                pieces.status(area.id, seat) == AreaStatus::Friendly
                    && pieces.structures_in(area.id).count() == 1
                    && pieces.structures_in(area.id).all(|s| s.owner == seat)
            });
            if world && !shared {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (UpgradePlace::Deploy, E::StructureFirst) => {
            let early = modifiers::allows(state, seat, Rule::StructureBeforeUnits);
            if !early
                && !crate::ops::deploy::structure_options(content, state, seat, system).is_empty()
            {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (UpgradePlace::Advance, E::VoidBridge { .. }) => {
            if modifiers::void_bridge(state, seat).is_some() {
                return Vec::new();
            }
            let board = state.board();
            let mut systems = board.adjacent_systems(system);
            systems.push(system);
            systems.sort();
            systems
                .into_iter()
                .flat_map(|other| board.areas_of(other))
                .filter(|area| area.is_void())
                .filter(|area| pieces.status(area.id, seat) == AreaStatus::Uncontrolled)
                .map(|area| Command::ChooseArea { area: area.id })
                .collect()
        }
        (UpgradePlace::AfterCombat, E::StrikeAfterCombat) => {
            if crate::orbital::targets(content, state, seat, system).is_empty() {
                Vec::new()
            } else {
                vec![Command::Execute]
            }
        }
        (UpgradePlace::StrikeSpend, E::StrikeWithdraw { spend, count }) => {
            let enough = strike_dice(state, *spend) >= usize::from(*count);
            if enough && !withdraw_options(state, seat, system, None).is_empty() {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (UpgradePlace::StrikeSpend, E::StrikeAim { spend }) => {
            let Some(strike) = state.orbital.as_ref() else {
                return Vec::new();
            };
            if strike.aimed.is_some() || strike.dice.count(*spend) == 0 {
                return Vec::new();
            }
            let mut seen = std::collections::BTreeSet::new();
            pieces
                .units_in(strike.target)
                .filter(|u| u.owner != seat)
                .filter(|u| seen.insert((u.kind.clone(), u.routed)))
                .map(|u| Command::TargetEnemy {
                    target: combat::Combatant::Unit { unit: u.id },
                })
                .collect()
        }
        (UpgradePlace::StrikeSpend, E::StrikePlunder { spend }) => {
            let Some(victim) = strike_victim(state, seat) else {
                return Vec::new();
            };
            if strike_dice(state, *spend) == 0 {
                return Vec::new();
            }
            AssetKind::ALL
                .into_iter()
                .filter(|&kind| state.player(victim).assets.count(kind) > 0)
                .map(|kind| Command::ChooseAsset { kind })
                .collect()
        }
        (UpgradePlace::StrikeSpend, E::StrikeSkim) => [Face::Offence, Face::Defence, Face::Morale]
            .into_iter()
            .filter(|&face| strike_dice(state, face) > 0)
            .map(|face| Command::SpendDie { face })
            .collect(),
        (UpgradePlace::StrikeAfterRoll, E::StrikeVolley { from, .. }) => {
            if strike_dice(state, *from) > 0 {
                vec![Command::ConvertDie { from: *from }]
            } else {
                Vec::new()
            }
        }
        (UpgradePlace::StrikeSpend, E::StrikeLanding { spend, count, unit }) => {
            let faction = faction_of(content, state, seat);
            let enough = strike_dice(state, *spend) >= usize::from(*count);
            if enough && effects::figure_available(state, faction, seat, unit) {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (UpgradePlace::StrikeSpend, E::StrikeDemolition { spend, count }) => {
            let enough = strike_dice(state, *spend) >= usize::from(*count);
            if enough && !demolition_options(state, seat).is_empty() {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (UpgradePlace::StrikeSpend, E::StrikeTerror { spend }) => {
            let terror = state.orbital.as_ref().is_some_and(|s| s.terror);
            if !terror && strike_dice(state, *spend) > 0 {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

/// Противник на мире-цели удара.
fn strike_victim(state: &GameState, seat: Seat) -> Option<Seat> {
    let strike = state.orbital.as_ref()?;
    state
        .pieces()
        .owners(strike.target)
        .into_iter()
        .find(|&owner| owner != seat)
}

/// Свои корабли активной системы и пустоты соседних систем, куда они могут уйти.
fn withdraw_options(
    state: &GameState,
    seat: Seat,
    system: SystemId,
    fixed: Option<AreaId>,
) -> Vec<Command> {
    let board = state.board();
    let can_cross = modifiers::can_cross_storm(state, seat, UnitClass::Ship);
    let mut targets = Vec::new();
    for other in board.adjacent_systems(system) {
        let border = board.border_between(system, other).expect("adjacent");
        if board.has_storm(border) && !can_cross {
            continue;
        }
        for area in board.areas_of(other).filter(|area| area.is_void()) {
            let status = state.pieces().status(area.id, seat);
            let open = matches!(status, AreaStatus::Friendly | AreaStatus::Uncontrolled);
            if open && fixed.is_none_or(|fixed| fixed == area.id) {
                targets.push(area.id);
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut result = Vec::new();
    for unit in state.pieces().units() {
        let here = board.area(unit.area).system == system;
        if unit.owner != seat || unit.class != UnitClass::Ship || !here {
            continue;
        }
        if !seen.insert((unit.area, unit.kind.clone(), unit.routed)) {
            continue;
        }
        for &to in &targets {
            result.push(Command::MoveUnit { unit: unit.id, to });
        }
    }
    result
}

fn strike_dice(state: &GameState, face: Face) -> usize {
    state
        .orbital
        .as_ref()
        .map_or(0, |strike| strike.dice.count(face))
}

/// Покупка отряда после приказа: вид не выше `max_level` и уровня командования, своя
/// область активной системы подходящего вида, цена ниже на 1 за каждый свой отряд вида
/// `discount_per` в системе. Кузня, если отряд её требует, тратится как обычно.
fn summon_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
    max_level: u8,
    discount_per: &str,
) -> Vec<Command> {
    let faction = faction_of(content, state, seat);
    let player = state.player(seat);
    let level = state.pieces().command_level(seat);
    let mut result = Vec::new();
    for unit in &faction.units {
        // Предел улучшения сравнивается с напечатанным уровнем отряда.
        if unit.level > max_level {
            continue;
        }
        let requirement = modifiers::command_requirement(state, seat, unit);
        // Как при обычной покупке, кузня может восполнить один недостающий уровень.
        let forge_for_level = match requirement {
            r if r <= level => false,
            r if r - 1 <= level => true,
            _ => continue,
        };
        if !effects::figure_available(state, faction, seat, &unit.id) {
            continue;
        }
        let forges = u8::from(unit.forge) + u8::from(forge_for_level);
        if forges > player.assets.count(AssetKind::Forge) {
            continue;
        }
        let price = summon_price(state, seat, system, unit, discount_per);
        for cache in [false, true] {
            if cache && (price == 0 || player.assets.count(AssetKind::Cache) == 0) {
                continue;
            }
            let paid = if cache {
                price.saturating_sub(crate::ops::deploy::CACHE_DISCOUNT)
            } else {
                price
            };
            if paid > player.materiel.amount() {
                continue;
            }
            for area in state.board().areas_of(system) {
                let fits = area.is_void() == (unit.class == UnitClass::Ship);
                if fits && state.pieces().status(area.id, seat) == AreaStatus::Friendly {
                    result.push(Command::BuyUnit {
                        unit: unit.id.clone(),
                        area: area.id,
                        cache,
                        forge_for_level,
                        scheme: false,
                    });
                }
            }
        }
    }
    result
}

fn summon_price(
    state: &GameState,
    seat: Seat,
    system: SystemId,
    unit: &crate::content::UnitDef,
    discount_per: &str,
) -> u8 {
    let discount = state
        .pieces()
        .units()
        .filter(|u| u.owner == seat && u.kind == discount_per)
        .filter(|u| state.board().area(u.area).system == system)
        .count();
    modifiers::unit_cost(state, seat, unit)
        .saturating_sub(u8::try_from(discount).unwrap_or(u8::MAX))
}

fn token_options(state: &GameState, seat: Seat) -> Vec<Command> {
    state
        .player(seat)
        .orders_in_hand
        .iter()
        .filter(|&(_, &count)| count > 0)
        .map(|(&kind, _)| Command::AddEventToken { kind })
        .collect()
}

/// Есть ли у игрока отряд класса `class` в соседней системе, которому шторм на границе
/// мешает войти в активную систему.
fn storm_blocks(state: &GameState, seat: Seat, system: SystemId, class: UnitClass) -> bool {
    if modifiers::can_cross_storm(state, seat, class) {
        return false;
    }
    let board = state.board();
    board.adjacent_systems(system).into_iter().any(|other| {
        let stormy = board
            .border_between(system, other)
            .is_some_and(|border| board.has_storm(border));
        stormy
            && state.pieces().units().any(|u| {
                u.owner == seat
                    && u.class == class
                    && !u.routed
                    && board.area(u.area).system == other
            })
    })
}

/// Что противник может уничтожить на мире-цели удара: свои отряды и постройки.
fn demolition_options(state: &GameState, seat: Seat) -> Vec<Command> {
    let Some(strike) = state.orbital.as_ref() else {
        return Vec::new();
    };
    let pieces = state.pieces();
    let units = pieces
        .units_in(strike.target)
        .filter(|u| u.owner != seat)
        .map(|u| Command::DestroyUnit { unit: u.id });
    let structures = pieces
        .structures_in(strike.target)
        .filter(|s| s.owner != seat)
        .map(|s| Command::DestroyStructure { structure: s.id });
    units.chain(structures).collect()
}

/// Отметить улучшение применённым в этом раунде.
pub(crate) fn mark_used(ctx: &mut Ctx<'_>, seat: Seat, upgrade: &OrderUpgradeId) {
    ctx.state
        .player_mut(seat)
        .used_upgrades
        .push(upgrade.clone());
    ctx.emit(EventKind::OrderUpgradeUsed {
        seat,
        upgrade: upgrade.clone(),
    });
}

fn add_modifier(ctx: &mut Ctx<'_>, seat: Seat, upgrade: &OrderUpgradeId, effect: Effect) {
    ctx.state.modifiers.add(Modifier {
        owner: seat,
        source: Source::Upgrade(upgrade.0.clone()),
        duration: Duration::Order,
        effect,
    });
}

/// Готовое улучшение игрока с этим действием.
pub(crate) fn ready(
    content: &Content,
    state: &GameState,
    seat: Seat,
    test: impl Fn(&OrderUpgradeEffect) -> bool,
) -> Option<OrderUpgradeId> {
    let player = state.player(seat);
    player
        .order_upgrades
        .iter()
        .find(|id| player.upgrade_ready(id) && test(&content.order_upgrade(id).effect))
        .cloned()
}

/// Бой, начатый наступлением в системе без своих миров: жетон подкрепления, если у игрока
/// готово такое улучшение. Срабатывает само.
pub(crate) fn reinforce_abroad(ctx: &mut Ctx<'_>, seat: Seat, system: SystemId) {
    let own_world = ctx.state.board().areas_of(system).any(|area| {
        area.is_world() && ctx.state.pieces().status(area.id, seat) == AreaStatus::Friendly
    });
    if own_world {
        return;
    }
    let Some(upgrade) = ready(ctx.content, ctx.state, seat, |effect| {
        matches!(effect, OrderUpgradeEffect::ReinforceAbroad)
    }) else {
        return;
    };
    mark_used(ctx, seat, &upgrade);
    effects::gain_asset(ctx, seat, AssetKind::Reinforcement);
}

/// Удар по миру с бастионом: если обычные правила его не разрешают, объявляется
/// улучшение, которое снимает запрет. Вызывается, когда цель выбрана.
pub(crate) fn declare_for_bastion(ctx: &mut Ctx<'_>, seat: Seat) {
    if modifiers::can_strike_bastion_world(ctx.state, seat) {
        return;
    }
    if let Some(upgrade) = ready(
        ctx.content,
        ctx.state,
        seat,
        OrderUpgradeEffect::ignores_bastions,
    ) {
        declare(ctx, seat, &upgrade);
    }
}

/// Может ли игрок бить по миру с бастионом: правилом или готовым улучшением.
pub(crate) fn may_strike_bastion(content: &Content, state: &GameState, seat: Seat) -> bool {
    modifiers::can_strike_bastion_world(state, seat)
        || ready(content, state, seat, OrderUpgradeEffect::ignores_bastions).is_some()
}

/// Начало удара: улучшения, которые дают удару кубик, обязательны и объявляются сами.
pub(crate) fn declare_strike_dice(ctx: &mut Ctx<'_>, seat: Seat) {
    let order = ctx
        .state
        .active_order
        .map(|(owner, _, printed)| modifiers::resolved_order_kind(ctx.state, owner, printed));
    let player = ctx.state.player(seat);
    let ready: Vec<OrderUpgradeId> = player
        .order_upgrades
        .iter()
        .filter(|id| player.upgrade_ready(id))
        .filter(|id| {
            let def = ctx.content.order_upgrade(id);
            def.effect.adds_strike_die() && order == Some(def.order)
        })
        .cloned()
        .collect();
    for upgrade in ready {
        declare(ctx, seat, &upgrade);
    }
}

/// Объявить улучшение удара: оно применено в этом раунде и действует до конца удара.
fn declare(ctx: &mut Ctx<'_>, seat: Seat, upgrade: &OrderUpgradeId) {
    mark_used(ctx, seat, upgrade);
    ctx.state
        .orbital
        .as_mut()
        .expect("strike is under way")
        .upgrades
        .push(upgrade.clone());
    match ctx.content.order_upgrade(upgrade).effect {
        ref effect if effect.ignores_bastions() => {
            add_modifier(ctx, seat, upgrade, Effect::Allow(Rule::StrikeBastionWorld));
        }
        ref effect if effect.adds_strike_die() => {
            add_modifier(ctx, seat, upgrade, Effect::StrikeDice { delta: 1 });
        }
        _ => {}
    }
}

/// Потратить кубики удара.
fn spend_strike_dice(ctx: &mut Ctx<'_>, seat: Seat, face: Face, count: u8) {
    let strike = ctx.state.orbital.as_mut().expect("strike is under way");
    let removed = strike.dice.remove(face, usize::from(count));
    ctx.emit(EventKind::DiceLost {
        seat,
        face,
        count: u8::try_from(removed).unwrap_or(u8::MAX),
        spent: true,
    });
}

/// Конец удара с объявленным устрашением: уцелевшие отряды, получившие урон, дрожат.
pub(crate) fn after_strike_damage(ctx: &mut Ctx<'_>) {
    let Some(strike) = ctx.state.orbital.as_ref() else {
        return;
    };
    if !strike.terror {
        return;
    }
    let (target, damaged) = (strike.target, strike.damaged.clone());
    for unit in damaged {
        let Some(owner) = ctx.state.pieces().unit(unit).map(|u| u.owner) else {
            continue;
        };
        effects::rout(ctx, owner, target, combat::Combatant::Unit { unit });
    }
}

impl UpgradeFrame {
    fn current(&self) -> Option<&OrderUpgradeId> {
        self.queue.front()
    }

    fn next(&mut self) {
        self.queue.pop_front();
        self.stage = Stage::Ask;
    }

    fn apply(&mut self, ctx: &mut Ctx<'_>, upgrade: &OrderUpgradeId, command: Command) {
        use OrderUpgradeEffect as E;
        let seat = self.seat;
        let effect = ctx.content.order_upgrade(upgrade).effect.clone();
        let declared = ctx
            .state
            .orbital
            .as_ref()
            .is_some_and(|strike| strike.upgrades.contains(upgrade));
        if !declared {
            mark_used(ctx, seat, upgrade);
        }
        self.next();
        match (effect, command) {
            (E::SwapStructure, Command::SwapStructure { area, from, to }) => {
                let id = ctx
                    .state
                    .pieces()
                    .structures_in(area)
                    .find(|s| s.owner == seat && s.kind == from)
                    .map(|s| s.id)
                    .expect("option names an own structure");
                ctx.state
                    .pieces
                    .structure_mut(id)
                    .expect("structure is on the board")
                    .kind = to;
                ctx.emit(EventKind::StructureSwapped {
                    seat,
                    area,
                    from,
                    to,
                });
            }
            (E::BastionFactories, Command::Execute) => {
                add_modifier(ctx, seat, upgrade, Effect::Allow(Rule::BastionsAsFactories));
            }
            (E::CrossStorms { class }, Command::Execute) => {
                add_modifier(
                    ctx,
                    seat,
                    upgrade,
                    Effect::Allow(Rule::CrossStorm { class: Some(class) }),
                );
            }
            (
                E::SummonAfterOrder { discount_per, .. },
                Command::BuyUnit {
                    unit,
                    area,
                    cache,
                    forge_for_level,
                    ..
                },
            ) => {
                let def = ctx.faction(seat).unit(&unit).expect("own unit kind");
                let mut price = summon_price(ctx.state, seat, self.system, def, &discount_per);
                if cache {
                    price = price.saturating_sub(crate::ops::deploy::CACHE_DISCOUNT);
                }
                let (class, forge) = (def.class, u8::from(def.forge) + u8::from(forge_for_level));
                let player = ctx.state.player_mut(seat);
                player.materiel.spend(price).expect("option is affordable");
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
                let id = ctx.state.pieces.add_unit(seat, &unit, class, area);
                ctx.emit(EventKind::UnitPurchased {
                    seat,
                    unit: id,
                    kind: unit,
                    area,
                    materiel: price,
                    cache,
                    forge,
                });
            }
            (E::ExtraEventTokens { count }, Command::AddEventToken { kind }) => {
                // Улучшение продолжает спрашивать, пока не положены все жетоны.
                self.queue.push_front(upgrade.clone());
                add_token(ctx, seat, kind);
                self.stage = Stage::Tokens {
                    left: count.saturating_sub(1),
                };
            }
            (E::StrikeVolley { from, to }, Command::ConvertDie { .. }) => {
                let strike = ctx.state.orbital.as_mut().expect("strike is under way");
                if strike.dice.convert(from, to) {
                    ctx.emit(EventKind::DieConverted { seat, from, to });
                }
            }
            (E::StrikeLanding { spend, count, unit }, Command::Execute) => {
                spend_strike_dice(ctx, seat, spend, count);
                let target = ctx.state.orbital.as_ref().expect("strike").target;
                let source = PlacementSource::OrderUpgrade(upgrade.clone());
                effects::place_free_unit(ctx, seat, &unit, target, source);
                // Бой на мире-цели начнётся после удара, когда приказ разыграет отложенные бои.
                if let Some(setup) = CombatSetup::by_effect(ctx.state, target, seat) {
                    ctx.emit(EventKind::AreaContested {
                        area: target,
                        by_advance: false,
                    });
                    combat::defer(ctx.state, setup);
                }
            }
            (E::StrikeDemolition { spend, count }, Command::Execute) => {
                spend_strike_dice(ctx, seat, spend, count);
                let target = ctx.state.orbital.as_ref().expect("strike").target;
                let owner = ctx
                    .state
                    .pieces()
                    .owners(target)
                    .into_iter()
                    .find(|&owner| owner != seat)
                    .expect("the target is an enemy world");
                self.queue.push_front(upgrade.clone());
                self.stage = Stage::Demolish {
                    owner,
                    area: target,
                };
            }
            (E::StrikeTerror { spend }, Command::Execute) => {
                spend_strike_dice(ctx, seat, spend, 1);
                ctx.state.orbital.as_mut().expect("strike").terror = true;
            }
            (E::StrategizeAbsent, Command::Execute) => {
                add_modifier(ctx, seat, upgrade, Effect::Allow(Rule::StrategizeAbsent));
            }
            (E::OrderAsAny, Command::ExecuteAs { kind }) => {
                add_modifier(
                    ctx,
                    seat,
                    upgrade,
                    Effect::OrderAs {
                        printed: OrderKind::Strategize,
                        resolved: kind,
                    },
                );
            }
            (E::ShareWorld, Command::Execute) => {
                add_modifier(
                    ctx,
                    seat,
                    upgrade,
                    Effect::ExtraStructuresPerWorld { extra: 1 },
                );
            }
            (E::StructureFirst, Command::Execute) => {
                add_modifier(
                    ctx,
                    seat,
                    upgrade,
                    Effect::Allow(Rule::StructureBeforeUnits),
                );
            }
            (E::VoidBridge { units }, Command::ChooseArea { area }) => {
                add_modifier(ctx, seat, upgrade, Effect::VoidBridge { area, units });
            }
            (E::StrikeAfterCombat, Command::Execute) => {
                add_modifier(ctx, seat, upgrade, Effect::Allow(Rule::StrikeAfterCombat));
            }
            (E::StrikeWithdraw { spend, count }, Command::Execute) => {
                spend_strike_dice(ctx, seat, spend, count);
                self.queue.push_front(upgrade.clone());
                self.stage = Stage::Withdraw { to: None };
            }
            (E::StrikeAim { spend }, Command::TargetEnemy { target }) => {
                spend_strike_dice(ctx, seat, spend, 1);
                if let combat::Combatant::Unit { unit } = target {
                    ctx.state.orbital.as_mut().expect("strike").aimed = Some(unit);
                    ctx.emit(EventKind::StrikeAimed { seat, unit });
                }
            }
            (E::StrikePlunder { spend }, Command::ChooseAsset { kind }) => {
                spend_strike_dice(ctx, seat, spend, 1);
                if let Some(victim) = strike_victim(ctx.state, seat)
                    && effects::lose_asset(ctx, victim, kind)
                {
                    effects::gain_asset(ctx, seat, kind);
                }
            }
            (E::StrikeSkim, Command::SpendDie { face }) => {
                spend_strike_dice(ctx, seat, face, 1);
                effects::gain_materiel(ctx, seat, 1);
                if let Some(victim) = strike_victim(ctx.state, seat) {
                    effects::lose_materiel(ctx, victim, 1);
                }
            }
            (effect, command) => unreachable!("upgrade {effect:?} got {command:?}"),
        }
    }
}

fn add_token(ctx: &mut Ctx<'_>, seat: Seat, kind: OrderKind) {
    let player = ctx.state.player_mut(seat);
    let left = player
        .orders_in_hand
        .get_mut(&kind)
        .expect("option names a token in hand");
    *left -= 1;
    player.event_deck_orders.push(kind);
    ctx.emit(EventKind::EventTokenAdded { seat, kind });
}

impl Step for UpgradeFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match &self.stage {
                Stage::Ask => {
                    let Some(id) = self.current().cloned() else {
                        self.stage = Stage::Finished;
                        continue;
                    };
                    let options = options(
                        ctx.content,
                        ctx.state,
                        self.seat,
                        self.system,
                        self.place,
                        &id,
                    );
                    if options.is_empty() {
                        self.queue.pop_front();
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::Tokens { left } => {
                    if *left == 0 || token_options(ctx.state, self.seat).is_empty() {
                        self.next();
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::Demolish { .. } => return Flow::Await,
                Stage::Withdraw { to } => {
                    if withdraw_options(ctx.state, self.seat, self.system, *to).is_empty() {
                        self.next();
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let Some(upgrade) = self.current() else {
            return Vec::new();
        };
        let (seat, kind, mut options) = match &self.stage {
            Stage::Ask => (
                self.seat,
                DecisionKind::UseOrderUpgrade {
                    upgrade: upgrade.clone(),
                },
                options(content, state, self.seat, self.system, self.place, upgrade),
            ),
            Stage::Tokens { .. } => (
                self.seat,
                DecisionKind::UseOrderUpgrade {
                    upgrade: upgrade.clone(),
                },
                token_options(state, self.seat),
            ),
            Stage::Demolish { owner, area } => {
                return vec![DecisionRequest {
                    seat: *owner,
                    kind: DecisionKind::DestroyForUpgrade {
                        upgrade: upgrade.clone(),
                        area: *area,
                    },
                    options: demolition_options(state, self.seat),
                }];
            }
            Stage::Withdraw { to } => (
                self.seat,
                DecisionKind::UseOrderUpgrade {
                    upgrade: upgrade.clone(),
                },
                withdraw_options(state, self.seat, self.system, *to),
            ),
            Stage::Finished => return Vec::new(),
        };
        // Первый корабль ухода обязателен: кубики за него уже потрачены.
        if !matches!(self.stage, Stage::Withdraw { to: None }) {
            options.push(Command::Done);
        }
        vec![DecisionRequest {
            seat,
            kind,
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, _seat: Seat, command: Command) {
        let upgrade = self.current().cloned().expect("a request is open");
        match (&self.stage, command) {
            (Stage::Ask | Stage::Tokens { .. } | Stage::Withdraw { .. }, Command::Done) => {
                self.next();
            }
            (Stage::Withdraw { .. }, Command::MoveUnit { unit, to }) => {
                effects::move_unit(ctx, unit, to);
                self.stage = Stage::Withdraw { to: Some(to) };
            }
            (Stage::Ask, command) => self.apply(ctx, &upgrade, command),
            (Stage::Tokens { left }, Command::AddEventToken { kind }) => {
                let left = left.saturating_sub(1);
                add_token(ctx, self.seat, kind);
                self.stage = Stage::Tokens { left };
            }
            (Stage::Demolish { .. }, Command::DestroyUnit { unit }) => {
                effects::destroy_unit(ctx, unit, DestroyCause::OrderUpgrade);
                self.next();
            }
            (Stage::Demolish { .. }, Command::DestroyStructure { structure }) => {
                effects::destroy_structure(ctx, structure, DestroyCause::OrderUpgrade);
                self.next();
            }
            (stage, command) => unreachable!("order upgrade at {stage:?} got {command:?}"),
        }
    }
}
