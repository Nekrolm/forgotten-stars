//! Корневой шаг партии: раунд за раундом проводит три фазы.

use serde::{Deserialize, Serialize};

use super::operations::OperationsFrame;
use super::planning::PlanningFrame;
use super::refresh::RefreshFrame;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::EventKind;
use crate::round::Phase;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RoundFrame {
    /// Фаза, которая начнётся при следующем запуске шага. Пока фаза идёт, её шаг лежит
    /// поверх этого, и этот шаг не запускается.
    next: Phase,
}

impl RoundFrame {
    pub fn new() -> Self {
        Self {
            next: Phase::Planning,
        }
    }

    /// Корневой шаг, у которого фаза `phase` уже идёт дочерним шагом.
    #[cfg(test)]
    pub fn during(phase: Phase) -> Self {
        Self { next: phase }
    }
}

impl Step for RoundFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        if ctx.state.finished {
            return Flow::Done(FrameResult::Finished);
        }
        let phase = self.next;
        ctx.state.phase = phase;
        if phase == Phase::Planning {
            let round = ctx.state.round.round();
            ctx.emit(EventKind::RoundStarted { round });
        }
        ctx.emit(EventKind::PhaseStarted { phase });
        Flow::Push(match phase {
            Phase::Setup => unreachable!("the round never starts the setup"),
            Phase::Planning => Frame::Planning(PlanningFrame::new(ctx.state)),
            Phase::Operations => Frame::Operations(OperationsFrame::new(ctx.state)),
            Phase::Refresh => Frame::Refresh(RefreshFrame::new()),
        })
    }

    fn resume(&mut self, ctx: &mut Ctx<'_>, _result: FrameResult) {
        // Подготовка лежит над корневым шагом до первого раунда; после неё начинается
        // планирование первого раунда.
        if ctx.state.phase == Phase::Setup {
            return;
        }
        self.next = match self.next {
            Phase::Setup => Phase::Planning,
            Phase::Planning => Phase::Operations,
            Phase::Operations => Phase::Refresh,
            Phase::Refresh => Phase::Planning,
        };
    }
}
