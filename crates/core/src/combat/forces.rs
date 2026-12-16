//! Силы сторон в бою: кто участвует, сколько кубиков, боевой дух, здоровье целей.
//!
//! Участники боя — отряды игрока в спорной области, его бастионы на этом мире и введённые
//! жетоны подкрепления. Жетон считается отрядом нулевого уровня того класса, который
//! стоит в этой области, во всём, кроме стартового броска.

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::combat::state::{Combat, Combatant, Role};
use crate::content::{Content, FactionDef, UnitDef};
use crate::dice::Face;
use crate::engine::frame::faction_of;
use crate::pieces::{StructureId, StructureKind, Unit, UnitClass};
use crate::player::Seat;
use crate::state::GameState;

/// Отряды игрока в области.
pub(crate) fn units(state: &GameState, area: AreaId, seat: Seat) -> impl Iterator<Item = &Unit> {
    state
        .pieces()
        .units_in(area)
        .filter(move |unit| unit.owner == seat)
}

/// Бастионы игрока в области.
pub(crate) fn bastions(state: &GameState, area: AreaId, seat: Seat) -> Vec<StructureId> {
    state
        .pieces()
        .structures_in(area)
        .filter(|s| s.owner == seat && s.kind == StructureKind::Bastion)
        .map(|s| s.id)
        .collect()
}

/// Отряд нулевого уровня этого класса: им считается жетон подкрепления.
pub(crate) fn token_unit(faction: &FactionDef, class: UnitClass) -> &UnitDef {
    faction
        .units
        .iter()
        .find(|unit| unit.level == 0 && unit.class == class)
        .expect("factions are checked to have level 0 units of both classes")
}

fn unit_def<'c>(content: &'c Content, state: &GameState, unit: &Unit) -> &'c UnitDef {
    faction_of(content, state, unit.owner)
        .unit(&unit.kind)
        .expect("units on the board are from their faction")
}

fn class_of(combat: &Combat) -> UnitClass {
    if combat.on_world {
        UnitClass::Ground
    } else {
        UnitClass::Ship
    }
}

fn saturating_sum(values: impl Iterator<Item = u8>) -> u8 {
    values.fold(0, u8::saturating_add)
}

/// Стартовая боевая сила игрока: недрогнувшие отряды и бастионы. Жетоны кубиков не дают.
pub(crate) fn strength(content: &Content, state: &GameState, area: AreaId, seat: Seat) -> u8 {
    let units = saturating_sum(
        units(state, area, seat)
            .filter(|unit| !unit.routed)
            .map(|unit| unit_def(content, state, unit).strength),
    );
    let bastion = faction_of(content, state, seat).bastion.strength;
    let bastions = u8::try_from(bastions(state, area, seat).len()).unwrap_or(u8::MAX);
    units.saturating_add(bastion.saturating_mul(bastions))
}

/// Есть ли у стороны хоть что-то в бою: отряды в любом состоянии, жетоны или бастион.
pub(crate) fn has_forces(state: &GameState, combat: &Combat, role: Role) -> bool {
    let seat = combat.seat(role);
    units(state, combat.area, seat).next().is_some()
        || !combat.side(role).reinforcements.is_empty()
        || !bastions(state, combat.area, seat).is_empty()
}

/// Может ли сторона держать бой: есть недрогнувший отряд, жетон или бастион.
pub(crate) fn can_fight(state: &GameState, combat: &Combat, role: Role) -> bool {
    let seat = combat.seat(role);
    units(state, combat.area, seat).any(|unit| !unit.routed)
        || combat.side(role).reinforcements.iter().any(|t| !t.routed)
        || !bastions(state, combat.area, seat).is_empty()
}

/// Сколько у игрока отрядов в бою. Нужно для предела подкреплений; бастион не считается.
pub(crate) fn unit_count(state: &GameState, area: AreaId, seat: Seat) -> u8 {
    u8::try_from(units(state, area, seat).count()).unwrap_or(u8::MAX)
}

/// Из чего складывается сумма стороны боя: атака, защита или боевой дух по источникам.
/// Клиент показывает эту расшифровку по наведению, ничего не считая сам.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotalSources {
    /// Значки на кубиках.
    pub dice: u8,
    /// Боевые жетоны (у боевого духа их не бывает).
    pub tokens: u8,
    /// Значки открытых карт на столе.
    pub cards: u8,
    /// Недрогнувшие отряды: только у боевого духа.
    pub units: u8,
    /// Недрогнувшие жетоны подкрепления: только у боевого духа.
    pub reinforcements: u8,
    /// Бастион: только у боевого духа.
    pub bastion: u8,
}

impl TotalSources {
    pub fn total(&self) -> u8 {
        [
            self.dice,
            self.tokens,
            self.cards,
            self.units,
            self.reinforcements,
            self.bastion,
        ]
        .into_iter()
        .fold(0, u8::saturating_add)
    }
}

/// Источники суммы стороны по значку: кубики, жетоны и карты, а у боевого духа ещё
/// недрогнувшие отряды и жетоны подкрепления и бастионы.
pub(crate) fn sources(
    content: &Content,
    state: &GameState,
    combat: &Combat,
    role: Role,
    face: Face,
) -> TotalSources {
    let side = combat.side(role);
    let cards = side.card_icons();
    let mut sources = TotalSources {
        dice: u8::try_from(side.dice.count(face)).unwrap_or(u8::MAX),
        tokens: side.tokens.count(face),
        cards: match face {
            Face::Offence => cards.offence,
            Face::Defence => cards.defence,
            Face::Morale => cards.morale,
        },
        ..TotalSources::default()
    };
    if face != Face::Morale {
        return sources;
    }
    let faction = faction_of(content, state, side.seat);
    sources.units = saturating_sum(
        units(state, combat.area, side.seat)
            .filter(|unit| !unit.routed)
            .map(|unit| unit_def(content, state, unit).morale),
    );
    let token = token_unit(faction, class_of(combat)).morale;
    sources.reinforcements = saturating_sum(
        side.reinforcements
            .iter()
            .filter(|t| !t.routed)
            .map(|_| token),
    );
    sources.bastion = saturating_sum(
        bastions(state, combat.area, side.seat)
            .iter()
            .map(|_| faction.bastion.morale),
    );
    sources
}

/// Боевой дух стороны: значки на кубиках и открытых картах, недрогнувшие отряды
/// и жетоны, бастионы.
pub(crate) fn morale(content: &Content, state: &GameState, combat: &Combat, role: Role) -> u8 {
    sources(content, state, combat, role, Face::Morale).total()
}

/// Здоровье участника: сколько урона его уничтожает.
pub(crate) fn health(
    content: &Content,
    state: &GameState,
    seat: Seat,
    on_world: bool,
    target: Combatant,
) -> u8 {
    let faction = faction_of(content, state, seat);
    match target {
        Combatant::Unit { unit } => {
            let unit = state.pieces().unit(unit).expect("target is on the board");
            unit_def(content, state, unit).health
        }
        Combatant::Reinforcement { .. } => {
            let class = if on_world {
                UnitClass::Ground
            } else {
                UnitClass::Ship
            };
            token_unit(faction, class).health
        }
        Combatant::Bastion { .. } => faction.bastion.health,
    }
}

/// Участник боя, кроме бастиона, с видом, по которому его узнают способности карт.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fighter {
    pub combatant: Combatant,
    /// Вид отряда; у жетона подкрепления — вид отряда нулевого уровня этого класса.
    pub kind: String,
    pub routed: bool,
}

impl Fighter {
    /// По чему участники неразличимы для выбора: жетон, вид, состояние.
    pub fn group(&self) -> (bool, &str, bool) {
        (
            matches!(self.combatant, Combatant::Reinforcement { .. }),
            self.kind.as_str(),
            self.routed,
        )
    }
}

/// Отряды и жетоны подкрепления игрока в бою. Жетон считается отрядом нулевого уровня
/// и для способностей карт: подходит под требование вида и под счёт отрядов.
pub(crate) fn fighters(
    content: &Content,
    state: &GameState,
    combat: &Combat,
    seat: Seat,
) -> Vec<Fighter> {
    let mut fighters: Vec<Fighter> = units(state, combat.area, seat)
        .map(|unit| Fighter {
            combatant: Combatant::Unit { unit: unit.id },
            kind: unit.kind.clone(),
            routed: unit.routed,
        })
        .collect();
    if let Some(role) = combat.role_of(seat) {
        let token_kind = &token_unit(faction_of(content, state, seat), class_of(combat)).id;
        fighters.extend(
            combat
                .side(role)
                .reinforcements
                .iter()
                .map(|token| Fighter {
                    combatant: Combatant::Reinforcement { token: token.id },
                    kind: token_kind.clone(),
                    routed: token.routed,
                }),
        );
    }
    fighters
}

/// Есть ли у игрока в бою недрогнувший отряд одного из видов (`bastion` — бастион).
pub(crate) fn meets_requisite(
    content: &Content,
    state: &GameState,
    combat: &Combat,
    seat: Seat,
    kinds: &[String],
) -> bool {
    let bastion = kinds
        .iter()
        .any(|kind| kind == crate::content::BASTION_REQUISITE)
        && !bastions(state, combat.area, seat).is_empty();
    bastion
        || fighters(content, state, combat, seat)
            .iter()
            .any(|fighter| !fighter.routed && kinds.contains(&fighter.kind))
}
