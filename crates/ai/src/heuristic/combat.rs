//! Бой: оценка исхода и решения бота в бою.
//!
//! Оценка исхода — небольшой розыгрыш Монте-Карло на генераторе бота: кубики бросаются
//! заново, карты берутся случайно из открытого состава колоды (свою руку бот видит, чужую
//! нет), урон распределяется жадно, победителя решает боевой дух. Розыгрыш упрощён
//! (способности карт не разыгрываются, подкрепления вводятся сразу), но правила
//! распределения урона и сравнения духа те же. Сколько розыгрышей делать, задаёт уровень
//! сложности.

use stars_core::board::AreaId;
use stars_core::combat::CombatCardId;
use stars_core::combat::{Combatant, Icons};
use stars_core::content::{CardEffect, Payment};
use stars_core::dice::Face;
use stars_core::pieces::{StructureKind, Unit, UnitClass};
use stars_core::player::Seat;
use stars_core::rng::Rng;
use stars_core::view::{CombatSideView, CombatView};
use stars_core::{Command, DecisionKind, DecisionRequest};

use super::Ctx;
use super::know::{Know, unit_def_value};
use super::weights::W;

/// Участник боя в розыгрыше.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fighter {
    pub strength: u8,
    pub health: u8,
    pub morale: u8,
    /// Чего стоит потерять его.
    pub value: i32,
    pub routed: bool,
    pub bastion: bool,
}

/// Сторона боя для розыгрыша.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SideSpec {
    pub fighters: Vec<Fighter>,
    /// Уже брошенные кубики; `None` — бросить по силе.
    pub dice: Option<Vec<Face>>,
    /// Значки карт, из которых берутся карты следующих раундов.
    pub cards: Vec<Icons>,
    /// Значки уже открытых карт.
    pub played: Icons,
}

/// Итог оценки боя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estimate {
    /// Вероятность победы атакующего в тысячных.
    pub win: i32,
    /// Средние потери сторон в очках ценности.
    pub attacker_loss: i32,
    pub defender_loss: i32,
}

fn roll(rng: &mut Rng) -> Face {
    // Стандартный кубик: три грани атаки, две защиты, одна духа.
    match rng.below(6) {
        0..=2 => Face::Offence,
        3 | 4 => Face::Defence,
        _ => Face::Morale,
    }
}

fn count(dice: &[Face], face: Face) -> i32 {
    dice.iter().filter(|&&f| f == face).count() as i32
}

fn alive_standing(fighters: &[Fighter]) -> bool {
    fighters.iter().any(|f| f.bastion || !f.routed)
}

/// Жадное распределение урона: если кто-то переживает остаток урона, дрожит самый дешёвый
/// из таких (бастион урон просто поглощает), иначе гибнет самый дешёвый. Возвращает
/// ценность потерь.
pub fn absorb(fighters: &mut Vec<Fighter>, mut damage: i32) -> i32 {
    let mut lost = 0;
    while damage > 0 && !fighters.is_empty() {
        let standing = alive_standing(fighters);
        let eligible: Vec<usize> = (0..fighters.len())
            .filter(|&i| !standing || fighters[i].bastion || !fighters[i].routed)
            .collect();
        let survivor = eligible
            .iter()
            .copied()
            .filter(|&i| i32::from(fighters[i].health) > damage)
            .min_by_key(|&i| rout_cost(&fighters[i]));
        if let Some(i) = survivor {
            if !fighters[i].bastion {
                fighters[i].routed = true;
            }
            return lost;
        }
        let Some(victim) = eligible
            .iter()
            .copied()
            .min_by_key(|&i| (fighters[i].value, i32::from(fighters[i].health)))
        else {
            break;
        };
        damage -= i32::from(fighters[victim].health);
        lost += fighters[victim].value;
        fighters.remove(victim);
    }
    lost
}

fn rout_cost(fighter: &Fighter) -> i32 {
    if fighter.bastion || fighter.routed {
        0
    } else {
        i32::from(fighter.morale) * 10 + fighter.value / 4
    }
}

fn morale(fighters: &[Fighter]) -> i32 {
    fighters
        .iter()
        .filter(|f| !f.routed)
        .map(|f| i32::from(f.morale))
        .sum()
}

/// Разыграть бой `samples` раз с раунда исполнения `from_round` (1..=3).
pub fn estimate(
    attacker: &SideSpec,
    defender: &SideSpec,
    from_round: u8,
    samples: u32,
    rng: &mut Rng,
) -> Estimate {
    let samples = samples.max(1);
    let mut wins = 0;
    let mut a_loss = 0;
    let mut d_loss = 0;
    for _ in 0..samples {
        let (win, la, ld) = play_once(attacker, defender, from_round, rng);
        wins += i32::from(win);
        a_loss += la;
        d_loss += ld;
    }
    let n = samples as i32;
    Estimate {
        win: wins * 1000 / n,
        attacker_loss: a_loss / n,
        defender_loss: d_loss / n,
    }
}

fn dice_for(side: &SideSpec, rng: &mut Rng) -> Vec<Face> {
    if let Some(dice) = &side.dice {
        return dice.clone();
    }
    let strength: u32 = side
        .fighters
        .iter()
        .filter(|f| !f.routed)
        .map(|f| u32::from(f.strength))
        .sum();
    (0..strength.min(8)).map(|_| roll(rng)).collect()
}

fn draw(cards: &mut Vec<Icons>, rng: &mut Rng) -> Icons {
    if cards.is_empty() {
        return Icons::default();
    }
    let index = rng.below(u32::try_from(cards.len()).unwrap_or(u32::MAX)) as usize;
    cards.swap_remove(index)
}

fn add(a: &mut Icons, b: Icons) {
    a.offence = a.offence.saturating_add(b.offence);
    a.defence = a.defence.saturating_add(b.defence);
    a.morale = a.morale.saturating_add(b.morale);
}

fn play_once(
    attacker: &SideSpec,
    defender: &SideSpec,
    from_round: u8,
    rng: &mut Rng,
) -> (bool, i32, i32) {
    let mut att = attacker.fighters.clone();
    let mut def = defender.fighters.clone();
    if !alive_standing(&def) {
        return (true, 0, 0);
    }
    let a_dice = dice_for(attacker, rng);
    let d_dice = dice_for(defender, rng);
    let mut a_cards = attacker.cards.clone();
    let mut d_cards = defender.cards.clone();
    let mut a_icons = attacker.played;
    let mut d_icons = defender.played;
    let (mut a_lost, mut d_lost) = (0, 0);
    for _ in from_round.max(1)..=3 {
        add(&mut a_icons, draw(&mut a_cards, rng));
        add(&mut d_icons, draw(&mut d_cards, rng));
        let a_off = count(&a_dice, Face::Offence) + i32::from(a_icons.offence);
        let a_def = count(&a_dice, Face::Defence) + i32::from(a_icons.defence);
        let d_off = count(&d_dice, Face::Offence) + i32::from(d_icons.offence);
        let d_def = count(&d_dice, Face::Defence) + i32::from(d_icons.defence);
        a_lost += absorb(&mut att, d_off - a_def);
        d_lost += absorb(&mut def, a_off - d_def);
        let (a_alive, d_alive) = (!att.is_empty(), !def.is_empty());
        if a_alive != d_alive {
            return (a_alive, a_lost, d_lost);
        }
        if !a_alive {
            break;
        }
    }
    let a_morale = count(&a_dice, Face::Morale) + i32::from(a_icons.morale) + morale(&att);
    let d_morale = count(&d_dice, Face::Morale) + i32::from(d_icons.morale) + morale(&def);
    (a_morale > d_morale, a_lost, d_lost)
}

/// Значки карт колоды игрока по открытому составу.
pub fn deck_icons(know: &Know<'_>, seat: Seat) -> Vec<Icons> {
    let mut icons = Vec::new();
    for count in &know.player(seat).combat_cards {
        if let Some(card) = know.content.combat_cards().card(&count.card) {
            for _ in 0..count.count {
                icons.push(card.icons);
            }
        }
    }
    icons
}

/// Отряд как участник боя.
pub fn fighter(know: &Know<'_>, unit: &Unit) -> Fighter {
    match know.unit_def(unit) {
        Some(def) => Fighter {
            strength: def.strength,
            health: def.health,
            morale: def.morale,
            value: unit_def_value(def),
            routed: unit.routed,
            bastion: false,
        },
        None => Fighter {
            strength: 1,
            health: 2,
            morale: 1,
            value: W.unit_cost * 2,
            routed: unit.routed,
            bastion: false,
        },
    }
}

/// Жетон подкрепления как участник боя: отряд нулевого уровня этого класса без кубиков.
pub fn token_fighter(know: &Know<'_>, seat: Seat, class: UnitClass, routed: bool) -> Fighter {
    let def = know
        .faction(seat)
        .units
        .iter()
        .find(|u| u.level == 0 && u.class == class);
    Fighter {
        strength: 0,
        health: def.map_or(2, |d| d.health),
        morale: def.map_or(1, |d| d.morale),
        value: W.asset_token,
        routed,
        bastion: false,
    }
}

pub fn bastion_fighter(know: &Know<'_>, seat: Seat) -> Fighter {
    let b = &know.faction(seat).bastion;
    Fighter {
        strength: b.strength,
        health: b.health,
        morale: b.morale,
        value: W.bastion_held + 20,
        routed: false,
        bastion: true,
    }
}

/// Сторона защитника в области до боя: отряды нужного класса, бастион, подкрепления,
/// которые он, вероятно, введёт.
pub fn defenders(know: &Know<'_>, seat: Seat, area: AreaId) -> SideSpec {
    let world = know.is_world(area);
    let class = if world {
        UnitClass::Ground
    } else {
        UnitClass::Ship
    };
    let mut fighters: Vec<Fighter> = know
        .units_of_in(seat, area)
        .filter(|u| u.class == class)
        .map(|u| fighter(know, u))
        .collect();
    let units = fighters.len();
    if world
        && know
            .structures_in(area)
            .any(|s| s.owner == seat && s.kind == StructureKind::Bastion)
    {
        fighters.push(bastion_fighter(know, seat));
    }
    let tokens = usize::from(
        know.player(seat)
            .assets
            .count(stars_core::economy::AssetKind::Reinforcement),
    )
    .min(units);
    for _ in 0..tokens {
        fighters.push(token_fighter(know, seat, class, false));
    }
    SideSpec {
        fighters,
        dice: None,
        cards: deck_icons(know, seat),
        played: Icons::default(),
    }
}

/// Сторона атакующего из выбранных отрядов. Подкрепления атакующего учитываются так же.
pub fn attackers(know: &Know<'_>, seat: Seat, units: &[&Unit], world: bool) -> SideSpec {
    let mut fighters: Vec<Fighter> = units.iter().map(|u| fighter(know, u)).collect();
    let class = if world {
        UnitClass::Ground
    } else {
        UnitClass::Ship
    };
    let tokens = usize::from(
        know.player(seat)
            .assets
            .count(stars_core::economy::AssetKind::Reinforcement),
    )
    .min(fighters.len());
    for _ in 0..tokens {
        fighters.push(token_fighter(know, seat, class, false));
    }
    SideSpec {
        fighters,
        dice: None,
        cards: deck_icons(know, seat),
        played: Icons::default(),
    }
}

/// Сторона идущего боя по виду партии. Своя рука известна, чужая — только состав колоды.
fn side_in_combat(know: &Know<'_>, combat: &CombatView, side: &CombatSideView) -> SideSpec {
    let class = if combat.on_world {
        UnitClass::Ground
    } else {
        UnitClass::Ship
    };
    let mut fighters: Vec<Fighter> = know
        .units_of_in(side.seat, combat.area)
        .filter(|u| u.class == class)
        .map(|u| fighter(know, u))
        .collect();
    for token in &side.reinforcements {
        fighters.push(token_fighter(know, side.seat, class, token.routed));
    }
    if combat.on_world
        && know
            .structures_in(combat.area)
            .any(|s| s.owner == side.seat && s.kind == StructureKind::Bastion)
    {
        fighters.push(bastion_fighter(know, side.seat));
    }
    let cards = match &side.hand {
        Some(hand) => hand
            .iter()
            .filter_map(|id| know.content.combat_cards().card(id))
            .map(|c| c.icons)
            .collect(),
        None => deck_icons(know, side.seat),
    };
    let mut played = side.borrowed;
    for card in &side.played {
        add(&mut played, card.icons);
    }
    SideSpec {
        fighters,
        dice: (combat.round > 0 || !side.dice.is_empty()).then(|| side.dice.clone()),
        cards,
        played,
    }
}

/// Оценка идущего боя с точки зрения бота: вероятность своей победы в тысячных.
pub fn my_win_now(ctx: &mut Ctx<'_>, extra_own: &[Fighter], own_card: Option<Icons>) -> i32 {
    let know = &ctx.know;
    let Some(combat) = know.view.combat.as_ref() else {
        return 500;
    };
    let mut att = side_in_combat(know, combat, &combat.attacker);
    let mut def = side_in_combat(know, combat, &combat.defender);
    let attacking = combat.attacker.seat == know.me;
    let (mine, _) = if attacking {
        (&mut att, &mut def)
    } else {
        (&mut def, &mut att)
    };
    mine.fighters.extend_from_slice(extra_own);
    let mut from = combat.round.max(1);
    if let Some(card) = own_card {
        add(&mut mine.played, card);
        // Карта этого раунда уже выбрана: из колоды соперника тоже уходит одна.
        let opponent = if attacking { &mut def } else { &mut att };
        let icons = draw(&mut opponent.cards, &mut ctx.rng);
        add(&mut opponent.played, icons);
        from = from.saturating_add(1);
    }
    let samples = ctx.params.samples;
    let estimate = if from > 3 {
        // Карт больше не будет: только итог.
        estimate(&att, &def, 4, 1, &mut ctx.rng)
    } else {
        estimate(&att, &def, from, samples, &mut ctx.rng)
    };
    if attacking {
        estimate.win
    } else {
        1000 - estimate.win
    }
}

/// Сколько стоит выиграть идущий бой.
fn combat_stake(know: &Know<'_>) -> i32 {
    let Some(combat) = know.view.combat.as_ref() else {
        return 0;
    };
    let opponent = if combat.attacker.seat == know.me {
        combat.defender.seat
    } else {
        combat.attacker.seat
    };
    know.area_value(combat.area, know.me) + know.area_value(combat.area, opponent) / 2 + 60
}

/// Сколько жетонов подкрепления ввести.
pub fn reinforcements(ctx: &mut Ctx<'_>, request: &DecisionRequest, max: u8) -> Command {
    let Some(combat) = ctx.know.view.combat.as_ref() else {
        return Command::Reinforce { count: 0 };
    };
    let class = if combat.on_world {
        UnitClass::Ground
    } else {
        UnitClass::Ship
    };
    let stake = combat_stake(&ctx.know);
    let mut best = (i32::MIN, 0u8);
    for count in 0..=max {
        let command = Command::Reinforce { count };
        if !request.options.contains(&command) {
            continue;
        }
        let extra: Vec<Fighter> = (0..count)
            .map(|_| token_fighter(&ctx.know, ctx.know.me, class, false))
            .collect();
        let win = my_win_now(ctx, &extra, None);
        let score = win * stake / 1000 - i32::from(count) * W.asset_token * 2 + ctx.noise();
        if score > best.0 {
            best = (score, count);
        }
    }
    Command::Reinforce { count: best.1 }
}

/// Значки карты по данным.
fn icons_of(ctx: &Ctx<'_>, card: &CombatCardId) -> Icons {
    ctx.know
        .content
        .combat_cards()
        .card(card)
        .map(|c| c.icons)
        .unwrap_or_default()
}

/// Есть ли в бою свой недрогнувший отряд одного из видов (или свой бастион).
fn requirement_met(know: &Know<'_>, requires: &[String]) -> bool {
    let Some(combat) = know.view.combat.as_ref() else {
        return false;
    };
    requires.iter().any(|kind| {
        if kind == stars_core::content::BASTION_REQUISITE {
            return know.has_structure_kind(know.me, combat.area, StructureKind::Bastion);
        }
        know.units_of_in(know.me, combat.area)
            .any(|u| !u.routed && &u.kind == kind)
            || know
                .unit_def_of(know.me, kind)
                .is_some_and(|d| d.level == 0)
                && my_side(know).is_some_and(|side| side.reinforcements.iter().any(|t| !t.routed))
    })
}

fn my_side<'v>(know: &'v Know<'_>) -> Option<&'v CombatSideView> {
    let combat = know.view.combat.as_ref()?;
    if combat.attacker.seat == know.me {
        Some(&combat.attacker)
    } else if combat.defender.seat == know.me {
        Some(&combat.defender)
    } else {
        None
    }
}

fn opponent_side<'v>(know: &'v Know<'_>) -> Option<&'v CombatSideView> {
    let combat = know.view.combat.as_ref()?;
    if combat.attacker.seat == know.me {
        Some(&combat.defender)
    } else {
        Some(&combat.attacker)
    }
}

/// Примерная ценность выражения способности для разыгрывающего, в очках значков.
pub fn effect_value(effect: &CardEffect) -> i32 {
    use CardEffect as E;
    match effect {
        E::GainDice { count, .. } => 8 * i32::from(*count),
        E::GainTokens { count, .. } => 10 * i32::from(*count),
        E::GainTokensPerUnit { .. } => 15,
        E::LoseDice { count, .. } => 8 * i32::from(*count),
        E::LoseTokens { count, .. } => 7 * i32::from(*count),
        E::SpendDice { count, then, .. } => effect_value(then) - 6 * i32::from(*count),
        E::ConvertDice { up_to, .. } => 4 * i32::from(*up_to),
        E::RerollDice { count, .. } => 3 * i32::from(*count),
        E::RerollAllDice { .. } | E::RerollPerUnit { .. } | E::RerollOpponentDie => 5,
        E::OpponentLosesDie => 8,
        E::DrawCards { count } => 3 * i32::from(*count),
        E::PlayForIcons => 12,
        E::OpponentDiscardsRandom | E::DiscardOpponentPlayed | E::OpponentDiscardsPlayed => 10,
        E::BorrowOpponentIcons => 10,
        E::ForbidOpponentTokens { .. } => 6,
        E::MirrorToken => 6,
        E::PlaceReinforcement => 12,
        E::RoutOwnUnit { then } => effect_value(then) - 10,
        E::PreventDamage { .. } => 25,
        E::MoveOut { .. } | E::OpponentMayRetreat | E::RetreatUnit => 4,
        E::DestroyUnlessLevelDice => 15,
        E::Ransom { .. } => 10,
        E::Rally => 9,
        E::RallyAll => 14,
        E::PeekCard => 4,
        E::PlaceUnit { .. } => 18,
        E::OpponentRoutsUnit => 10,
        E::DestroyRoutedUnit => 15,
        E::Trigger { then, .. } => effect_value(then) / 2,
        E::If { then, .. } => effect_value(then) / 2,
        E::Choose { options } => options.iter().map(effect_value).max().unwrap_or(0),
        E::May { then } => effect_value(then).max(0),
        E::UnlessOpponentPays { otherwise, .. } => effect_value(otherwise) * 2 / 3,
        E::ForEachDie { each, .. } => effect_value(each) * 2,
        E::SpendAnyDice { each, .. } => effect_value(each),
        E::PreventRout { .. } => 12,
        E::RepeatDamageStep => 12,
        E::BringUnit { .. } => 15,
        E::DestroyOwnUnit { then, .. } => effect_value(then) - 20,
        E::DestroyOpponentUnit { .. } => 25,
        E::OpponentDestroysUnit { .. } => 20,
        E::RoutOpponentUnits { .. } => 20,
        E::RoutOpponentUnit => 12,
        E::ReplaceUnit { .. } => 15,
    }
}

/// Ценность способностей карты в текущем бою.
fn ability_value(ctx: &Ctx<'_>, card: &CombatCardId) -> i32 {
    let Some(def) = ctx.know.content.combat_cards().card(card) else {
        return 0;
    };
    let mut value: i32 = def.general.iter().map(effect_value).sum();
    if let Some(unit) = &def.unit
        && requirement_met(&ctx.know, &unit.requires)
    {
        value += unit.abilities.iter().map(effect_value).sum::<i32>();
    }
    value
}

/// Какую карту сыграть: та, что сильнее всего поднимает вероятность победы, плюс ценность
/// способностей и немного случайности, чтобы бот не был совсем предсказуем.
pub fn choose_card(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let Command::PlayCombatCard { card } = option else {
            continue;
        };
        let icons = icons_of(ctx, card);
        let win = my_win_now(ctx, &[], Some(icons));
        let score = win
            + ability_value(ctx, card) * W.card_ability / 2
            + i32::from(icons.offence) * W.icon_offence
            + i32::from(icons.defence) * W.icon_defence
            + i32::from(icons.morale) * W.icon_morale
            + ctx.noise() * 3;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Ценность своего участника боя для распределения урона.
fn combatant_value(know: &Know<'_>, target: &Combatant) -> (i32, u8, bool) {
    match target {
        Combatant::Unit { unit } => {
            know.view
                .units
                .iter()
                .find(|u| u.id == *unit)
                .map_or((20, 2, false), |u| {
                    let f = fighter(know, u);
                    (f.value, f.health, u.routed)
                })
        }
        Combatant::Reinforcement { token } => {
            let routed = my_side(know)
                .and_then(|s| s.reinforcements.iter().find(|t| t.id == *token))
                .is_some_and(|t| t.routed);
            let class = if know.view.combat.as_ref().is_some_and(|c| !c.on_world) {
                UnitClass::Ship
            } else {
                UnitClass::Ground
            };
            let f = token_fighter(know, know.me, class, routed);
            (f.value, f.health, routed)
        }
        Combatant::Bastion { structure } => {
            let owner = know
                .view
                .structures
                .iter()
                .find(|s| s.id == *structure)
                .map_or(know.me, |s| s.owner);
            let f = bastion_fighter(know, owner);
            (f.value, f.health, false)
        }
    }
}

/// Распределение урона: бастион или отряд, переживающий остаток, принимают его целиком
/// (дрожит самый дешёвый), иначе гибнет самый дешёвый на единицу здоровья.
pub fn assign_damage(ctx: &mut Ctx<'_>, request: &DecisionRequest, damage: u8) -> Command {
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let Command::AssignDamage { target } = option else {
            continue;
        };
        let (value, health, routed) = combatant_value(&ctx.know, target);
        let bastion = matches!(target, Combatant::Bastion { .. });
        let score = if health > damage {
            // Переживёт: дрожит (бастион и дрогнувший ничего не теряют).
            if bastion || routed {
                10_000
            } else {
                5_000 - value / 4
            }
        } else {
            // Погибнет: дешевле на единицу поглощённого урона лучше.
            1_000 - value * 10 / i32::from(health.max(1))
        };
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Куда отступить: в свою область, где ценно и не страшно, с местом для отступающих.
pub fn retreat(ctx: &mut Ctx<'_>, request: &DecisionRequest, from: AreaId) -> Command {
    let know = &ctx.know;
    let moving = know.units_of_in(know.me, from).count() as i32;
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let Command::Retreat { to } = option else {
            continue;
        };
        let to = *to;
        let mut score = 0;
        if know.owners(to).contains(&know.me) {
            score += 40 + know.area_value(to, know.me) / 4;
        } else {
            score += know.area_value(to, know.me) / 3;
        }
        let room = i32::from(know.capacity(to)) - know.units_of_in(know.me, to).count() as i32;
        if room < moving {
            score -= (moving - room) * 40;
        }
        score -= know.threat(to, know.me) * 2;
        score += super::jitter(&mut ctx.rng, ctx.params.noise);
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

fn face_value(face: Face) -> i32 {
    match face {
        Face::Offence => 12,
        Face::Defence => 10,
        Face::Morale => 6,
    }
}

/// Решение внутри способности боевой карты. Бот разбирает варианты по виду команды:
/// своё — бери выгоду, чужое требование — плати меньшим, плата за отказ от чужого эффекта —
/// только если эффект дороже платы.
pub fn card_ability(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let DecisionKind::CardAbility { owner, effect, .. } = &request.kind else {
        return super::generic::choose(ctx, request);
    };
    let mine = *owner == ctx.know.me;
    let win = my_win_now(ctx, &[], None);
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let score = card_option_score(ctx, effect, mine, win, option) + ctx.noise();
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

fn payment_cost(ctx: &Ctx<'_>, command: &Command) -> i32 {
    let know = &ctx.know;
    match command {
        Command::SpendDie { face } | Command::LoseDie { face } => face_value(*face),
        Command::PayDice { dice } => dice.iter().map(|&f| face_value(f)).sum(),
        Command::RoutUnit { target } => {
            let (value, _, routed) = combatant_value(know, target);
            if routed { 0 } else { 8 + value / 8 }
        }
        Command::DestroyOwn { target } => combatant_value(know, target).0 / 2,
        Command::AllowDiscard => 12,
        _ => 0,
    }
}

fn card_option_score(
    ctx: &Ctx<'_>,
    effect: &CardEffect,
    mine: bool,
    win: i32,
    option: &Command,
) -> i32 {
    let know = &ctx.know;
    match option {
        Command::Done => {
            if mine {
                0
            } else {
                // Отказ от платы: чужой эффект срабатывает.
                let harm = match effect {
                    CardEffect::UnlessOpponentPays { otherwise, .. } => effect_value(otherwise),
                    other => effect_value(other),
                };
                -harm
            }
        }
        Command::Execute => {
            if mine {
                effect_value(effect).max(1)
            } else {
                -5
            }
        }
        Command::ChooseAlternative { index } => match effect {
            CardEffect::Choose { options } => {
                options.get(usize::from(*index)).map_or(0, effect_value)
            }
            _ => 0,
        },
        Command::SpendDie { .. }
        | Command::LoseDie { .. }
        | Command::PayDice { .. }
        | Command::AllowDiscard => {
            if mine {
                // Своя плата ради эффекта.
                effect_value(effect) - payment_cost(ctx, option)
            } else {
                -payment_cost(ctx, option)
            }
        }
        Command::RoutUnit { .. } | Command::DestroyOwn { .. } => {
            let paying = matches!(
                effect,
                CardEffect::UnlessOpponentPays { pay, .. }
                    if pay.iter().any(|p| matches!(p, Payment::RoutUnit | Payment::DestroyUnit { .. }))
            );
            if mine || paying {
                effect_value(effect) / 2 - payment_cost(ctx, option)
            } else {
                -payment_cost(ctx, option)
            }
        }
        Command::ConvertDie { from } => {
            let to = match effect {
                CardEffect::ConvertDice { to, .. } => Some(*to),
                _ => None,
            };
            if Some(*from) == to {
                -50
            } else {
                20 - face_value(*from)
            }
        }
        Command::RallyUnit { target } => combatant_value(know, target).0,
        Command::TargetEnemy { target } => {
            // Чужой участник: чем ценнее, тем лучше цель.
            match target {
                Combatant::Unit { unit } => know
                    .view
                    .units
                    .iter()
                    .find(|u| u.id == *unit)
                    .map_or(10, |u| know.unit_value(u) + i32::from(!u.routed) * 5),
                Combatant::Reinforcement { .. } => 8,
                Combatant::Bastion { .. } => 15,
            }
        }
        Command::DiscardCard { card } => {
            let icons = icons_of(ctx, card);
            let own_hand = my_side(know)
                .and_then(|s| s.hand.as_ref())
                .is_some_and(|hand| hand.contains(card));
            let total = i32::from(icons.offence) * W.icon_offence
                + i32::from(icons.defence) * W.icon_defence
                + i32::from(icons.morale) * W.icon_morale;
            let theirs =
                opponent_side(know).is_some_and(|s| s.played.iter().any(|p| &p.card == card));
            if own_hand || theirs { total } else { -total }
        }
        Command::RerollDie { face } => face_value(*face),
        Command::GainDie { face } => {
            if win < 500 && *face == Face::Defence {
                13
            } else {
                face_value(*face)
            }
        }
        Command::RetreatUnit { unit } => {
            if win < 350 {
                know.view
                    .units
                    .iter()
                    .find(|u| u.id == *unit)
                    .map_or(0, |u| know.unit_value(u) / 3)
            } else {
                -20
            }
        }
        Command::MoveUnit { .. } | Command::ChooseArea { .. } => {
            if win < 350 {
                10
            } else {
                -10
            }
        }
        _ => 0,
    }
}
