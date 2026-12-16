//! Способности фракций и карт.
//!
//! Способности фракций при господстве (`dominate`), боевые карты (`cards`), замыслы
//! в окнах боя, удара, наступления, операций и движения шторма (`windows`). Функции этого
//! модуля — точки входа, через которые правила спрашивают о способностях.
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
//!   способности, затем способности отряда ([`CardFrame`]);
//! - [`upgrades::offer`] вызывается в местах приказов, где правила спрашивают об
//!   улучшениях приказов (`UpgradePlace`), и возвращает шаг [`UpgradeFrame`].

mod cards;
mod dominate;
pub(crate) mod upgrades;
mod windows;

pub(crate) use cards::CardFrame;
pub(crate) use dominate::FactionAbilityFrame;
pub(crate) use upgrades::{UpgradeFrame, UpgradePlace};
pub(crate) use windows::WindowFrame;
pub(crate) use windows::{
    advance_window, discard_scheme, instead_of_reveal_options, planning_window, scheme_reactions,
    storm_window,
};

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
    if let Source::Event(_) = &reaction.source {
        return windows::routed_window(ctx, reaction.owner, &reaction.event);
    }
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
    let find = |trigger: CardTrigger| {
        card_triggers(def)
            .find(|(on, _)| *on == trigger)
            .map(|(_, then)| then.clone())
    };
    match reaction.event {
        EventKind::UnitRouted { target, area, .. } if area == combat.area => {
            let then = find(CardTrigger::OpponentUnitRouted)?;
            Some(Frame::Card(CardFrame::reaction(
                reaction.owner,
                card,
                then,
                target,
            )))
        }
        EventKind::CombatTokenGained { face, .. } => {
            let then = find(CardTrigger::OpponentGainsToken)?;
            Some(Frame::Card(CardFrame::token_reaction(
                reaction.owner,
                card,
                then,
                face,
            )))
        }
        _ => None,
    }
}

/// Триггеры, которые ставит карта: событие и что разыграть.
fn card_triggers(def: &CombatCardDef) -> impl Iterator<Item = (CardTrigger, &CardEffect)> {
    fn walk<'a>(effect: &'a CardEffect, found: &mut Vec<(CardTrigger, &'a CardEffect)>) {
        match effect {
            CardEffect::Trigger { on, then, .. } => found.push((*on, then)),
            CardEffect::If { then, .. }
            | CardEffect::May { then }
            | CardEffect::SpendDice { then, .. }
            | CardEffect::DestroyOwnUnit { then, .. }
            | CardEffect::RoutOwnUnit { then }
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

/// Шаг способностей в окне боя: замыслы участников. Боевым картам окна не нужны: всё
/// разыгрывается при раскрытии.
pub(crate) fn combat_window(ctx: &mut Ctx<'_>, window: CombatWindow) -> Option<Frame> {
    windows::combat(ctx, window)
}

/// Шаг розыгрыша раскрытой боевой карты: общая способность, затем способность отряда.
/// `None`, если способностей у карты нет.
pub(crate) fn combat_card(ctx: &mut Ctx<'_>, seat: Seat, card: &CombatCardId) -> Option<Frame> {
    let def = ctx.content.combat_card(card);
    (!def.general.is_empty() || def.unit.is_some()).then(|| Frame::Card(CardFrame::play(seat, def)))
}

/// Шаг способностей в окне орбитального удара: замысел бьющего.
pub(crate) fn strike_window(ctx: &mut Ctx<'_>, window: StrikeWindow) -> Option<Frame> {
    windows::strike(ctx, window)
}
