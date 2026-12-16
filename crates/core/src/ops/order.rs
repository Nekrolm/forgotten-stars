//! Исполнение раскрытого приказа: исполнить или отложить, затем общие шаги после приказа.

use serde::{Deserialize, Serialize};

use super::advance::AdvanceFrame;
use super::deploy::DeployFrame;
use super::dominate::DominateFrame;
use super::strategize::{self, ShopFrame};
use crate::abilities::{UpgradePlace, upgrades};
use crate::board::SystemId;
use crate::combat;
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::EventKind;
use crate::flow::capacity::CapacityFrame;
use crate::modifiers::{self, Duration};
use crate::orders::OrderKind;
use crate::player::Seat;
use crate::state::GameState;
use crate::victory;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    /// Исполнить приказ или положить жетон на колоду событий.
    Decide,
    /// Приказ исполняется: улучшения, которые срабатывают при раскрытии.
    Prepare,
    Execute,
    /// Приказ исполнен: разыграть бои, отложенные до конца действия.
    DeferredCombats,
    /// Приказ исполнен: вернуть жетон и снять модификаторы на время приказа.
    Executed,
    /// Улучшения, которые срабатывают после приказа.
    AfterOrder,
    /// Проверка вместимости.
    Capacity,
    /// Проверка вместимости завершена.
    CapacityChecked,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OrderFrame {
    seat: Seat,
    system: SystemId,
    /// Вид, напечатанный на жетоне.
    kind: OrderKind,
    stage: Stage,
}

impl OrderFrame {
    pub fn new(seat: Seat, system: SystemId, kind: OrderKind) -> Self {
        Self {
            seat,
            system,
            kind,
            stage: Stage::Decide,
        }
    }
}

impl OrderFrame {
    /// Владелец и вид жетона, если жетон сейчас в руках у шага: снят со стопки и ещё не
    /// вернулся ни в запас, ни на колоду событий. Нужно проверке инвариантов.
    pub(crate) fn held_token(&self) -> Option<(Seat, OrderKind)> {
        matches!(
            self.stage,
            Stage::Decide
                | Stage::Prepare
                | Stage::Execute
                | Stage::DeferredCombats
                | Stage::Executed
        )
        .then_some((self.seat, self.kind))
    }
}

impl Step for OrderFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        let (seat, system) = (self.seat, self.system);
        loop {
            match self.stage {
                Stage::Decide => {
                    ctx.state.active_order = Some((seat, system, self.kind));
                    if self.kind.may_be_deferred() {
                        return Flow::Await;
                    }
                    self.stage = Stage::Prepare;
                }
                Stage::Prepare => {
                    self.stage = Stage::Execute;
                    let place = UpgradePlace::Execute;
                    if let Some(frame) = upgrades::offer(ctx, seat, system, place) {
                        return Flow::Push(frame);
                    }
                }
                Stage::Execute => {
                    // Следующая стадия выставляется до того, как дочерний шаг ляжет в стек:
                    // когда он завершится, этот шаг продолжится с неё.
                    self.stage = Stage::DeferredCombats;
                    let resolved = modifiers::resolved_order_kind(ctx.state, seat, self.kind);
                    match resolved {
                        OrderKind::Deploy => {
                            return Flow::Push(Frame::Deploy(DeployFrame::new(seat, system)));
                        }
                        OrderKind::Dominate => {
                            return Flow::Push(Frame::Dominate(DominateFrame::new(seat, system)));
                        }
                        OrderKind::Advance => {
                            return Flow::Push(Frame::Advance(AdvanceFrame::new(seat, system)));
                        }
                        OrderKind::Strategize => {
                            if strategize::may_purchase_upgrades(ctx.state, seat, system) {
                                return Flow::Push(Frame::Shop(ShopFrame::strategize(
                                    seat, system,
                                )));
                            }
                        }
                    }
                }
                Stage::DeferredCombats => match combat::next_deferred(ctx.state) {
                    Some(frame) => return Flow::Push(Frame::Combat(frame)),
                    None => self.stage = Stage::Executed,
                },
                Stage::Executed => {
                    // Жетон стратегии всегда уходит на колоду событий, остальные в запас.
                    let to_event_deck = self.kind == OrderKind::Strategize;
                    let player = ctx.state.player_mut(seat);
                    if to_event_deck {
                        player.event_deck_orders.push(self.kind);
                    } else {
                        *player.orders_in_hand.entry(self.kind).or_default() += 1;
                    }
                    ctx.emit(EventKind::OrderResolved {
                        seat,
                        system,
                        kind: self.kind,
                        to_event_deck,
                    });
                    ctx.state.modifiers.expire(Duration::Order);
                    ctx.state.triggers.expire(Duration::Order);
                    self.stage = Stage::AfterOrder;
                }
                Stage::AfterOrder => {
                    self.stage = Stage::Capacity;
                    let place = UpgradePlace::AfterOrder;
                    if let Some(frame) = upgrades::offer(ctx, seat, system, place) {
                        return Flow::Push(frame);
                    }
                }
                Stage::Capacity => {
                    self.stage = Stage::CapacityChecked;
                    return Flow::Push(Frame::Capacity(CapacityFrame::after_order()));
                }
                Stage::CapacityChecked => {
                    victory::after_order(ctx);
                    self.stage = Stage::Finished;
                }
                Stage::Finished => {
                    ctx.state.active_order = None;
                    return Flow::Done(FrameResult::Finished);
                }
            }
        }
    }

    fn requests(&self, _content: &Content, _state: &GameState) -> Vec<DecisionRequest> {
        if self.stage != Stage::Decide {
            return Vec::new();
        }
        vec![DecisionRequest {
            seat: self.seat,
            kind: DecisionKind::ExecuteOrDefer {
                system: self.system,
                kind: self.kind,
            },
            options: vec![Command::Execute, Command::Defer],
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match command {
            Command::Execute => self.stage = Stage::Prepare,
            Command::Defer => {
                // Отложенный приказ не исполняется, и улучшения приказов не применяются.
                ctx.state.player_mut(seat).event_deck_orders.push(self.kind);
                ctx.emit(EventKind::OrderDeferred {
                    seat,
                    system: self.system,
                    kind: self.kind,
                });
                self.stage = Stage::Finished;
            }
            other => unreachable!("unexpected answer to execute-or-defer: {other:?}"),
        }
    }
}
