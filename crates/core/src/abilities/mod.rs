//! Способности фракций и карт.
//!
//! Способности фракций при господстве сделаны (`dominate`), боевые карты тоже (`cards`).
//! Остальные функции этого модуля — точки входа для замыслов и улучшений приказов
//! (этап M3): правила уже обращаются к ним в нужные моменты, а пока таких карт нет, они
//! ничего не делают.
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
//! - [`combat_card`] вызывается, когда раскрыта боевая карта: шаг розыгрыша общей
//!   способности, затем способности отряда ([`CardFrame`]).

mod cards;
mod dominate;

pub(crate) use cards::CardFrame;
pub(crate) use dominate::FactionAbilityFrame;

use crate::board::SystemId;
use crate::combat::{CombatCardId, CombatWindow};
use crate::content::{CardEffect, CardTrigger, CombatCardDef};
use crate::engine::frame::{Ctx, Frame};
use crate::event::EventKind;
use crate::modifiers::Source;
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

/// Шаг реакции на событие. Триггеры пока ставят только боевые карты: реакция разыгрывает
/// часть `then` того выражения `trigger` карты, которое подписано на это событие. Карта
/// должна лежать на столе своими способностями: сброшенная карта больше не действует.
pub(crate) fn reaction_frame(ctx: &mut Ctx<'_>, reaction: Reaction) -> Option<Frame> {
    let Source::Card(id) = &reaction.source else {
        return None;
    };
    let card = CombatCardId(id.clone());
    let def = ctx.content.combat_cards().card(&card)?;
    let combat = ctx.state.combat()?;
    let role = combat.role_of(reaction.owner)?;
    let on_table = combat
        .side(role)
        .played
        .iter()
        .any(|played| played.card == card && played.abilities);
    if !on_table {
        return None;
    }
    let EventKind::UnitRouted { target, area, .. } = reaction.event else {
        return None;
    };
    if area != combat.area {
        return None;
    }
    let then = card_triggers(def)
        .find(|(on, _)| *on == CardTrigger::OpponentUnitRouted)
        .map(|(_, then)| then.clone())?;
    Some(Frame::Card(CardFrame::reaction(
        reaction.owner,
        card,
        then,
        target,
    )))
}

/// Триггеры, которые ставит карта: событие и что разыграть.
fn card_triggers(def: &CombatCardDef) -> impl Iterator<Item = (CardTrigger, &CardEffect)> {
    fn walk<'a>(effect: &'a CardEffect, found: &mut Vec<(CardTrigger, &'a CardEffect)>) {
        match effect {
            CardEffect::Trigger { on, then, .. } => found.push((*on, then)),
            CardEffect::If { then, .. }
            | CardEffect::May { then }
            | CardEffect::SpendDice { then, .. }
            | CardEffect::DestroyOwnUnit { then }
            | CardEffect::ForEachDie { each: then, .. }
            | CardEffect::SpendAnyDice { each: then, .. } => walk(then, found),
            CardEffect::Choose { options } => options.iter().for_each(|o| walk(o, found)),
            CardEffect::UnlessOpponentPays {
                reward, otherwise, ..
            } => {
                if let Some(reward) = reward {
                    walk(reward, found);
                }
                walk(otherwise, found);
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    let unit = def.unit.iter().flat_map(|unit| unit.abilities.iter());
    for effect in def.general.iter().chain(unit) {
        walk(effect, &mut found);
    }
    found.into_iter()
}

/// Шаг способностей в окне боя. Базовым боевым картам окна не нужны: подсмотреть карту
/// соперника они позволяют своим розыгрышем. Окна займут замыслы и боевые улучшения
/// этапа M3, пока всегда `None`.
pub(crate) fn combat_window(_ctx: &mut Ctx<'_>, _window: CombatWindow) -> Option<Frame> {
    None
}

/// Шаг розыгрыша раскрытой боевой карты: общая способность, затем способность отряда.
/// `None`, если способностей у карты нет.
pub(crate) fn combat_card(ctx: &mut Ctx<'_>, seat: Seat, card: &CombatCardId) -> Option<Frame> {
    let def = ctx.content.combat_card(card);
    (!def.general.is_empty() || def.unit.is_some()).then(|| Frame::Card(CardFrame::play(seat, def)))
}

/// Шаг способностей в окне орбитального удара. Улучшения приказов и замыслы появятся на
/// этапе M3, пока всегда `None`.
pub(crate) fn strike_window(_ctx: &mut Ctx<'_>, _window: StrikeWindow) -> Option<Frame> {
    None
}
