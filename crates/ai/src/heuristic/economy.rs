//! Развёртывание, господство, способности фракций и лавка улучшений.
//!
//! - Покупка отрядов: самый выгодный отряд по ценности за цену, в область, где он нужнее
//!   (угроза, своя цель, место по вместимости); корабли — пока их меньше половины наземных.
//!   Тайник и кузня тратятся, только если без них покупка невозможна или отряд дорогой.
//!   Если в системе стоит купить город или фабрику, их цена откладывается.
//! - Постройки: город, пока он поднимает уровень командования (первые два дороже всего),
//!   фабрика в системе без своей фабрики, бастион на ценный мир под угрозой.
//! - Господство: жетон того вида, которого меньше и который нужнее; способность фракции —
//!   по оценке позиции после её применения к копии вида партии.
//! - Лавка: улучшение берётся, если его ценность выше цены и после покупки остаётся запас
//!   снабжения на отряды.

use stars_core::board::{AreaId, SystemId};
use stars_core::combat::CombatCardId;
use stars_core::content::{OrderUpgradeEffect, UnitDef};
use stars_core::decision::Unavailable;
use stars_core::economy::AssetKind;
use stars_core::pieces::{AreaStatus, StructureKind, UnitClass};
use stars_core::{Command, DecisionKind, DecisionRequest};

use super::Ctx;
use super::combat::effect_value;
use super::eval;
use super::know::{Know, unit_def_value};
use super::weights::W;

/// Лучшая постройка для системы: вид, мир и ценность (без цены).
fn best_structure(know: &Know<'_>, system: SystemId) -> Option<(StructureKind, AreaId, i32)> {
    let mut best: Option<(StructureKind, AreaId, i32)> = None;
    let level = usize::from(know.my().command_level);
    let has_factory = know.has_factory_in(know.me, system);
    for area in know.board().areas_of(system) {
        if !area.is_world() || know.status(area.id, know.me) != AreaStatus::Friendly {
            continue;
        }
        if know.structures_in(area.id).next().is_some() {
            continue;
        }
        let risk = eval::risk(know, area.id, know.me, 100);
        let capacity = i32::from(area.base_capacity());
        let mut options = Vec::new();
        if let Some(&value) = W.city_level.get(level) {
            options.push((StructureKind::City, value - risk));
        }
        if !has_factory {
            options.push((
                StructureKind::Factory,
                W.factory_new_system + capacity * 8 - risk,
            ));
        }
        let worth = know.area_value(area.id, know.me);
        if know.has_objective(know.me, area.id) || know.threat(area.id, know.me) > 0 {
            options.push((
                StructureKind::Bastion,
                W.bastion_objective * worth / (worth + 200) + know.threat(area.id, know.me),
            ));
        }
        for (kind, value) in options {
            if best.is_none_or(|(_, _, v)| value > v) {
                best = Some((kind, area.id, value));
            }
        }
    }
    best
}

/// Ценность развёртывания в системе при бюджете `budget` снабжения.
pub fn deploy_value(ctx: &mut Ctx<'_>, system: SystemId, budget: i32) -> i32 {
    let know = &ctx.know;
    let mut value = 0;
    let limit = i32::from(know.deploy_limit(know.me, system));
    let mut budget = budget;
    if let Some((kind, _, worth)) = best_structure(know, system) {
        let cost = i32::from(know.faction(know.me).structure_costs.of(kind));
        if cost <= budget && worth > cost * W.materiel {
            value += worth - cost * W.materiel / 2;
            budget -= cost;
        }
    }
    let room: i32 = know
        .board()
        .areas_of(system)
        .filter(|a| {
            matches!(
                know.status(a.id, know.me),
                AreaStatus::Friendly | AreaStatus::Uncontrolled
            )
        })
        .map(|a| {
            (i32::from(know.capacity(a.id)) - know.units_of_in(know.me, a.id).count() as i32).max(0)
        })
        .sum();
    let limit = limit.min(room);
    if limit > 0 && budget >= 2 {
        let spend = budget.min(limit * 3);
        value += spend * W.deploy_per_materiel;
        if ctx.params.threats {
            let threatened = know
                .board()
                .areas_of(system)
                .any(|a| know.owners(a.id).contains(&know.me) && know.threat(a.id, know.me) > 0);
            if threatened {
                value += W.deploy_threatened;
            }
        }
    }
    value
}

/// Ценность господства в системе: жетоны ресурсов и способность фракции.
pub fn dominate_value(ctx: &mut Ctx<'_>, system: SystemId) -> i32 {
    let know = &ctx.know;
    let mut value = 0;
    for area in know.board().areas_of(system) {
        let Some(world) = area.world() else { continue };
        if know.status(area.id, know.me) != AreaStatus::Friendly {
            continue;
        }
        if let Some(icon) = world.asset {
            let full = icon
                .fixed()
                .is_some_and(|kind| know.asset(kind) >= stars_core::economy::MAX_ASSETS_PER_KIND);
            if !full {
                value += W.asset_token + 4;
            }
        }
    }
    let own_worlds_here = know
        .board()
        .areas_of(system)
        .filter(|a| a.is_world() && know.status(a.id, know.me) == AreaStatus::Friendly)
        .count();
    if own_worlds_here > 0 && know.faction(know.me).dominate.is_some() {
        value += 12;
    }
    value
}

/// Ценность стратегии в системе при бюджете: лучшее доступное улучшение и карта события.
pub fn strategize_value(ctx: &mut Ctx<'_>, system: SystemId, budget: i32) -> i32 {
    let know = &ctx.know;
    if !know.present_in(know.me, system) {
        return W.defer;
    }
    let spare = budget - W.reserve_for_units;
    let mut best = 0;
    for offer in &know.my().combat_market {
        if offer.unavailable.is_some() || i32::from(offer.cost) > spare {
            continue;
        }
        let card = CombatCardId(offer.id.clone());
        let gain = card_value(know, &card) - worst_deck_card(know).1;
        best = best.max(gain - i32::from(offer.cost) * W.materiel);
    }
    for offer in &know.my().order_market {
        if offer.unavailable.is_some() || i32::from(offer.cost) > spare {
            continue;
        }
        let id = stars_core::content::OrderUpgradeId(offer.id.clone());
        let gain = order_upgrade_value(know, &id);
        best = best.max(gain - i32::from(offer.cost) * W.materiel);
    }
    best + W.defer
}

/// Ценность боевой карты: значки и способности.
pub fn card_value(know: &Know<'_>, card: &CombatCardId) -> i32 {
    let Some(def) = know.content.combat_cards().card(card) else {
        return 0;
    };
    let icons = i32::from(def.icons.offence) * W.icon_offence
        + i32::from(def.icons.defence) * W.icon_defence
        + i32::from(def.icons.morale) * W.icon_morale;
    let general: i32 = def.general.iter().map(effect_value).sum();
    let unit: i32 = def
        .unit
        .as_ref()
        .map_or(0, |u| u.abilities.iter().map(effect_value).sum::<i32>() / 2);
    icons + general + unit
}

/// Самая слабая карта своей колоды и её ценность.
fn worst_deck_card(know: &Know<'_>) -> (Option<CombatCardId>, i32) {
    know.my()
        .deck_cards
        .iter()
        .map(|c| (Some(c.clone()), card_value(know, c)))
        .min_by_key(|(_, v)| *v)
        .unwrap_or((None, 0))
}

/// Ценность улучшения приказа (прикидка по виду способности).
pub fn order_upgrade_value(know: &Know<'_>, id: &stars_core::content::OrderUpgradeId) -> i32 {
    let Some(def) = know.content.order_upgrades().upgrade(id) else {
        return 0;
    };
    let ships = know
        .view
        .units
        .iter()
        .any(|u| u.owner == know.me && u.class == UnitClass::Ship);
    use OrderUpgradeEffect as E;
    let base = match &def.effect {
        e if e.is_strike() => {
            if ships {
                45
            } else {
                15
            }
        }
        E::SummonAfterOrder { .. } | E::OrderAsAny => 55,
        E::CrossStorms { .. } | E::BastionFactories | E::VoidBridge { .. } => 40,
        E::ReinforceAbroad | E::ShareWorld | E::StrikeAfterCombat | E::SwapStructure => 30,
        E::ExtraEventTokens { .. } | E::StrategizeAbsent | E::StructureFirst => 20,
        _ => 20,
    };
    base * know.rounds_left().min(5) / 5
}

/// Где отряд нужнее: место, угроза, своя цель.
fn placement_need(ctx: &Ctx<'_>, area: AreaId, def: &UnitDef) -> i32 {
    let know = &ctx.know;
    let mine = know.units_of_in(know.me, area).count() as i32;
    let room = i32::from(know.capacity(area)) - mine;
    if room <= 0 {
        return -500;
    }
    let mut need = room * 2;
    if ctx.params.threats {
        let gap = know.threat(area, know.me) - know.defence(area, know.me);
        need += gap.clamp(0, 30) * 2;
    }
    if know.has_objective(know.me, area) {
        need += 15;
    }
    if def.class == UnitClass::Ship {
        let ships = know
            .view
            .units
            .iter()
            .filter(|u| u.owner == know.me && u.class == UnitClass::Ship)
            .count() as i32;
        let ground = know
            .view
            .units
            .iter()
            .filter(|u| u.owner == know.me && u.class == UnitClass::Ground)
            .count() as i32;
        if ships * 2 >= ground.max(2) {
            need -= 25;
        }
        // Корабль у чужого мира может бить с орбиты.
        let enemy_world_nearby = know
            .board()
            .links(area)
            .iter()
            .any(|l| l.border.is_none() && know.status(l.to, know.me) == AreaStatus::Enemy);
        if enemy_world_nearby {
            need += 10;
        }
    }
    need
}

/// Сколько снабжения отложить на постройку в этой системе.
fn structure_reserve(know: &Know<'_>, system: SystemId) -> i32 {
    match best_structure(know, system) {
        Some((kind, _, worth)) => {
            let cost = i32::from(know.faction(know.me).structure_costs.of(kind));
            if worth >= cost * W.materiel + 20 && i32::from(know.my().materiel) >= cost + 2 {
                cost
            } else {
                0
            }
        }
        None => 0,
    }
}

fn buy_unit_score(ctx: &mut Ctx<'_>, option: &Command, reserve: i32, kind: &DecisionKind) -> i32 {
    let Command::BuyUnit {
        unit,
        area,
        cache,
        forge_for_level,
        scheme,
    } = option
    else {
        return i32::MIN;
    };
    let Some(def) = ctx.know.unit_def_of(ctx.know.me, unit) else {
        return i32::MIN;
    };
    let offer = match kind {
        DecisionKind::DeployUnits { offers, .. } => offers.iter().find(|o| &o.unit == unit),
        _ => None,
    };
    let base = offer.map_or(def.cost, |o| o.cost);
    let mut price = i32::from(base);
    if *scheme {
        price = offer
            .and_then(|o| {
                if *cache {
                    o.scheme_cache_cost
                } else {
                    o.scheme_cost
                }
            })
            .map_or(price, i32::from);
    } else if *cache {
        price = offer
            .and_then(|o| o.cache_cost)
            .map_or(price - 2, i32::from);
    }
    let materiel = i32::from(ctx.know.my().materiel);
    if materiel - price < reserve {
        return i32::MIN / 2;
    }
    let mut score = unit_def_value(def) - price * W.materiel + placement_need(ctx, *area, def);
    if *cache {
        score -= if base >= 4 { 4 } else { 14 };
    }
    if *forge_for_level || def.forge {
        score -= 12;
    }
    if *scheme {
        score -= 6;
    }
    score + ctx.noise() / 3
}

/// Покупка отрядов развёртыванием (и в других шагах покупки, где варианты — `BuyUnit`).
pub fn deploy_units(ctx: &mut Ctx<'_>, request: &DecisionRequest, system: SystemId) -> Command {
    let reserve = structure_reserve(&ctx.know, system);
    let mut scored = Vec::new();
    for option in &request.options {
        if !matches!(option, Command::BuyUnit { .. }) {
            continue;
        }
        let score = buy_unit_score(ctx, option, reserve, &request.kind);
        if score > 0 {
            scored.push((score, option.clone()));
        }
    }
    match super::generic::refine(ctx, scored) {
        Some(command) => command,
        None if request.options.contains(&Command::Done) => Command::Done,
        None => super::generic::choose(ctx, request),
    }
}

/// Покупка постройки развёртыванием.
pub fn deploy_structure(ctx: &mut Ctx<'_>, request: &DecisionRequest, system: SystemId) -> Command {
    let target = best_structure(&ctx.know, system);
    let level = usize::from(ctx.know.my().command_level);
    let mut scored = Vec::new();
    for option in &request.options {
        let Command::BuyStructure {
            structure,
            area,
            cache,
        } = option
        else {
            continue;
        };
        let know = &ctx.know;
        let cost = i32::from(know.faction(know.me).structure_costs.of(*structure))
            - if *cache { 2 } else { 0 };
        let mut worth = match structure {
            StructureKind::City => W.city_level.get(level).copied().unwrap_or(10),
            StructureKind::Factory => {
                if know.has_factory_in(know.me, system) {
                    5
                } else {
                    W.factory_new_system + i32::from(know.capacity(*area)) * 8
                }
            }
            StructureKind::Bastion => {
                let value = know.area_value(*area, know.me);
                W.bastion_objective * value / (value + 200) + know.threat(*area, know.me)
            }
        };
        if target.is_some_and(|(k, a, _)| k == *structure && a == *area) {
            worth += 10;
        }
        if ctx.params.threats {
            worth -= eval::risk(know, *area, know.me, worth);
        }
        let score = worth - cost * W.materiel - if *cache { 8 } else { 0 } + ctx.noise() / 3;
        if score > 0 {
            scored.push((score, option.clone()));
        }
    }
    match super::generic::refine(ctx, scored) {
        Some(command) => command,
        None if request.options.contains(&Command::Done) => Command::Done,
        None => super::generic::choose(ctx, request),
    }
}

/// Какой жетон взять за значок «на выбор».
pub fn choose_asset(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let know = &ctx.know;
    let forge_needed = know
        .faction(know.me)
        .units
        .iter()
        .any(|u| u.forge || u.level > know.my().command_level);
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let Command::ChooseAsset { kind } = option else {
            continue;
        };
        let have = i32::from(know.asset(*kind));
        let mut score = 30 - have * 12;
        score += match kind {
            AssetKind::Forge if forge_needed => 10,
            AssetKind::Cache => 6,
            AssetKind::Reinforcement => 8,
            _ => 0,
        };
        if have >= 3 {
            score -= 100;
        }
        let score = score + super::jitter(&mut ctx.rng, ctx.params.noise) / 4;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Способность фракции при господстве: по оценке позиции после неё.
pub fn faction_ability(ctx: &mut Ctx<'_>, request: &DecisionRequest, system: SystemId) -> Command {
    let _ = system;
    let threats = ctx.params.threats;
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = match option {
            Command::Done => 0,
            Command::BuyUnit { .. } => buy_unit_score(ctx, option, 0, &request.kind),
            other => eval::delta(&ctx.know, other, threats).unwrap_or(0),
        };
        let score = score + ctx.noise() / 3;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or(Command::Done, |(_, c)| c)
}

/// Лавка улучшений.
pub fn buy_upgrades(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let DecisionKind::BuyUpgrades { combat, orders, .. } = &request.kind else {
        return super::generic::choose(ctx, request);
    };
    let know = &ctx.know;
    let materiel = i32::from(know.my().materiel);
    let reserve = if know.rounds_left() <= 1 {
        0
    } else {
        W.reserve_for_units
    };
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = match option {
            Command::Done => 0,
            Command::BuyCombatUpgrade { card, replace } => {
                let cost = combat
                    .iter()
                    .find(|o| o.id == card.0)
                    .filter(|o| {
                        o.unavailable.is_none() || o.unavailable == Some(Unavailable::Owned)
                    })
                    .map_or(0, |o| i32::from(o.cost));
                let gain = card_value(know, card) - card_value(know, replace);
                let spare = materiel - cost - reserve;
                if spare < 0 {
                    i32::MIN / 2
                } else {
                    gain * 2 - cost * W.materiel
                }
            }
            Command::BuyOrderUpgrade { upgrade } => {
                let cost = orders
                    .iter()
                    .find(|o| o.id == upgrade.0)
                    .map_or(0, |o| i32::from(o.cost));
                let spare = materiel - cost - reserve;
                if spare < 0 {
                    i32::MIN / 2
                } else {
                    order_upgrade_value(know, upgrade) - cost * W.materiel
                }
            }
            _ => 0,
        };
        let score = score + super::jitter(&mut ctx.rng, ctx.params.noise) / 4;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or(Command::Done, |(_, c)| c)
}
