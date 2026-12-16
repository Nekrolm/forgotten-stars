//! Фаза планирования: игроки по очереди кладут по одному приказу, пока каждый не положит четыре.

use serde::{Deserialize, Serialize};

use crate::board::SystemId;
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::engine::frame::{Ctx, Flow, FrameResult, Step};
use crate::event::EventKind;
use crate::orders::{OrderKind, OrderToken};
use crate::player::Seat;
use crate::round::ORDERS_PER_ROUND;
use crate::state::GameState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PlanningFrame {
    /// Очередь ходов: порядок хода, повторённый четыре раза.
    queue: Vec<Seat>,
    next: usize,
    /// Окно замыслов конца фазы уже открывалось.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    window: bool,
}

impl PlanningFrame {
    pub fn new(state: &GameState) -> Self {
        let order = state.turn_order();
        let queue = (0..ORDERS_PER_ROUND)
            .flat_map(|_| order.iter().copied())
            .collect();
        Self {
            queue,
            next: 0,
            window: false,
        }
    }

    fn current(&self) -> Option<Seat> {
        self.queue.get(self.next).copied()
    }
}

/// Системы, куда игрок может положить приказ: где есть его отряд или постройка
/// и соседние с такими.
pub fn order_systems(state: &GameState, seat: Seat) -> Vec<SystemId> {
    let board = state.board();
    board
        .systems()
        .iter()
        .map(|system| system.id)
        .filter(|&system| {
            state.is_present_in_system(seat, system)
                || board
                    .adjacent_systems(system)
                    .into_iter()
                    .any(|neighbour| state.is_present_in_system(seat, neighbour))
        })
        .collect()
}

fn options(state: &GameState, seat: Seat) -> Vec<Command> {
    let hand = &state.player(seat).orders_in_hand;
    let kinds: Vec<OrderKind> = OrderKind::ALL
        .into_iter()
        .filter(|kind| hand.get(kind).copied().unwrap_or(0) > 0)
        .collect();
    order_systems(state, seat)
        .into_iter()
        .flat_map(|system| {
            kinds
                .iter()
                .map(move |&kind| Command::PlaceOrder { system, kind })
        })
        .collect()
}

impl Step for PlanningFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        while let Some(seat) = self.current() {
            if !options(ctx.state, seat).is_empty() {
                return Flow::Await;
            }
            // Положить приказ некуда или нечего: такой игрок пропускает ход.
            self.next += 1;
        }
        if !self.window {
            self.window = true;
            if let Some(frame) = crate::abilities::planning_window(ctx) {
                return Flow::Push(frame);
            }
        }
        Flow::Done(FrameResult::Finished)
    }

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let Some(seat) = self.current() else {
            return Vec::new();
        };
        let remaining = self.queue[self.next..]
            .iter()
            .filter(|&&s| s == seat)
            .count();
        vec![DecisionRequest {
            seat,
            kind: DecisionKind::PlaceOrder {
                remaining: u8::try_from(remaining).expect("four orders"),
            },
            options: options(state, seat),
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        let Command::PlaceOrder { system, kind } = command else {
            unreachable!("planning accepts only order placement");
        };
        let hand = ctx
            .state
            .player_mut(seat)
            .orders_in_hand
            .get_mut(&kind)
            .expect("option exists only with a token in hand");
        *hand -= 1;
        ctx.state
            .orders
            .place(system, OrderToken { owner: seat, kind });
        ctx.emit(EventKind::OrderPlaced { seat, system });
        ctx.emit_private(seat, EventKind::OwnOrderPlaced { system, kind });
        self.next += 1;
    }
}
