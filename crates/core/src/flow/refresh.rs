//! Фаза обновления, см. раздел «3. Обновление» `docs/rules-model.md`.
//!
//! 1. Цели: все одновременно забирают свои цели со своих миров, сразу проверяется победа.
//! 2. Снабжение: каждый получает доход своих миров, излишек сверх 14 сгорает.
//! 3. Восстановление: дрогнувшие отряды снова в строю.
//! 4. События и штормы: по очереди от первого игрока, шаг [`EventStepFrame`] на каждого.
//!    После события каждого игрока проверяется выбывание.
//! 5. Конец раунда: проверка вместимости, снимаются эффекты до конца раунда, штормы снова
//!    могут двигаться, право первого хода переходит соседу слева, счётчик раундов растёт.
//!    После восьмого раунда партия заканчивается подсчётом итогов.

use serde::{Deserialize, Serialize};

use super::capacity::CapacityFrame;
use super::events::EventStepFrame;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::EventKind;
use crate::modifiers::Duration;
use crate::pieces::{AreaStatus, UnitId};
use crate::player::Seat;
use crate::round::RoundEnd;
use crate::victory;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    Objectives,
    Materiel,
    Rally,
    /// Событие следующего игрока. `done` — кто уже разыграл своё.
    Events {
        done: Vec<Seat>,
    },
    /// Событие игрока разыгрывается дочерним шагом.
    Event {
        done: Vec<Seat>,
    },
    EndOfRound,
    CapacityChecked,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RefreshFrame {
    stage: Stage,
}

impl RefreshFrame {
    pub fn new() -> Self {
        Self {
            stage: Stage::Objectives,
        }
    }
}

fn collect_materiel(ctx: &mut Ctx<'_>) {
    for seat in ctx.state.turn_order() {
        let income: u8 = ctx
            .state
            .board
            .areas()
            .iter()
            .filter_map(|area| area.world().map(|world| (area.id, world.materiel)))
            .filter(|&(area, _)| ctx.state.pieces.status(area, seat) == AreaStatus::Friendly)
            .map(|(_, materiel)| materiel)
            .fold(0u8, u8::saturating_add);
        effects::gain_materiel(ctx, seat, income);
    }
}

fn rally(ctx: &mut Ctx<'_>) {
    for seat in ctx.state.turn_order() {
        let units: Vec<UnitId> = ctx
            .state
            .pieces
            .units()
            .filter(|unit| unit.owner == seat && unit.routed)
            .map(|unit| unit.id)
            .collect();
        if units.is_empty() {
            continue;
        }
        for &unit in &units {
            ctx.state
                .pieces
                .unit_mut(unit)
                .expect("listed above")
                .routed = false;
        }
        ctx.emit(EventKind::UnitsRallied { seat, units });
    }
}

impl Step for RefreshFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match &mut self.stage {
                Stage::Objectives => {
                    if victory::collect_objectives(ctx) {
                        self.stage = Stage::Finished;
                    } else {
                        self.stage = Stage::Materiel;
                    }
                }
                Stage::Materiel => {
                    collect_materiel(ctx);
                    self.stage = Stage::Rally;
                }
                Stage::Rally => {
                    rally(ctx);
                    self.stage = Stage::Events { done: Vec::new() };
                }
                Stage::Events { done } => {
                    let next = ctx
                        .state
                        .turn_order()
                        .into_iter()
                        .find(|seat| !done.contains(seat));
                    match next {
                        Some(seat) => {
                            let mut done = std::mem::take(done);
                            done.push(seat);
                            self.stage = Stage::Event { done };
                            return Flow::Push(Frame::EventStep(EventStepFrame::new(seat)));
                        }
                        None => self.stage = Stage::EndOfRound,
                    }
                }
                Stage::Event { .. } => unreachable!("an event step is on top while it resolves"),
                Stage::EndOfRound => {
                    self.stage = Stage::CapacityChecked;
                    return Flow::Push(Frame::Capacity(CapacityFrame::after_order()));
                }
                Stage::CapacityChecked => {
                    ctx.state.modifiers.expire(Duration::Round);
                    ctx.state.triggers.expire(Duration::Round);
                    ctx.state.moved_storms.clear();
                    for player in &mut ctx.state.players {
                        player.used_upgrades.clear();
                    }
                    let round = ctx.state.round.round();
                    ctx.emit(EventKind::RoundEnded { round });
                    let end = ctx.state.round.end_round();
                    let first = ctx.state.round.first_player();
                    ctx.emit(EventKind::FirstPlayerPassed { seat: first });
                    if end == RoundEnd::GameOver {
                        victory::after_last_round(ctx);
                    }
                    self.stage = Stage::Finished;
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            }
        }
    }

    fn resume(&mut self, ctx: &mut Ctx<'_>, _result: FrameResult) {
        if let Stage::Event { done } = &mut self.stage {
            let done = std::mem::take(done);
            victory::after_event(ctx);
            self.stage = Stage::Events { done };
        }
    }
}
