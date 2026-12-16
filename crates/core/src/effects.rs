//! Разовые изменения состояния, общие для правил и способностей.
//!
//! Каждый эффект меняет состояние и объявляет событие, поэтому триггеры видят
//! одинаково и обычные правила, и действия карт.

use crate::board::AreaId;
use crate::combat::{CombatSide, Combatant};
use crate::content::FactionDef;
use crate::dice::{DicePool, DieSpec, Face};
use crate::economy::AssetKind;
use crate::engine::frame::Ctx;
use crate::event::{DestroyCause, EventKind, PlacementSource};
use crate::modifiers;
use crate::pieces::{StructureId, UnitId};
use crate::player::Seat;
use crate::state::GameState;

/// Получить жетон ресурса. Четвёртый жетон одного вида не выдаётся.
pub(crate) fn gain_asset(ctx: &mut Ctx<'_>, seat: Seat, kind: AssetKind) {
    if ctx.state.player_mut(seat).assets.gain(kind) {
        ctx.emit(EventKind::AssetGained { seat, kind });
    } else {
        ctx.emit(EventKind::AssetAtLimit { seat, kind });
    }
}

/// Потерять жетон ресурса. `false`, если такого жетона нет.
pub(crate) fn lose_asset(ctx: &mut Ctx<'_>, seat: Seat, kind: AssetKind) -> bool {
    if ctx.state.player_mut(seat).assets.spend(kind).is_err() {
        return false;
    }
    ctx.emit(EventKind::AssetLost { seat, kind });
    true
}

/// Потерять до `amount` снабжения: уходит столько, сколько есть.
pub(crate) fn lose_materiel(ctx: &mut Ctx<'_>, seat: Seat, amount: u8) {
    let materiel = &mut ctx.state.player_mut(seat).materiel;
    let lost = amount.min(materiel.amount());
    if lost == 0 {
        return;
    }
    materiel.spend(lost).expect("checked above");
    ctx.emit(EventKind::MaterielLost { seat, amount: lost });
}

/// Получить снабжение. Излишек сверх 14 сгорает.
pub(crate) fn gain_materiel(ctx: &mut Ctx<'_>, seat: Seat, amount: u8) {
    let materiel = &mut ctx.state.player_mut(seat).materiel;
    let before = materiel.amount();
    materiel.gain(amount);
    let gained = materiel.amount() - before;
    ctx.emit(EventKind::MaterielGained {
        seat,
        amount,
        gained,
    });
}

/// Потратить снабжение. Вызывающий проверяет, что его хватает.
pub(crate) fn spend_materiel(ctx: &mut Ctx<'_>, seat: Seat, amount: u8) {
    ctx.state
        .player_mut(seat)
        .materiel
        .spend(amount)
        .expect("caller checks the price");
    ctx.emit(EventKind::MaterielSpent { seat, amount });
}

/// Есть ли у игрока в запасе фигурка этого вида отряда.
pub(crate) fn figure_available(
    state: &GameState,
    faction: &FactionDef,
    seat: Seat,
    kind: &str,
) -> bool {
    faction
        .unit(kind)
        .is_some_and(|unit| state.pieces.figures_on_board(seat, kind) < usize::from(unit.figures))
}

/// Поставить бесплатный отряд из запаса: без оплаты и без проверки уровня командования,
/// но только при наличии фигурки. `None`, если фигурок не осталось.
pub(crate) fn place_free_unit(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    kind: &str,
    area: AreaId,
    source: PlacementSource,
) -> Option<UnitId> {
    let faction = ctx.faction(seat);
    if !figure_available(ctx.state, faction, seat, kind) {
        return None;
    }
    let class = faction.unit(kind).expect("checked above").class;
    let unit = ctx.state.pieces.add_unit(seat, kind, class, area);
    ctx.emit(EventKind::UnitPlaced {
        seat,
        unit,
        kind: kind.to_owned(),
        area,
        source,
    });
    Some(unit)
}

/// Заменить свой отряд бесплатным отрядом другого вида в той же области. Новый отряд
/// встаёт в строй, даже если заменённый дрогнул. Фигурку нового вида проверяет вызывающий.
pub(crate) fn replace_unit(ctx: &mut Ctx<'_>, seat: Seat, old: UnitId, with: &str) -> UnitId {
    let removed = ctx
        .state
        .pieces
        .remove_unit(old)
        .expect("only units on the board are replaced");
    let class = ctx.faction(seat).unit(with).expect("own unit kind").class;
    let unit = ctx.state.pieces.add_unit(seat, with, class, removed.area);
    ctx.emit(EventKind::UnitReplaced {
        seat,
        old,
        old_kind: removed.kind,
        unit,
        kind: with.to_owned(),
        area: removed.area,
    });
    unit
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

/// Сдвинуть шторм. Ход проверен вызывающим; сдвинутый шторм в этом раунде больше не
/// двигается.
pub(crate) fn move_storm(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    storm: crate::board::Border,
    direction: crate::storm::Direction,
) {
    let to = crate::storm::shifted(storm, direction).expect("option is a legal move");
    let board = &mut ctx.state.board;
    let removed = board.remove_storm(storm);
    let placed = board.place_storm(to);
    debug_assert!(removed && placed, "storm move was checked");
    ctx.state.moved_storms.insert(to);
    ctx.emit(EventKind::StormMoved {
        seat,
        from: storm,
        to,
        direction,
    });
}

/// Переставить отряд в другую область. Проверки пути делает вызывающий.
pub(crate) fn move_unit(ctx: &mut Ctx<'_>, unit: UnitId, to: AreaId) {
    move_unit_via(ctx, unit, to, Vec::new());
}

/// Переставить отряд, указав промежуточные области его пути (для показа в клиенте).
pub(crate) fn move_unit_via(ctx: &mut Ctx<'_>, unit: UnitId, to: AreaId, via: Vec<AreaId>) {
    let piece = ctx
        .state
        .pieces
        .unit_mut(unit)
        .expect("only units on the board move");
    let from = piece.area;
    piece.area = to;
    ctx.emit(EventKind::UnitMoved {
        unit,
        from,
        to,
        via,
    });
}

/// Уничтожить постройку. Она возвращается в общий запас, маркер контроля освобождается.
pub(crate) fn destroy_structure(ctx: &mut Ctx<'_>, structure: StructureId, cause: DestroyCause) {
    let removed = ctx
        .state
        .pieces
        .remove_structure(structure)
        .expect("only structures on the board are destroyed");
    ctx.emit(EventKind::StructureDestroyed {
        structure,
        owner: removed.owner,
        kind: removed.kind,
        area: removed.area,
        cause,
    });
}

/// Убрать жетон подкрепления из боя: он уничтожен и уходит в общий запас.
pub(crate) fn remove_reinforcement(ctx: &mut Ctx<'_>, seat: Seat, token: u8) {
    let combat = ctx
        .state
        .combat
        .as_mut()
        .expect("tokens exist only in combat");
    let role = combat
        .role_of(seat)
        .expect("owner takes part in the combat");
    let removed = combat.side_mut(role).remove_reinforcement(token);
    debug_assert!(removed, "token {token} is in the combat");
}

/// Может ли участник боя сейчас стать дрогнувшим: он ещё не дрогнул, это не бастион,
/// и способности не запрещают.
pub(crate) fn can_rout(state: &GameState, owner: Seat, target: Combatant) -> bool {
    let routed = match target {
        Combatant::Unit { unit } => state.pieces.unit(unit).is_none_or(|u| u.routed),
        Combatant::Reinforcement { token } => state
            .combat
            .as_ref()
            .and_then(|combat| {
                let role = combat.role_of(owner)?;
                combat
                    .side(role)
                    .reinforcements
                    .iter()
                    .find(|t| t.id == token)
                    .map(|t| t.routed)
            })
            .unwrap_or(true),
        Combatant::Bastion { .. } => true,
    };
    !routed && modifiers::can_be_routed(state, owner)
}

/// Привести в дрожь отряд или жетон подкрепления. `false`, если это невозможно.
pub(crate) fn rout(ctx: &mut Ctx<'_>, owner: Seat, area: AreaId, target: Combatant) -> bool {
    if !can_rout(ctx.state, owner, target) {
        return false;
    }
    match target {
        Combatant::Unit { unit } => {
            ctx.state.pieces.unit_mut(unit).expect("checked").routed = true;
        }
        Combatant::Reinforcement { token } => {
            let combat = ctx.state.combat.as_mut().expect("checked");
            let role = combat.role_of(owner).expect("checked");
            combat
                .side_mut(role)
                .reinforcement_mut(token)
                .expect("checked")
                .routed = true;
        }
        Combatant::Bastion { .. } => unreachable!("bastions never rout"),
    }
    ctx.emit(EventKind::UnitRouted {
        owner,
        target,
        area,
    });
    true
}

/// Получить боевой жетон атаки или защиты. Жетоны не ограничены, но способность может
/// запретить их получать. `false`, если жетон не получен.
pub(crate) fn gain_combat_token(ctx: &mut Ctx<'_>, seat: Seat, face: Face) -> bool {
    gain_token(ctx, seat, face, false)
}

/// Получить боевой жетон, повторяя чужое получение. Такое получение не вызывает
/// триггеров «противник получил жетон», иначе два повторителя гоняли бы жетоны по кругу.
pub(crate) fn mirror_combat_token(ctx: &mut Ctx<'_>, seat: Seat, face: Face) -> bool {
    gain_token(ctx, seat, face, true)
}

fn gain_token(ctx: &mut Ctx<'_>, seat: Seat, face: Face, mirrored: bool) -> bool {
    if face == Face::Morale || !modifiers::can_gain_combat_token(ctx.state, seat, face) {
        return false;
    }
    let Some(combat) = ctx.state.combat.as_mut() else {
        return false;
    };
    let Some(role) = combat.role_of(seat) else {
        return false;
    };
    let tokens = &mut combat.side_mut(role).tokens;
    match face {
        Face::Offence => tokens.offence = tokens.offence.saturating_add(1),
        Face::Defence => tokens.defence = tokens.defence.saturating_add(1),
        Face::Morale => unreachable!("checked above"),
    }
    ctx.emit(EventKind::CombatTokenGained {
        seat,
        face,
        mirrored,
    });
    true
}

/// Сторона боя игрока, если он участвует в идущем бою.
fn combat_side(state: &mut GameState, seat: Seat) -> Option<&mut CombatSide> {
    let combat = state.combat.as_mut()?;
    let role = combat.role_of(seat)?;
    Some(combat.side_mut(role))
}

/// Получить кубик в бою: с заданной гранью или брошенный. Девятый кубик не выдаётся.
/// `false`, если кубик не получен.
pub(crate) fn gain_die(ctx: &mut Ctx<'_>, seat: Seat, face: Option<Face>) -> bool {
    let full = combat_side(ctx.state, seat).is_none_or(|side| side.dice.is_full());
    if full {
        return false;
    }
    let rolled = face.is_none();
    let face = face.unwrap_or_else(|| roll_face(ctx.state));
    let gained = combat_side(ctx.state, seat).is_some_and(|side| side.dice.gain(face));
    if gained {
        ctx.emit(EventKind::DieGained { seat, face, rolled });
    }
    gained
}

/// Потерять или потратить до `count` кубиков с гранью: уходит столько, сколько есть.
/// Возвращает, сколько ушло.
pub(crate) fn lose_dice(ctx: &mut Ctx<'_>, seat: Seat, face: Face, count: u8, spent: bool) -> u8 {
    let removed =
        combat_side(ctx.state, seat).map_or(0, |side| side.dice.remove(face, usize::from(count)));
    let count = u8::try_from(removed).expect("at most eight dice");
    if count > 0 {
        ctx.emit(EventKind::DiceLost {
            seat,
            face,
            count,
            spent,
        });
    }
    count
}

/// Перебросить до `count` разных кубиков с гранью `face`. Возвращает, сколько переброшено.
pub(crate) fn reroll_dice(ctx: &mut Ctx<'_>, seat: Seat, face: Face, count: u8) -> u8 {
    let indices: Vec<usize> = combat_side(ctx.state, seat)
        .map(|side| {
            side.dice
                .dice()
                .iter()
                .enumerate()
                .filter(|&(_, &f)| f == face)
                .map(|(index, _)| index)
                .take(usize::from(count))
                .collect()
        })
        .unwrap_or_default();
    for &index in &indices {
        let to = roll_face(ctx.state);
        combat_side(ctx.state, seat)
            .expect("checked above")
            .dice
            .set(index, to);
        ctx.emit(EventKind::DieRerolled {
            seat,
            from: face,
            to,
        });
    }
    u8::try_from(indices.len()).expect("at most eight dice")
}

/// Перебросить все свои кубики. Возвращает, сколько переброшено.
pub(crate) fn reroll_all(ctx: &mut Ctx<'_>, seat: Seat) -> u8 {
    let faces: Vec<Face> = combat_side(ctx.state, seat)
        .map(|side| side.dice.dice().to_vec())
        .unwrap_or_default();
    for (index, &from) in faces.iter().enumerate() {
        let to = roll_face(ctx.state);
        combat_side(ctx.state, seat)
            .expect("checked above")
            .dice
            .set(index, to);
        ctx.emit(EventKind::DieRerolled { seat, from, to });
    }
    u8::try_from(faces.len()).expect("at most eight dice")
}

/// Перевернуть один кубик с грани `from` на грань `to`. `false`, если такого кубика нет.
pub(crate) fn convert_die(ctx: &mut Ctx<'_>, seat: Seat, from: Face, to: Face) -> bool {
    let converted = combat_side(ctx.state, seat).is_some_and(|side| side.dice.convert(from, to));
    if converted {
        ctx.emit(EventKind::DieConverted { seat, from, to });
    }
    converted
}

/// Потерять до `count` боевых жетонов: уходит столько, сколько есть.
pub(crate) fn lose_combat_tokens(ctx: &mut Ctx<'_>, seat: Seat, face: Face, count: u8) -> u8 {
    let Some(side) = combat_side(ctx.state, seat) else {
        return 0;
    };
    let slot = match face {
        Face::Offence => &mut side.tokens.offence,
        Face::Defence => &mut side.tokens.defence,
        Face::Morale => return 0,
    };
    let lost = count.min(*slot);
    *slot -= lost;
    if lost > 0 {
        ctx.emit(EventKind::CombatTokensLost {
            seat,
            face,
            count: lost,
        });
    }
    lost
}

/// Вернуть в строй дрогнувший отряд или жетон подкрепления в бою. `false`, если он не дрогнул.
pub(crate) fn rally(ctx: &mut Ctx<'_>, owner: Seat, area: AreaId, target: Combatant) -> bool {
    let rallied = match target {
        Combatant::Unit { unit } => match ctx.state.pieces.unit_mut(unit) {
            Some(piece) if piece.routed => {
                piece.routed = false;
                true
            }
            _ => false,
        },
        Combatant::Reinforcement { token } => combat_side(ctx.state, owner)
            .and_then(|side| side.reinforcement_mut(token))
            .is_some_and(|token| std::mem::replace(&mut token.routed, false)),
        Combatant::Bastion { .. } => false,
    };
    if rallied {
        ctx.emit(EventKind::CombatantRallied {
            owner,
            target,
            area,
        });
    }
    rallied
}

/// Уничтожить участника боя способностью: отряд уходит в запас владельца, жетон
/// подкрепления — в общий запас. Бастионы так не уничтожаются.
pub(crate) fn destroy_combatant(ctx: &mut Ctx<'_>, owner: Seat, area: AreaId, target: Combatant) {
    match target {
        Combatant::Unit { unit } => destroy_unit(ctx, unit, DestroyCause::CombatCard),
        Combatant::Reinforcement { token } => {
            remove_reinforcement(ctx, owner, token);
            ctx.emit(EventKind::ReinforcementDestroyed { owner, token, area });
        }
        Combatant::Bastion { .. } => unreachable!("cards never destroy bastions this way"),
    }
}

/// Сбросить открытую карту игрока со стола боя: она перестаёт давать значки
/// и способности и сразу замешивается в его боевую колоду. `false`, если такой карты нет.
pub(crate) fn discard_played(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    card: &crate::combat::CombatCardId,
) -> bool {
    let Some(side) = combat_side(ctx.state, seat) else {
        return false;
    };
    // Из копий на столе сбрасывается та, что ещё действует способностями, если такая есть.
    let index = side
        .played
        .iter()
        .rposition(|p| &p.card == card && p.abilities)
        .or_else(|| side.played.iter().rposition(|p| &p.card == card));
    let Some(index) = index else {
        return false;
    };
    let removed = side.played.remove(index);
    let player = ctx.state.player_mut(seat);
    player.combat_deck.push(removed.card.clone());
    let mut deck = std::mem::take(&mut ctx.state.player_mut(seat).combat_deck);
    ctx.state.rng.shuffle(&mut deck);
    ctx.state.player_mut(seat).combat_deck = deck;
    ctx.emit(EventKind::CombatCardDiscarded {
        seat,
        card: removed.card,
    });
    true
}

/// Одна грань броска: из генератора партии или, в тестах ядра, из заданных заранее.
pub(crate) fn roll_face(state: &mut GameState) -> Face {
    #[cfg(test)]
    if let Some(face) = state.dice_script.pop_front() {
        return face;
    }
    DieSpec::standard().roll(&mut state.rng)
}

/// Бросить кубики. Больше восьми не бросается.
///
/// В тестах ядра грани можно задать заранее (`GameState::dice_script`): тогда они берутся
/// по порядку, пока не кончатся. В обычной сборке такого поля нет, и кубики всегда
/// бросает генератор партии.
pub(crate) fn roll_dice(state: &mut GameState, count: usize) -> DicePool {
    let count = count.min(crate::dice::MAX_DICE);
    let mut pool = DicePool::default();
    for _ in 0..count {
        let face = roll_face(state);
        pool.gain(face);
    }
    pool
}
