//! Приказы: планирование, раскрытие и выбор между исполнением и колодой событий.
//!
//! **Планирование.** Каждый раз, когда нужно положить приказ, бот заново собирает план
//! раунда: оценивает каждую пару «система, вид приказа» из вариантов (наступление — планом
//! наступления, развёртывание — бюджетом и постройками, господство — жетонами
//! и способностью фракции, стратегия — лучшим улучшением) и жадно набирает столько пар,
//! сколько приказов осталось положить, с убывающей ценностью повторов и общим бюджетом
//! снабжения. Уже лежащие свои приказы учитываются: верхние бот видит, нижние выводит
//! из запаса. Из набранного кладётся сначала тот приказ, который в своей стопке должен
//! исполниться позже (стопка исполняется сверху): развёртывание ложится поверх наступления
//! той же системы, чтобы сначала купить, а потом идти. Жетон поверх чужого приказа
//! в системе, где у бота есть что терять, получает добавку: чужой приказ не раскроется,
//! пока бот не раскроет свой.
//!
//! **Раскрытие.** Из своих верхних приказов раскрывается самый ценный сейчас; развёртывание
//! и господство идут раньше наступления, а жетон, который держит под собой чужой приказ,
//! бот раскрывает как можно позже.
//!
//! **Исполнение.** Приказ исполняется, если он сейчас ценнее лишней карты события; иначе
//! откладывается на колоду событий.

use std::collections::BTreeMap;

use stars_core::board::SystemId;
use stars_core::orders::OrderKind;
use stars_core::{Command, DecisionKind, DecisionRequest};

use super::Ctx;
use super::advance;
use super::economy;
use super::refresh;
use super::weights::W;

/// Желаемый порядок исполнения в одной стопке: меньше — раньше.
fn resolve_rank(kind: OrderKind) -> i32 {
    match kind {
        OrderKind::Deploy => 0,
        OrderKind::Strategize => 1,
        OrderKind::Advance => 2,
        OrderKind::Dominate => 3,
    }
}

/// Ценность приказа вида `kind` на системе сейчас.
pub fn order_value(ctx: &mut Ctx<'_>, system: SystemId, kind: OrderKind, budget: i32) -> i32 {
    match kind {
        OrderKind::Advance => advance::plan_value(ctx, system),
        OrderKind::Deploy => economy::deploy_value(ctx, system, budget),
        OrderKind::Dominate => economy::dominate_value(ctx, system),
        OrderKind::Strategize => economy::strategize_value(ctx, system, budget),
    }
}

/// Есть ли у бота что терять в системе или рядом с ней: тогда чужой приказ там опасен.
fn at_stake_near(ctx: &Ctx<'_>, system: SystemId) -> bool {
    let know = &ctx.know;
    let mut systems = vec![system];
    systems.extend(know.open_neighbours(system));
    systems
        .into_iter()
        .any(|s| know.assets_at_stake(s, know.me) > 0)
}

/// Положить приказ.
pub fn place(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let remaining = match request.kind {
        DecisionKind::PlaceOrder { remaining } => usize::from(remaining.max(1)),
        _ => 1,
    };
    let placed = ctx.know.own_orders();
    let materiel = i32::from(ctx.know.my().materiel);
    // Снабжение, которое уже заложено лежащими приказами развёртывания и стратегии.
    let committed: i32 = placed
        .iter()
        .filter(|(_, k)| matches!(k, Some(OrderKind::Deploy | OrderKind::Strategize)))
        .count() as i32
        * 5;
    let mut budget = (materiel - committed).max(0);
    let mut hand: BTreeMap<OrderKind, i32> = BTreeMap::new();
    if let Some(own) = &ctx.know.my().own_orders_in_hand {
        for (kind, count) in own {
            hand.insert(*kind, i32::from(*count));
        }
    }

    // Оценка всех вариантов.
    let mut candidates: Vec<(SystemId, OrderKind, i32)> = Vec::new();
    for option in &request.options {
        let Command::PlaceOrder { system, kind } = option else {
            continue;
        };
        let mut value = order_value(ctx, *system, *kind, budget);
        if placed.contains(&(*system, Some(*kind))) {
            value = value / 4 - 10;
        }
        if ctx.params.threats
            && ctx
                .know
                .stack_top(*system)
                .is_some_and(|top| top != ctx.know.me)
            && at_stake_near(ctx, *system)
        {
            value += W.block_stack;
        }
        value += ctx.noise();
        candidates.push((*system, *kind, value));
    }
    if candidates.is_empty() {
        return super::generic::choose(ctx, request);
    }

    // Жадный план раунда.
    let mut picks: Vec<(SystemId, OrderKind, i32)> = Vec::new();
    let mut pool = candidates.clone();
    while picks.len() < remaining && !pool.is_empty() {
        let (index, _) = pool
            .iter()
            .enumerate()
            .filter(|(_, (_, kind, _))| hand.get(kind).copied().unwrap_or(0) > 0)
            .max_by_key(|(_, (_, _, v))| *v)
            .unwrap_or((0, &pool[0]));
        let pick = pool.remove(index);
        *hand.entry(pick.1).or_default() -= 1;
        if matches!(pick.1, OrderKind::Deploy | OrderKind::Strategize) {
            budget = (budget - 5).max(0);
            // Следующие покупки беднее.
            for entry in &mut pool {
                if matches!(entry.1, OrderKind::Deploy | OrderKind::Strategize) {
                    entry.2 = entry.2 * 2 / 3;
                }
            }
        }
        for entry in &mut pool {
            if entry.0 == pick.0 && entry.1 == pick.1 {
                entry.2 = entry.2 / 4 - 10;
            }
        }
        picks.push(pick);
    }
    // Что положить сейчас: в одной системе первым ложится то, что исполнится позже.
    let now = picks
        .iter()
        .max_by_key(|(system, kind, value)| {
            let later = picks
                .iter()
                .any(|(s, k, _)| s == system && resolve_rank(*k) < resolve_rank(*kind));
            (i32::from(later), *value)
        })
        .copied()
        .unwrap_or(candidates[0]);
    Command::PlaceOrder {
        system: now.0,
        kind: now.1,
    }
}

/// Раскрыть приказ (или сбросить замысел вместо раскрытия).
pub fn reveal(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let budget = i32::from(ctx.know.my().materiel);
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = match option {
            Command::RevealOrder { system } => {
                let kind = ctx
                    .know
                    .view
                    .order_stacks
                    .iter()
                    .find(|s| s.system == *system)
                    .and_then(|s| s.tokens.last())
                    .and_then(|t| t.kind);
                let Some(kind) = kind else {
                    continue;
                };
                let mut score = order_value(ctx, *system, kind, budget);
                score += match kind {
                    OrderKind::Deploy => W.reveal_deploy_first,
                    OrderKind::Dominate => W.reveal_deploy_first / 2,
                    _ => 0,
                };
                // Держит под собой чужой приказ: раскрыть попозже.
                let blocks = ctx
                    .know
                    .view
                    .order_stacks
                    .iter()
                    .find(|s| s.system == *system)
                    .is_some_and(|s| {
                        s.tokens.len() >= 2 && s.tokens[s.tokens.len() - 2].owner != ctx.know.me
                    });
                if blocks && ctx.params.threats {
                    score -= W.reveal_blocker_delay;
                }
                score
            }
            Command::UseScheme { card } => refresh::scheme_instead_value(ctx, card),
            _ => 0,
        };
        let score = score + ctx.noise();
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Исполнить приказ или положить его на колоду событий.
pub fn execute_or_defer(
    ctx: &mut Ctx<'_>,
    request: &DecisionRequest,
    system: SystemId,
    kind: OrderKind,
) -> Command {
    let budget = i32::from(ctx.know.my().materiel);
    let value = order_value(ctx, system, kind, budget);
    let execute = value > W.defer;
    let choice = if execute {
        Command::Execute
    } else {
        Command::Defer
    };
    if request.options.contains(&choice) {
        choice
    } else {
        request.options[0].clone()
    }
}
