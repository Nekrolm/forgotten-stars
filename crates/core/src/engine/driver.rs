//! Цикл автомата: продвигает стек шагов, пока не понадобится решение игрока.

use super::frame::{Ctx, Flow, FrameResult, Step};
use crate::abilities;
use crate::content::Content;
use crate::event::Event;
use crate::state::GameState;

/// Предохранитель от бесконечного цикла в правилах: столько шагов без решения игрока
/// не бывает даже в самом длинном раунде.
const STEP_LIMIT: u32 = 100_000;

pub(crate) fn drive(content: &Content, state: &mut GameState, events: &mut Vec<Event>) {
    let mut steps = 0;
    while !state.finished {
        steps += 1;
        assert!(steps < STEP_LIMIT, "the rules engine does not converge");

        // Сработавшие триггеры разыгрываются раньше, чем продолжится текущий шаг.
        if let Some(reaction) = state.reactions.pop_front() {
            let mut ctx = Ctx::new(content, state, events);
            if let Some(frame) = abilities::reaction_frame(&mut ctx, reaction) {
                state.stack.push(frame);
            }
            continue;
        }

        let Some(mut frame) = state.stack.pop() else {
            state.finished = true;
            break;
        };
        let flow = frame.run(&mut Ctx::new(content, state, events));
        match flow {
            Flow::Await => {
                state.stack.push(frame);
                if state.reactions.is_empty() {
                    break;
                }
            }
            Flow::Push(child) => {
                state.stack.push(frame);
                state.stack.push(child);
            }
            Flow::Yield => state.stack.push(frame),
            Flow::Done(FrameResult::Reaction) => {}
            Flow::Done(result) => {
                if let Some(mut parent) = state.stack.pop() {
                    parent.resume(&mut Ctx::new(content, state, events), result);
                    state.stack.push(parent);
                }
            }
        }
    }
}
