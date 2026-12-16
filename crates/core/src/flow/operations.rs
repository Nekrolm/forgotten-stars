//! Фаза операций: игроки по очереди раскрывают и исполняют свои верхние приказы.

use serde::{Deserialize, Serialize};

use crate::abilities::{self, WindowFrame};
use crate::board::SystemId;
use crate::combat;
use crate::content::{Content, EventCardId};
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::EventKind;
use crate::flow::capacity::CapacityFrame;
use crate::ops::order::OrderFrame;
use crate::orders::OrderKind;
use crate::player::Seat;
use crate::state::GameState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    /// Активный игрок выбирает, какой приказ раскрыть.
    Choose,
    /// Приказ раскрыт, его исполнение ещё не начато.
    Revealed { system: SystemId, kind: OrderKind },
    /// Приказ исполняется дочерним шагом.
    Resolving,
    /// Игрок сбрасывает замысел вместо раскрытия приказа.
    Scheme { card: EventCardId },
    /// Замысел вместо раскрытия разыгрывается дочерним шагом.
    SchemeResolving,
    /// Замысел разыгран: бои, отложенные его наступлением, и проверка вместимости, как
    /// после приказа.
    AfterScheme,
    /// Идёт проверка вместимости после замысла.
    SchemeCapacity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OperationsFrame {
    current: Seat,
    stage: Stage,
}

impl OperationsFrame {
    pub fn new(state: &GameState) -> Self {
        Self::starting_with(state.round().first_player())
    }

    pub fn starting_with(current: Seat) -> Self {
        Self {
            current,
            stage: Stage::Choose,
        }
    }
}

impl Step for OperationsFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        let mut skipped = 0;
        loop {
            match self.stage.clone() {
                Stage::Resolving | Stage::SchemeResolving | Stage::SchemeCapacity => {
                    unreachable!("a child step is on top while it resolves")
                }
                Stage::Scheme { card } => {
                    self.stage = Stage::SchemeResolving;
                    return Flow::Push(WindowFrame::instead_of_reveal(self.current, card));
                }
                Stage::AfterScheme => {
                    if let Some(frame) = combat::next_deferred(ctx.state) {
                        return Flow::Push(Frame::Combat(frame));
                    }
                    self.stage = Stage::SchemeCapacity;
                    return Flow::Push(Frame::Capacity(CapacityFrame::after_order()));
                }
                Stage::Revealed { system, kind } => {
                    self.stage = Stage::Resolving;
                    return Flow::Push(Frame::Order(OrderFrame::new(self.current, system, kind)));
                }
                Stage::Choose => {
                    if ctx.state.orders.is_empty() {
                        return Flow::Done(FrameResult::Finished);
                    }
                    if !ctx.state.orders.tops_of(self.current).is_empty() {
                        return Flow::Await;
                    }
                    // Нет приказа сверху ни одной стопки: ход пропускается,
                    // но свои приказы игрок исполнит позже.
                    ctx.emit(EventKind::TurnSkipped { seat: self.current });
                    skipped += 1;
                    assert!(
                        skipped <= ctx.state.players.len(),
                        "orders remain on the board but nobody can reveal them"
                    );
                    self.current = next_seat(ctx.state, self.current);
                }
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        if self.stage != Stage::Choose {
            return Vec::new();
        }
        // Замысел можно применить вместо раскрытия, пока есть что раскрыть.
        let mut options: Vec<Command> = state
            .orders()
            .tops_of(self.current)
            .into_iter()
            .map(|system| Command::RevealOrder { system })
            .collect();
        options.extend(abilities::instead_of_reveal_options(
            content,
            state,
            self.current,
        ));
        vec![DecisionRequest {
            seat: self.current,
            kind: DecisionKind::RevealOrder,
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        let system = match command {
            Command::RevealOrder { system } => system,
            Command::UseScheme { card } => {
                self.stage = Stage::Scheme { card };
                return;
            }
            other => unreachable!("operations got {other:?}"),
        };
        let token = ctx
            .state
            .orders
            .take_top(system)
            .expect("option exists only for an own top order");
        ctx.emit(EventKind::OrderRevealed {
            seat,
            system,
            kind: token.kind,
        });
        self.stage = Stage::Revealed {
            system,
            kind: token.kind,
        };
    }

    fn resume(&mut self, ctx: &mut Ctx<'_>, _result: FrameResult) {
        if matches!(self.stage, Stage::SchemeResolving | Stage::AfterScheme) {
            self.stage = Stage::AfterScheme;
            return;
        }
        self.current = next_seat(ctx.state, self.current);
        self.stage = Stage::Choose;
    }
}

fn next_seat(state: &GameState, seat: Seat) -> Seat {
    state.round().next_after(seat).unwrap_or(seat)
}
