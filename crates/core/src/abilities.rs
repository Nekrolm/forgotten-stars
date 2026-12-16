//! Способности фракций и карт. ЗАГЛУШКА: способностей пока нет, здесь только точки входа.
//!
//! Правила уже обращаются сюда в нужные моменты:
//!
//! - [`dominate_ability`] вызывается вторым шагом приказа господства. Способности двух
//!   стартовых фракций (замена отряда на следующий вид за снабжение; переброска отряда
//!   нулевого уровня в соседнюю систему) добавляются здесь: функция вернёт шаг розыгрыша
//!   с решениями игрока, а приказ продолжится, когда шаг завершится;
//! - [`reaction_frame`] получает каждую реакцию сработавшего триггера (`crate::triggers`)
//!   и превращает её в шаг розыгрыша. Такой шаг может запросить решение у другого игрока
//!   («заплати, или эффект сработает»): он ляжет в стек поверх текущего, а текущий
//!   продолжится после ответа;
//! - [`combat_window`] и [`strike_window`] вызываются в каждом окне боя и орбитального
//!   удара (`crate::combat::CombatWindow`, `crate::orbital::StrikeWindow`): способность
//!   вернёт шаг, а бой или удар продолжится после него;
//! - [`combat_card`] вызывается, когда раскрыта боевая карта (этап M1b): шаг розыгрыша
//!   общей способности, затем способности отряда.

use crate::board::SystemId;
use crate::combat::{CombatCardId, CombatWindow};
use crate::engine::frame::{Ctx, Frame};
use crate::orbital::StrikeWindow;
use crate::player::Seat;
use crate::triggers::Reaction;

/// Шаг способности фракции при господстве. Сейчас всегда `None`.
pub(crate) fn dominate_ability(
    _ctx: &mut Ctx<'_>,
    _seat: Seat,
    _system: SystemId,
) -> Option<Frame> {
    None
}

/// Шаг реакции на событие. Сейчас всегда `None`: ни одна способность не ставит триггеров.
pub(crate) fn reaction_frame(_ctx: &mut Ctx<'_>, _reaction: Reaction) -> Option<Frame> {
    None
}

/// Шаг способностей в окне боя. Сейчас всегда `None`: карт и замыслов ещё нет.
pub(crate) fn combat_window(_ctx: &mut Ctx<'_>, _window: CombatWindow) -> Option<Frame> {
    None
}

/// Шаг розыгрыша раскрытой боевой карты. Сейчас всегда `None`: карты появятся на этапе M1b.
pub(crate) fn combat_card(_ctx: &mut Ctx<'_>, _seat: Seat, _card: &CombatCardId) -> Option<Frame> {
    None
}

/// Шаг способностей в окне орбитального удара. Сейчас всегда `None`: улучшений приказов
/// ещё нет.
pub(crate) fn strike_window(_ctx: &mut Ctx<'_>, _window: StrikeWindow) -> Option<Frame> {
    None
}
