//! Приказ стратегии.
//!
//! По правилам игрок с отрядом или постройкой в активной системе может купить до одного
//! боевого улучшения и до одного улучшения приказа, после чего жетон уходит на колоду
//! событий (это делает `ops::order`). Улучшений в стартовом наборе пока нет (этап M3,
//! см. `docs/roadmap.md`), поэтому покупка не предлагается.

use crate::board::SystemId;
use crate::engine::frame::{Ctx, Frame};
use crate::player::Seat;

/// Может ли игрок покупать улучшения этим приказом.
pub(crate) fn may_purchase_upgrades(ctx: &Ctx<'_>, seat: Seat, system: SystemId) -> bool {
    ctx.state.is_present_in_system(seat, system)
}

/// Шаг покупки улучшений. ЗАГЛУШКА: улучшений ещё нет, поэтому всегда `None`. Когда они
/// появятся, здесь будет шаг с решением «что купить» для игроков, которым покупка доступна.
pub(crate) fn purchase_frame(ctx: &Ctx<'_>, seat: Seat, system: SystemId) -> Option<Frame> {
    if !may_purchase_upgrades(ctx, seat, system) {
        return None;
    }
    None
}
