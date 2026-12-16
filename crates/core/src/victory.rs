//! Победа, выбывание и ничьи. Правила в разделе «Победа и выбывание» `docs/rules-model.md`.
//!
//! - Победа по целям проверяется на первом шаге обновления, сразу после сбора целей
//!   (трактовка 2): кто собрал столько своих целей, сколько игроков начинало партию,
//!   побеждает. Если таких несколько, между ними решают дополнительные показатели.
//! - Выбывание проверяется после каждого исполненного приказа и после каждого события фазы
//!   обновления (трактовка 3). Игрок без единого своего мира выбывает: его фигуры и жетоны
//!   приказов снимаются с поля. Последний оставшийся побеждает сразу.
//! - После восьмого раунда побеждает собравший больше целей.
//! - Равенство разбивается по очереди: число целей, число своих миров, число отрядов на поле.
//!   Если равенство осталось, победа общая.

use serde::{Deserialize, Serialize};

use crate::engine::frame::Ctx;
use crate::event::EventKind;
use crate::pieces::AreaStatus;
use crate::player::Seat;
use crate::state::GameState;

/// Почему партия закончилась.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndReason {
    /// Кто-то собрал нужное число своих целей.
    Objectives,
    /// Все соперники выбыли.
    LastStanding,
    /// Своих миров не осталось ни у кого из оставшихся одновременно.
    Elimination,
    /// Прошли восемь раундов.
    RoundLimit,
}

/// Показатели игрока для подсчёта итогов, в порядке разбивки равенства.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub seat: Seat,
    pub objectives: u8,
    pub worlds: u8,
    pub units: u16,
    pub eliminated: bool,
}

impl Standing {
    fn key(&self) -> (u8, u8, u16) {
        (self.objectives, self.worlds, self.units)
    }
}

/// Итог партии.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameResult {
    /// Победители. Больше одного — общая победа.
    pub winners: Vec<Seat>,
    pub reason: EndReason,
    /// Раунд, в котором партия закончилась.
    pub round: u8,
    /// Показатели всех игроков на момент конца партии.
    pub standings: Vec<Standing>,
}

/// Сколько своих миров у игрока.
pub fn friendly_worlds(state: &GameState, seat: Seat) -> u8 {
    let count = state
        .board()
        .areas()
        .iter()
        .filter(|area| area.is_world())
        .filter(|area| state.pieces().status(area.id, seat) == AreaStatus::Friendly)
        .count();
    u8::try_from(count).unwrap_or(u8::MAX)
}

pub fn standing(state: &GameState, seat: Seat) -> Standing {
    let units = state.pieces().units().filter(|u| u.owner == seat).count();
    Standing {
        seat,
        objectives: state.player(seat).objectives_collected,
        worlds: friendly_worlds(state, seat),
        units: u16::try_from(units).unwrap_or(u16::MAX),
        eliminated: !state.round().is_active(seat),
    }
}

/// Победители среди кандидатов по очереди показателей; при полном равенстве все лучшие,
/// по порядку мест.
pub fn best_of(state: &GameState, candidates: &[Seat]) -> Vec<Seat> {
    let standings: Vec<Standing> = candidates.iter().map(|&s| standing(state, s)).collect();
    let Some(best) = standings.iter().map(Standing::key).max() else {
        return Vec::new();
    };
    let mut winners: Vec<Seat> = standings
        .iter()
        .filter(|s| s.key() == best)
        .map(|s| s.seat)
        .collect();
    winners.sort();
    winners
}

/// Сколько целей нужно для победы: столько, сколько игроков начинало партию.
pub fn objectives_to_win(state: &GameState) -> u8 {
    u8::try_from(state.players().len()).expect("few players")
}

fn finish(ctx: &mut Ctx<'_>, winners: Vec<Seat>, reason: EndReason) {
    let standings = ctx
        .state
        .players()
        .iter()
        .map(|p| standing(ctx.state, p.seat))
        .collect();
    let result = GameResult {
        winners,
        reason,
        round: ctx.state.round().round(),
        standings,
    };
    ctx.state.result = Some(result.clone());
    ctx.state.finished = true;
    ctx.emit(EventKind::GameEnded { result });
}

/// Собрать цели (первый шаг обновления) и проверить победу по ним.
/// `true`, если партия закончилась.
pub(crate) fn collect_objectives(ctx: &mut Ctx<'_>) -> bool {
    let seats = ctx.state.turn_order();
    // Все собирают одновременно: сначала решаем, что кому достаётся, затем забираем.
    let mut collected = Vec::new();
    for (index, token) in ctx.state.objectives.iter().enumerate() {
        if seats.contains(&token.owner)
            && ctx.state.pieces.status(token.area, token.owner) == AreaStatus::Friendly
        {
            collected.push(index);
        }
    }
    for &index in collected.iter().rev() {
        let token = ctx.state.objectives.remove(index);
        let player = ctx.state.player_mut(token.owner);
        player.objectives_collected += 1;
        let total = player.objectives_collected;
        ctx.emit(EventKind::ObjectiveCollected {
            seat: token.owner,
            area: token.area,
            total,
        });
    }
    let needed = objectives_to_win(ctx.state);
    let reached: Vec<Seat> = seats
        .into_iter()
        .filter(|&seat| ctx.state.player(seat).objectives_collected >= needed)
        .collect();
    if reached.is_empty() {
        return false;
    }
    let winners = best_of(ctx.state, &reached);
    finish(ctx, winners, EndReason::Objectives);
    true
}

/// Проверка выбывания после приказа.
pub(crate) fn after_order(ctx: &mut Ctx<'_>) {
    check_elimination(ctx);
}

/// Проверка выбывания после события фазы обновления.
pub(crate) fn after_event(ctx: &mut Ctx<'_>) {
    check_elimination(ctx);
}

fn check_elimination(ctx: &mut Ctx<'_>) {
    if ctx.state.finished {
        return;
    }
    let active = ctx.state.turn_order();
    let without_worlds: Vec<Seat> = active
        .iter()
        .copied()
        .filter(|&seat| friendly_worlds(ctx.state, seat) == 0)
        .collect();
    if without_worlds.is_empty() {
        return;
    }
    if without_worlds.len() == active.len() {
        // Миры потеряли все сразу. Источники такого случая не разбирают: партия кончается,
        // и победителя определяют показатели, как при одновременной победе.
        let winners = best_of(ctx.state, &active);
        finish(ctx, winners, EndReason::Elimination);
        return;
    }
    for seat in without_worlds {
        eliminate(ctx, seat);
    }
    let remaining = ctx.state.turn_order();
    if let [last] = remaining.as_slice() {
        finish(ctx, vec![*last], EndReason::LastStanding);
    }
}

/// Снять игрока с партии: все его фигуры и жетоны приказов уходят с поля.
fn eliminate(ctx: &mut Ctx<'_>, seat: Seat) {
    ctx.state.pieces.remove_all_of(seat);
    ctx.state.orders.remove_all_of(seat);
    ctx.state.round.eliminate(seat);
    ctx.emit(EventKind::PlayerEliminated { seat });
}

/// Конец восьмого раунда: побеждает собравший больше целей, равенство разбивается.
pub(crate) fn after_last_round(ctx: &mut Ctx<'_>) {
    let active = ctx.state.turn_order();
    let winners = best_of(ctx.state, &active);
    finish(ctx, winners, EndReason::RoundLimit);
}
