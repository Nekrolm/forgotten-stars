//! Фаза операций: игроки по очереди раскрывают и исполняют свои верхние приказы.

use serde::{Deserialize, Serialize};

use crate::board::SystemId;
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::EventKind;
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
            match self.stage {
                Stage::Resolving => unreachable!("an order step is on top while it resolves"),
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

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        if self.stage != Stage::Choose {
            return Vec::new();
        }
        // Здесь же появятся способности, которые разыгрываются вместо раскрытия приказа.
        let options = state
            .orders()
            .tops_of(self.current)
            .into_iter()
            .map(|system| Command::RevealOrder { system })
            .collect();
        vec![DecisionRequest {
            seat: self.current,
            kind: DecisionKind::RevealOrder,
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        let Command::RevealOrder { system } = command else {
            unreachable!("operations accept only order reveals");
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
        self.current = next_seat(ctx.state, self.current);
        self.stage = Stage::Choose;
    }
}

fn next_seat(state: &GameState, seat: Seat) -> Seat {
    state.round().next_after(seat).unwrap_or(seat)
}
