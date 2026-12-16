//! Способности фракций и карт.
//!
//! Способности фракций при господстве сделаны (`dominate`). Остальные функции этого модуля —
//! точки входа для боевых карт (этап M1b), замыслов и улучшений приказов (этап M3): правила
//! уже обращаются к ним в нужные моменты, а пока таких карт нет, они ничего не делают.
//! Способности тактик фазы обновления разыгрывает шаг события (`flow::events`).
//!
//! - [`dominate_ability`] вызывается вторым шагом приказа господства и возвращает шаг
//!   розыгрыша способности фракции; приказ продолжится, когда шаг завершится;
//! - [`reaction_frame`] получает каждую реакцию сработавшего триггера (`crate::triggers`)
//!   и превращает её в шаг розыгрыша. Такой шаг может запросить решение у другого игрока
//!   («заплати, или эффект сработает»): он ляжет в стек поверх текущего, а текущий
//!   продолжится после ответа;
//! - [`combat_window`] и [`strike_window`] вызываются в каждом окне боя и орбитального
//!   удара (`crate::combat::CombatWindow`, `crate::orbital::StrikeWindow`): способность
//!   вернёт шаг, а бой или удар продолжится после него;
//! - [`combat_card`] вызывается, когда раскрыта боевая карта (этап M1b): шаг розыгрыша
//!   общей способности, затем способности отряда.

mod dominate;

pub(crate) use dominate::FactionAbilityFrame;

use crate::board::SystemId;
use crate::combat::{CombatCardId, CombatWindow};
use crate::engine::frame::{Ctx, Frame};
use crate::orbital::StrikeWindow;
use crate::player::Seat;
use crate::triggers::Reaction;

/// Шаг способности фракции при господстве. `None`, если у фракции её нет.
pub(crate) fn dominate_ability(ctx: &mut Ctx<'_>, seat: Seat, system: SystemId) -> Option<Frame> {
    ctx.faction(seat)
        .dominate
        .as_ref()
        .map(|_| Frame::FactionAbility(FactionAbilityFrame::new(seat, system)))
}

/// Шаг реакции на событие. Пока ни одна способность не ставит триггеров (этапы M1b и M3), поэтому всегда `None`.
pub(crate) fn reaction_frame(_ctx: &mut Ctx<'_>, _reaction: Reaction) -> Option<Frame> {
    None
}

/// Шаг способностей в окне боя. Боевые карты и замыслы появятся на этапах M1b и M3, пока всегда `None`.
pub(crate) fn combat_window(_ctx: &mut Ctx<'_>, _window: CombatWindow) -> Option<Frame> {
    None
}

/// Шаг розыгрыша раскрытой боевой карты. Карты появятся на этапе M1b, пока всегда `None`.
pub(crate) fn combat_card(_ctx: &mut Ctx<'_>, _seat: Seat, _card: &CombatCardId) -> Option<Frame> {
    None
}

/// Шаг способностей в окне орбитального удара. Улучшения приказов и замыслы появятся на
/// этапе M3, пока всегда `None`.
pub(crate) fn strike_window(_ctx: &mut Ctx<'_>, _window: StrikeWindow) -> Option<Frame> {
    None
}
