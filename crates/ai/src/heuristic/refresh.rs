//! Фаза обновления и мелкие решения: карты событий, шторм, замыслы, улучшения приказов,
//! лишние отряды, выбор соперника и потеря жетона.
//!
//! - Карта события: по ценности способности в текущем положении (бесплатные отряды,
//!   город, высадка на ничий мир со своей целью ценнее всего); замысел сравнивается
//!   с тем, что уже лежит в игре.
//! - Шторм: ход, после которого лучше баланс границ (перекрыта дорога соперника к своему,
//!   открыта своя дорога к своим целям) и оценка позиции с угрозами.
//! - Способность события: варианты, которые можно применить к копии вида партии,
//!   сравниваются по оценке позиции; остальные — по правилам для вида команды.
//! - Замыслы в бою: если исход боя ещё не решён; удар — всегда; поворот шторма — если
//!   новый ход шторма заметно лучше.
//! - Улучшение приказа: применяется почти всегда, вариант — по правилам для вида команды.

use stars_core::board::{Border, SystemId};
use stars_core::content::{EventCardId, EventCardKind, EventEffect};
use stars_core::decision::{Bounty, StormMove};
use stars_core::economy::AssetKind;
use stars_core::pieces::{AreaStatus, UnitClass};
use stars_core::view::GameView;
use stars_core::{Command, DecisionRequest};

use super::Ctx;
use super::combat;
use super::eval;
use super::generic;
use super::know::Know;
use super::weights::W;

/// Ценность карты события сейчас.
pub fn event_value(ctx: &Ctx<'_>, card: &EventCardId) -> i32 {
    let know = &ctx.know;
    let Some(def) = know.content.events().card(card) else {
        return 0;
    };
    let Some(effect) = &def.effect else { return 0 };
    let materiel = i32::from(know.my().materiel);
    use EventEffect as E;
    let value = match effect {
        E::PlaceFreeUnits { .. } => 70,
        E::WorldBounty => 25,
        E::GainAssets { assets } => assets.len() as i32 * W.asset_token,
        E::PlaceBastion { .. } => 25,
        E::OrderUpgradeDiscount | E::CombatUpgradeDiscount => {
            if materiel >= 3 {
                30
            } else {
                5
            }
        }
        E::SacrificeForUpgrade { .. } => 20,
        E::EchoDraw { .. } => 30,
        E::DriftShip { .. } => 25,
        E::PlaceCity { cost } => {
            if materiel >= i32::from(*cost) && know.my().command_level < 3 {
                W.city_level[usize::from(know.my().command_level.min(2))]
            } else {
                5
            }
        }
        E::DropUnit => {
            let open_objective = know.board().areas().iter().any(|a| {
                a.is_world()
                    && know.status(a.id, know.me) == AreaStatus::Uncontrolled
                    && know.has_objective(know.me, a.id)
            });
            if open_objective {
                know.objective_value(know.me) / 2
            } else {
                20
            }
        }
        E::Shakedown { materiel } => i32::from(*materiel) * W.materiel + 10,
        E::CheapUnit => 20,
        E::TurnStorm | E::ShiftOrder => 15,
        _ => 30,
    };
    if def.kind == EventCardKind::Scheme && know.my().scheme.is_some() {
        // Новый замысел вытесняет прежний.
        return value - 20;
    }
    value
}

/// Какую карту события оставить.
pub fn choose_event_card(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let Command::ChooseEventCard { card } = option else {
            continue;
        };
        let score = event_value(ctx, card) + ctx.noise();
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Баланс границ со штормами: плюс за перекрытую дорогу соперника к своему, минус за
/// перекрытую свою дорогу к своим целям и к чужим мирам.
pub fn storm_balance(know: &Know<'_>) -> i32 {
    let board = know.board();
    let mut total = 0;
    for system in board.systems() {
        for other in board.adjacent_systems(system.id) {
            if other <= system.id {
                continue;
            }
            let Some(border) = board.border_between(system.id, other) else {
                continue;
            };
            if !board.has_storm(border) {
                continue;
            }
            for (a, b) in [(system.id, other), (other, system.id)] {
                total += crossing_value(know, a, b);
            }
        }
    }
    total
}

/// Что значит для бота дорога из системы `from` в `to`: отрицательно, если она нужна ему,
/// положительно, если по ней ему грозят.
fn crossing_value(know: &Know<'_>, from: SystemId, to: SystemId) -> i32 {
    let mut value = 0;
    let mine_there: i32 = know
        .board()
        .areas_of(to)
        .filter(|a| know.owners(a.id).contains(&know.me))
        .map(|a| know.area_value(a.id, know.me))
        .sum();
    let enemy_units_here = know
        .board()
        .areas_of(from)
        .flat_map(|a| know.units_in(a.id))
        .filter(|u| u.owner != know.me)
        .count() as i32;
    if enemy_units_here > 0 && mine_there > 0 {
        value += W.storm_block * (mine_there.min(400)) / 200;
    }
    let my_units_here = know
        .board()
        .areas_of(from)
        .flat_map(|a| know.units_in(a.id))
        .filter(|u| u.owner == know.me)
        .count() as i32;
    let targets_there = know.board().areas_of(to).any(|a| {
        a.is_world()
            && !know.owners(a.id).contains(&know.me)
            && (know.has_objective(know.me, a.id) || !know.owners(a.id).is_empty())
    });
    if my_units_here > 0 && targets_there {
        value -= W.storm_block;
    }
    value
}

fn storm_score(ctx: &Ctx<'_>, view: &GameView) -> i32 {
    let next = Know::new(ctx.know.content, view, ctx.know.me);
    let mut score = storm_balance(&next);
    if ctx.params.threats {
        score += eval::relative(&next, true) / 4;
    }
    score
}

/// Какой шторм и куда двинуть.
pub fn move_storm(ctx: &mut Ctx<'_>, request: &DecisionRequest, moves: &[StormMove]) -> Command {
    let _ = moves;
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = match option {
            Command::MoveStorm { .. } => match eval::simulate(&ctx.know, ctx.know.me, option) {
                Some(view) => storm_score(ctx, &view),
                None => 0,
            },
            _ => storm_score(ctx, ctx.know.view),
        };
        let score = score + ctx.noise() / 2;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Применить ли способность карты события и как.
pub fn resolve_event(ctx: &mut Ctx<'_>, request: &DecisionRequest, card: &EventCardId) -> Command {
    let value = event_value(ctx, card);
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = match option {
            Command::Done => 0,
            Command::Execute => value.max(1),
            Command::WorldBounty { world, take } => {
                let know = &ctx.know;
                match take {
                    Bounty::Materiel => {
                        let income = know.board().area(*world).world().map_or(0, |w| w.materiel);
                        i32::from(income) * W.materiel + 1
                    }
                    Bounty::Asset(kind) => W.asset_token + 6 - i32::from(know.asset(*kind)) * 6,
                }
            }
            other => generic::score(ctx, other),
        };
        let score = score + ctx.noise() / 3;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or(Command::Done, |(_, c)| c)
}

/// Ценность сброса замысла вместо раскрытия приказа.
pub fn scheme_instead_value(ctx: &Ctx<'_>, card: &EventCardId) -> i32 {
    let know = &ctx.know;
    let Some(effect) = know
        .content
        .events()
        .card(card)
        .and_then(|d| d.effect.clone())
    else {
        return 0;
    };
    match effect {
        EventEffect::RallySystem => {
            let routed = know
                .view
                .units
                .iter()
                .filter(|u| u.owner == know.me && u.routed)
                .count() as i32;
            routed * 12 - 10
        }
        EventEffect::RaidAdvance { .. } => 25,
        EventEffect::RoutInSystem => 10,
        EventEffect::RelocateGroup => 5,
        _ => 0,
    }
}

/// Сбросить ли замысел сейчас и как.
pub fn use_scheme(ctx: &mut Ctx<'_>, request: &DecisionRequest, card: &EventCardId) -> Command {
    let effect = ctx
        .know
        .content
        .events()
        .card(card)
        .and_then(|d| d.effect.clone());
    let in_combat = ctx.know.view.combat.is_some();
    let win = if in_combat {
        combat::my_win_now(ctx, &[], None)
    } else {
        500
    };
    // Стоит ли применять замысел вообще.
    let worth_using = match &effect {
        Some(EventEffect::StrikeAllOffence | EventEffect::StrikeRerollAndDie) => true,
        Some(EventEffect::FinishRouted) => true,
        Some(EventEffect::WithdrawAll) => win < 250,
        Some(EventEffect::RazeStructure) => win < 450,
        Some(EventEffect::RallyUnit | EventEffect::AegisTokens { .. } | EventEffect::RoutUnit) => {
            (150..=850).contains(&win)
        }
        Some(EventEffect::CrossStormsAndMorale) => storms_block_me(ctx),
        Some(EventEffect::TurnStorm) => true,
        Some(EventEffect::ShiftOrder) => false,
        _ => true,
    };
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = match option {
            Command::Done => {
                if worth_using {
                    0
                } else {
                    1000
                }
            }
            Command::Execute => 20,
            Command::MoveStorm { .. } => {
                let after = eval::simulate(&ctx.know, ctx.know.me, option)
                    .map_or(0, |view| storm_score(ctx, &view));
                // Поворот шторма: только если заметно лучше нынешнего.
                after - storm_score(ctx, ctx.know.view) - 10
            }
            Command::DestroyStructure { structure } => {
                let mine = ctx
                    .know
                    .view
                    .structures
                    .iter()
                    .any(|s| s.id == *structure && s.owner == ctx.know.me);
                if mine { -30 } else { 30 }
            }
            other => generic::score(ctx, other),
        };
        let score = score + ctx.noise() / 4;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or(Command::Done, |(_, c)| c)
}

/// Мешают ли штормы своим отрядам дойти до активной системы.
fn storms_block_me(ctx: &Ctx<'_>) -> bool {
    let know = &ctx.know;
    let Some(active) = &know.view.active_order else {
        return false;
    };
    let board = know.board();
    board
        .adjacent_systems(active.system)
        .into_iter()
        .any(|other| {
            let stormy = board
                .border_between(active.system, other)
                .is_some_and(|b: Border| board.has_storm(b));
            stormy
                && board
                    .areas_of(other)
                    .any(|a| know.units_of_in(know.me, a.id).any(|u| !u.routed))
        })
}

/// Применить ли улучшение приказа и как: применять почти всегда.
pub fn use_order_upgrade(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = match option {
            Command::Done => 0,
            Command::Execute => 20,
            Command::ExecuteAs { kind } => match &ctx.know.view.active_order {
                Some(active) => {
                    let budget = i32::from(ctx.know.my().materiel);
                    super::orders::order_value(ctx, active.system, *kind, budget)
                }
                None => 10,
            },
            Command::SwapStructure { to, .. } => match to {
                stars_core::pieces::StructureKind::City if ctx.know.my().command_level < 3 => 40,
                _ => -5,
            },
            Command::AddEventToken { .. } => 10,
            other => generic::score(ctx, other).max(1),
        };
        let score = score + ctx.noise() / 4;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or(Command::Done, |(_, c)| c)
}

/// Что уничтожить по требованию чужого улучшения: самое дешёвое.
pub fn destroy_for_upgrade(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let know = &ctx.know;
    let cheapest = request.options.iter().min_by_key(|option| match option {
        Command::DestroyUnit { unit } => know
            .view
            .units
            .iter()
            .find(|u| u.id == *unit)
            .map_or(0, |u| know.unit_value(u)),
        Command::DestroyStructure { structure } => know
            .view
            .structures
            .iter()
            .find(|s| s.id == *structure)
            .map_or(0, |s| super::know::structure_worth(s.kind)),
        _ => i32::MAX,
    });
    cheapest
        .cloned()
        .unwrap_or_else(|| request.options[0].clone())
}

/// Выбор соперника целью: лидер по целям, при равенстве — у кого больше жетонов.
pub fn choose_player(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let know = &ctx.know;
    request
        .options
        .iter()
        .max_by_key(|option| match option {
            Command::ChoosePlayer { seat } => {
                let p = know.player(*seat);
                let assets: i32 = AssetKind::ALL
                    .iter()
                    .map(|&k| i32::from(p.assets.count(k)))
                    .sum();
                i32::from(p.objectives_collected) * 100 + assets * 10
            }
            _ => i32::MIN,
        })
        .cloned()
        .unwrap_or_else(|| request.options[0].clone())
}

/// Какой свой жетон ресурса потерять: того вида, которого больше.
pub fn lose_asset(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let know = &ctx.know;
    request
        .options
        .iter()
        .max_by_key(|option| match option {
            Command::ChooseAsset { kind } => {
                i32::from(know.asset(*kind)) * 10
                    + match kind {
                        AssetKind::Cache => 3,
                        AssetKind::Reinforcement => 2,
                        AssetKind::Forge => 0,
                    }
            }
            _ => i32::MIN,
        })
        .cloned()
        .unwrap_or_else(|| request.options[0].clone())
}

/// Какие отряды уничтожить сверх вместимости: сначала дрогнувших и дешёвых.
pub fn destroy_excess(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let know = &ctx.know;
    request
        .options
        .iter()
        .min_by_key(|option| match option {
            Command::DestroyUnit { unit } => {
                know.view
                    .units
                    .iter()
                    .find(|u| u.id == *unit)
                    .map_or(0, |u| {
                        let ship_bonus = i32::from(u.class == UnitClass::Ship);
                        know.unit_value(u) - i32::from(u.routed) * 15 + ship_bonus
                    })
            }
            _ => i32::MAX,
        })
        .cloned()
        .unwrap_or_else(|| request.options[0].clone())
}
