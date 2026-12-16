//! Фаза обновления. ЗАГЛУШКА: сделан только переход к следующему раунду.
//!
//! Полная фаза (цели и проверка победы, снабжение, восстановление дрогнувших, карты событий
//! и движение штормов, см. `docs/rules-model.md`) реализуется следующим этапом в этом модуле.
//! Сейчас шаг делает лишь то, без чего партия не может продолжаться: возвращает жетоны
//! приказов с колод событий в запас, снимает модификаторы до конца раунда, передаёт право
//! первого хода и двигает счётчик раундов. После восьмого раунда партия заканчивается без
//! определения победителя.

use serde::{Deserialize, Serialize};

use crate::engine::frame::{Ctx, Flow, FrameResult, Step};
use crate::event::EventKind;
use crate::modifiers::Duration;
use crate::round::RoundEnd;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RefreshFrame;

impl Step for RefreshFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        for player in &mut ctx.state.players {
            for kind in player.event_deck_orders.drain(..) {
                *player.orders_in_hand.entry(kind).or_default() += 1;
            }
        }
        ctx.state.modifiers.expire(Duration::Round);
        ctx.state.triggers.expire(Duration::Round);
        let round = ctx.state.round.round();
        ctx.emit(EventKind::RoundEnded { round });
        if ctx.state.round.end_round() == RoundEnd::GameOver {
            ctx.emit(EventKind::GameEnded);
            ctx.state.finished = true;
        }
        Flow::Done(FrameResult::Finished)
    }
}
