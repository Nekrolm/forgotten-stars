//! Разовые изменения состояния, общие для правил и способностей.
//!
//! Каждый эффект меняет состояние и объявляет событие, поэтому триггеры видят
//! одинаково и обычные правила, и действия карт.

use crate::board::AreaId;
use crate::economy::AssetKind;
use crate::engine::frame::Ctx;
use crate::event::{DestroyCause, EventKind};
use crate::pieces::UnitId;
use crate::player::Seat;

/// Получить жетон ресурса. Четвёртый жетон одного вида не выдаётся.
pub(crate) fn gain_asset(ctx: &mut Ctx<'_>, seat: Seat, kind: AssetKind) {
    if ctx.state.player_mut(seat).assets.gain(kind) {
        ctx.emit(EventKind::AssetGained { seat, kind });
    } else {
        ctx.emit(EventKind::AssetAtLimit { seat, kind });
    }
}

/// Уничтожить отряд. Фигурка возвращается в запас владельца и может быть куплена снова.
pub(crate) fn destroy_unit(ctx: &mut Ctx<'_>, unit: UnitId, cause: DestroyCause) {
    let removed = ctx
        .state
        .pieces
        .remove_unit(unit)
        .expect("only units on the board are destroyed");
    ctx.emit(EventKind::UnitDestroyed {
        unit,
        owner: removed.owner,
        kind: removed.kind,
        area: removed.area,
        cause,
    });
}

/// Переставить отряд в другую область. Проверки пути делает вызывающий.
pub(crate) fn move_unit(ctx: &mut Ctx<'_>, unit: UnitId, to: AreaId) {
    let piece = ctx
        .state
        .pieces
        .unit_mut(unit)
        .expect("only units on the board move");
    let from = piece.area;
    piece.area = to;
    ctx.emit(EventKind::UnitMoved { unit, from, to });
}
