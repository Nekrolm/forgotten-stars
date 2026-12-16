//! Фигуры на поле: отряды и постройки, их владельцы и состояния областей.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::player::Seat;

/// Наземный отряд стоит на мирах, корабль в пустотах.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitClass {
    Ground,
    Ship,
}

/// Вид постройки. Постройки отрядами не являются.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructureKind {
    /// Защищает мир в бою и от орбитального удара.
    Bastion,
    /// Каждый свой город поднимает уровень командования на единицу.
    City,
    /// Позволяет покупать отряды приказом развёртывания.
    Factory,
}

impl StructureKind {
    pub const ALL: [StructureKind; 3] = [
        StructureKind::Bastion,
        StructureKind::City,
        StructureKind::Factory,
    ];

    /// Сколько построек этого вида в общем запасе на всех игроков.
    pub fn supply(self) -> u8 {
        match self {
            StructureKind::Bastion => 10,
            StructureKind::City => 15,
            StructureKind::Factory => 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnitId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StructureId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub owner: Seat,
    /// Идентификатор вида отряда из данных фракции.
    pub kind: String,
    pub class: UnitClass,
    pub area: AreaId,
    pub routed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Structure {
    pub id: StructureId,
    pub owner: Seat,
    pub kind: StructureKind,
    pub area: AreaId,
}

/// Состояние области для одного игрока, см. `docs/rules-model.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AreaStatus {
    /// Есть его отряды или постройки и нет чужих.
    Friendly,
    /// Есть чужие отряды или постройки и нет его собственных.
    Enemy,
    /// Нет ни отрядов, ни построек.
    Uncontrolled,
    /// Есть отряды или постройки двух фракций.
    Contested,
}

/// Все отряды и постройки на поле.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pieces {
    units: BTreeMap<UnitId, Unit>,
    structures: BTreeMap<StructureId, Structure>,
    next_id: u32,
}

impl Pieces {
    fn next_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_unit(&mut self, owner: Seat, kind: &str, class: UnitClass, area: AreaId) -> UnitId {
        let id = UnitId(self.next_id());
        self.units.insert(
            id,
            Unit {
                id,
                owner,
                kind: kind.to_owned(),
                class,
                area,
                routed: false,
            },
        );
        id
    }

    pub fn add_structure(&mut self, owner: Seat, kind: StructureKind, area: AreaId) -> StructureId {
        let id = StructureId(self.next_id());
        self.structures.insert(
            id,
            Structure {
                id,
                owner,
                kind,
                area,
            },
        );
        id
    }

    pub fn unit(&self, id: UnitId) -> Option<&Unit> {
        self.units.get(&id)
    }

    pub(crate) fn unit_mut(&mut self, id: UnitId) -> Option<&mut Unit> {
        self.units.get_mut(&id)
    }

    pub fn structure(&self, id: StructureId) -> Option<&Structure> {
        self.structures.get(&id)
    }

    pub(crate) fn structure_mut(&mut self, id: StructureId) -> Option<&mut Structure> {
        self.structures.get_mut(&id)
    }

    pub fn remove_unit(&mut self, id: UnitId) -> Option<Unit> {
        self.units.remove(&id)
    }

    pub fn remove_structure(&mut self, id: StructureId) -> Option<Structure> {
        self.structures.remove(&id)
    }

    pub fn units(&self) -> impl Iterator<Item = &Unit> {
        self.units.values()
    }

    pub fn structures(&self) -> impl Iterator<Item = &Structure> {
        self.structures.values()
    }

    pub fn units_in(&self, area: AreaId) -> impl Iterator<Item = &Unit> {
        self.units.values().filter(move |unit| unit.area == area)
    }

    pub fn structures_in(&self, area: AreaId) -> impl Iterator<Item = &Structure> {
        self.structures
            .values()
            .filter(move |structure| structure.area == area)
    }

    /// Сколько отрядов игрока стоит в области. Вместимость считается только по отрядам.
    pub fn unit_count(&self, seat: Seat, area: AreaId) -> usize {
        self.units_in(area)
            .filter(|unit| unit.owner == seat)
            .count()
    }

    /// Сколько фигурок этого вида у игрока на поле.
    pub fn figures_on_board(&self, seat: Seat, kind: &str) -> usize {
        self.units
            .values()
            .filter(|unit| unit.owner == seat && unit.kind == kind)
            .count()
    }

    pub fn structures_of(&self, seat: Seat) -> impl Iterator<Item = &Structure> {
        self.structures
            .values()
            .filter(move |structure| structure.owner == seat)
    }

    /// Сколько построек этого вида стоит на поле у всех игроков.
    pub fn structures_on_board(&self, kind: StructureKind) -> usize {
        self.structures
            .values()
            .filter(|structure| structure.kind == kind)
            .count()
    }

    /// Уровень командования: число своих городов на поле.
    pub fn command_level(&self, seat: Seat) -> u8 {
        let cities = self
            .structures_of(seat)
            .filter(|structure| structure.kind == StructureKind::City)
            .count();
        u8::try_from(cities).unwrap_or(u8::MAX)
    }

    /// Чьи отряды или постройки есть в области.
    pub fn owners(&self, area: AreaId) -> BTreeSet<Seat> {
        self.units_in(area)
            .map(|unit| unit.owner)
            .chain(self.structures_in(area).map(|structure| structure.owner))
            .collect()
    }

    pub fn status(&self, area: AreaId, seat: Seat) -> AreaStatus {
        let owners = self.owners(area);
        let own = owners.contains(&seat);
        let foreign = owners.iter().any(|&owner| owner != seat);
        match (own, foreign) {
            (true, false) => AreaStatus::Friendly,
            (false, true) => AreaStatus::Enemy,
            (false, false) => AreaStatus::Uncontrolled,
            (true, true) => AreaStatus::Contested,
        }
    }

    /// Есть ли у игрока в области хоть что-то: отряд или постройка.
    pub fn is_present(&self, seat: Seat, area: AreaId) -> bool {
        self.units_in(area).any(|unit| unit.owner == seat)
            || self
                .structures_in(area)
                .any(|structure| structure.owner == seat)
    }

    /// Убрать все фигуры игрока с поля. Нужно при выбывании.
    pub fn remove_all_of(&mut self, seat: Seat) {
        self.units.retain(|_, unit| unit.owner != seat);
        self.structures
            .retain(|_, structure| structure.owner != seat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: AreaId = AreaId(0);
    const OTHER: AreaId = AreaId(1);

    #[test]
    fn area_status_follows_the_four_states() {
        let mut pieces = Pieces::default();
        assert_eq!(pieces.status(AREA, Seat(0)), AreaStatus::Uncontrolled);

        pieces.add_unit(Seat(0), "watcher", UnitClass::Ground, AREA);
        assert_eq!(pieces.status(AREA, Seat(0)), AreaStatus::Friendly);
        assert_eq!(pieces.status(AREA, Seat(1)), AreaStatus::Enemy);

        // Одной постройки достаточно, чтобы область стала спорной.
        pieces.add_structure(Seat(1), StructureKind::City, AREA);
        assert_eq!(pieces.status(AREA, Seat(0)), AreaStatus::Contested);
        assert_eq!(pieces.status(AREA, Seat(1)), AreaStatus::Contested);
        assert_eq!(pieces.status(OTHER, Seat(1)), AreaStatus::Uncontrolled);
    }

    #[test]
    fn structures_alone_make_an_area_friendly() {
        let mut pieces = Pieces::default();
        pieces.add_structure(Seat(1), StructureKind::Bastion, AREA);
        assert_eq!(pieces.status(AREA, Seat(1)), AreaStatus::Friendly);
        assert!(pieces.is_present(Seat(1), AREA));
        assert_eq!(pieces.unit_count(Seat(1), AREA), 0);
    }

    #[test]
    fn command_level_counts_own_cities_only() {
        let mut pieces = Pieces::default();
        pieces.add_structure(Seat(0), StructureKind::City, AREA);
        pieces.add_structure(Seat(0), StructureKind::City, OTHER);
        pieces.add_structure(Seat(0), StructureKind::Factory, OTHER);
        pieces.add_structure(Seat(1), StructureKind::City, AreaId(2));
        assert_eq!(pieces.command_level(Seat(0)), 2);
        assert_eq!(pieces.command_level(Seat(1)), 1);
        assert_eq!(pieces.structures_on_board(StructureKind::City), 3);
    }

    #[test]
    fn ids_are_unique_across_units_and_structures() {
        let mut pieces = Pieces::default();
        let unit = pieces.add_unit(Seat(0), "watcher", UnitClass::Ground, AREA);
        let structure = pieces.add_structure(Seat(0), StructureKind::City, AREA);
        let next = pieces.add_unit(Seat(0), "watcher", UnitClass::Ground, AREA);
        assert_ne!(unit.0, structure.0);
        assert_ne!(next.0, structure.0);
        assert_eq!(pieces.figures_on_board(Seat(0), "watcher"), 2);
    }
}
