//! Полная процедура подготовки поля.
//!
//! - Система с руки: сначала домашняя (на неё встают стартовые силы), затем нейтральная
//!   с большим доходом.
//! - Клетка: рядом со своими системами; домашняя — подальше от чужих домашних.
//! - Сторона и поворот: сторона с более доходными и вместительными мирами.
//! - Стартовые силы: фабрика на самый вместительный мир, наземные отряды по мирам
//!   с местом, корабли в пустоты; на первой системе бот ставит большую часть сил.
//! - Чужая цель: жетон соперника, чей дом дальше всего от этой системы, на мир, где
//!   стоят свои отряды.
//! - Шторм: на границу, где он лучше всего перекрывает дорогу соперников к своему.

use stars_core::board::{AreaId, SystemId};
use stars_core::pieces::StructureKind;
use stars_core::system::SideDef;
use stars_core::{Command, DecisionRequest};

use super::Ctx;
use super::know::Know;
use super::refresh::storm_balance;

fn best_of(
    ctx: &mut Ctx<'_>,
    request: &DecisionRequest,
    mut score: impl FnMut(&Ctx<'_>, &Command) -> i32,
) -> Command {
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let value = score(ctx, option) + ctx.noise() / 4;
        if best.as_ref().is_none_or(|(s, _)| value > *s) {
            best = Some((value, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

fn side_worth(side: &SideDef) -> i32 {
    side.worlds()
        .map(|(_, w)| {
            i32::from(w.materiel) * 10
                + i32::from(w.capacity) * 3
                + i32::from(w.asset.is_some()) * 6
        })
        .sum()
}

/// Какую систему выложить.
pub fn tile(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    best_of(ctx, request, |ctx, option| {
        let Command::SetupTile { tile } = option else {
            return 0;
        };
        let Some(def) = ctx.know.content.systems().tile(tile) else {
            return 0;
        };
        if def.home.is_some() {
            return 1000;
        }
        side_worth(&def.a).max(side_worth(&def.b))
    })
}

/// Системы, где у бота уже есть фигуры, и его домашняя.
fn my_placed(know: &Know<'_>) -> Vec<SystemId> {
    let mut systems: Vec<SystemId> = know.my_systems().into_iter().collect();
    if let Some(home) = know.home_of(know.me)
        && !systems.contains(&home)
    {
        systems.push(home);
    }
    systems
}

/// В какую клетку положить систему.
pub fn cell(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let mine = my_placed(&ctx.know);
    let placing_home = ctx
        .know
        .view
        .setup
        .as_ref()
        .and_then(|s| s.chosen_tile.as_ref())
        .and_then(|t| ctx.know.content.systems().tile(t))
        .is_some_and(|t| t.home.is_some());
    let enemy_homes: Vec<(u8, u8)> = ctx
        .know
        .board()
        .systems()
        .iter()
        .filter(|s| s.home.is_some() && Some(s.id) != ctx.know.home_of(ctx.know.me))
        .map(|s| (s.pos.x, s.pos.y))
        .collect();
    let my_cells: Vec<(u8, u8)> = mine
        .iter()
        .map(|&s| {
            let pos = ctx.know.board().system(s).pos;
            (pos.x, pos.y)
        })
        .collect();
    best_of(ctx, request, |_, option| {
        let Command::SetupCell { x, y } = option else {
            return 0;
        };
        let dist = |&(a, b): &(u8, u8)| {
            (i32::from(a) - i32::from(*x)).abs() + (i32::from(b) - i32::from(*y)).abs()
        };
        let near_mine = my_cells.iter().map(dist).min().unwrap_or(0);
        let near_enemy = enemy_homes.iter().map(dist).min().unwrap_or(3);
        if placing_home {
            near_enemy * 10
        } else {
            -near_mine * 10 + near_enemy.min(2) * 2
        }
    })
}

/// Сторона и поворот системы.
pub fn orientation(ctx: &mut Ctx<'_>, request: &DecisionRequest, layouts: &[SideDef]) -> Command {
    let scores: Vec<i32> = layouts.iter().map(side_worth).collect();
    let mut best: Option<(i32, Command)> = None;
    for (index, option) in request.options.iter().enumerate() {
        let value = scores.get(index).copied().unwrap_or(0) + ctx.noise() / 4;
        if best.as_ref().is_none_or(|(s, _)| value > *s) {
            best = Some((value, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Стартовые силы на только что выложенную систему.
pub fn forces(ctx: &mut Ctx<'_>, request: &DecisionRequest, system: SystemId) -> Command {
    let placed_here: i32 = ctx
        .know
        .board()
        .areas_of(system)
        .map(|a| ctx.know.units_of_in(ctx.know.me, a.id).count() as i32)
        .sum();
    let capacity: i32 = ctx
        .know
        .board()
        .areas_of(system)
        .map(|a| i32::from(a.base_capacity()))
        .sum();
    best_of(ctx, request, |ctx, option| {
        let know = &ctx.know;
        let room = |area: AreaId| {
            i32::from(know.board().area(area).base_capacity())
                - know.units_of_in(know.me, area).count() as i32
        };
        match option {
            Command::Done => {
                if placed_here >= 4 || placed_here * 3 >= capacity * 2 {
                    50
                } else {
                    -10
                }
            }
            Command::SetupStructure { structure, area } => {
                let cap = i32::from(know.board().area(*area).base_capacity());
                let taken = know.structures_in(*area).count() as i32;
                let base = match structure {
                    StructureKind::Factory => 100,
                    StructureKind::City => 90,
                    StructureKind::Bastion => 70,
                };
                base + cap * 5 - taken * 200
            }
            Command::SetupUnit { area, .. } => {
                let r = room(*area);
                if r <= 0 {
                    -100
                } else {
                    40 + r * 5 + i32::from(know.objectives_at(*area).next().is_some()) * 5
                }
            }
            _ => 0,
        }
    })
}

/// Чей жетон цели положить и куда.
pub fn objective(ctx: &mut Ctx<'_>, request: &DecisionRequest, system: SystemId) -> Command {
    best_of(ctx, request, |ctx, option| {
        let Command::SetupObjective { owner, area } = option else {
            return 0;
        };
        let know = &ctx.know;
        let far = know
            .home_of(*owner)
            .map_or(2, |home| know.distance(home, system));
        far * 20 + know.units_of_in(know.me, *area).count() as i32 * 5
    })
}

/// Куда положить свой шторм.
pub fn storm(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    best_of(ctx, request, |ctx, option| {
        let Command::SetupStorm { border } = option else {
            return 0;
        };
        let mut view = ctx.know.view.clone();
        if !view.board.place_storm(*border) {
            return 0;
        }
        let next = Know::new(ctx.know.content, &view, ctx.know.me);
        storm_balance(&next)
    })
}
