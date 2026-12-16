//! Что бот знает о партии: всё выводится из его вида партии ([`GameView`]) и открытых
//! данных игры ([`Content`]). Скрытого здесь нет: ни чужих рук, ни лиц чужих приказов,
//! ни порядка колод.
//!
//! Модуль раскладывает вид по областям и системам, считает силу отрядов и ценность миров,
//! угрозы и примерную досягаемость для наступления. Это оценки, а не правила: допустимость
//! хода всегда решает ядро, перечисляя варианты.

use std::collections::{BTreeMap, BTreeSet};

use stars_core::board::{AreaId, Board, SystemId};
use stars_core::content::{Content, FactionDef, UnitDef};
use stars_core::economy::AssetKind;
use stars_core::orders::OrderKind;
use stars_core::pieces::{AreaStatus, Structure, StructureKind, Unit, UnitClass};
use stars_core::player::Seat;
use stars_core::system::AssetIcon;
use stars_core::view::{GameView, PlayerView};

use super::weights::W;

/// Последний раунд партии.
pub const LAST_ROUND: u8 = 8;

/// Вид партии, разложенный для быстрых вопросов.
#[derive(Debug)]
pub struct Know<'a> {
    pub content: &'a Content,
    pub view: &'a GameView,
    pub me: Seat,
    /// Индексы отрядов `view.units` по областям.
    area_units: Vec<Vec<usize>>,
    /// Индексы построек `view.structures` по областям.
    area_structures: Vec<Vec<usize>>,
    /// Цели продвижения бота: система и ценность (свои несобранные цели, чужие миры).
    targets: Vec<(SystemId, i32)>,
}

impl<'a> Know<'a> {
    pub fn new(content: &'a Content, view: &'a GameView, me: Seat) -> Self {
        let areas = view.board.areas().len();
        let mut area_units = vec![Vec::new(); areas];
        for (index, unit) in view.units.iter().enumerate() {
            if let Some(list) = area_units.get_mut(usize::from(unit.area.0)) {
                list.push(index);
            }
        }
        let mut area_structures = vec![Vec::new(); areas];
        for (index, structure) in view.structures.iter().enumerate() {
            if let Some(list) = area_structures.get_mut(usize::from(structure.area.0)) {
                list.push(index);
            }
        }
        let mut know = Self {
            content,
            view,
            me,
            area_units,
            area_structures,
            targets: Vec::new(),
        };
        know.targets = know.find_targets();
        know
    }

    /// Куда стоит продвигаться: миры со своими несобранными целями не под своим
    /// контролем и чужие миры (дешевле).
    fn find_targets(&self) -> Vec<(SystemId, i32)> {
        let mut targets = Vec::new();
        for area in self.board().areas() {
            if !area.is_world() {
                continue;
            }
            let status = self.status(area.id, self.me);
            if status == AreaStatus::Friendly {
                continue;
            }
            let mut value = 0;
            if self.has_objective(self.me, area.id) {
                value += self.objective_value(self.me);
            }
            if status == AreaStatus::Enemy {
                value += self.world_worth(area.id) / 2;
                for owner in self.objectives_at(area.id) {
                    if owner != self.me {
                        value += self.denial_value(owner) / 2;
                    }
                }
            }
            if value > 0 {
                targets.push((area.system, value));
            }
        }
        targets
    }

    /// Насколько область близка к целям продвижения: ценность лучшей цели, убывающая
    /// с расстоянием в системах. Шторм на пути не учитывается.
    pub fn approach(&self, area: AreaId) -> i32 {
        let system = self.system_of(area);
        self.targets
            .iter()
            .map(|&(target, value)| {
                let divisor = match self.distance(system, target) {
                    0 => 2,
                    1 => 3,
                    2 => 6,
                    _ => 12,
                };
                value / divisor
            })
            .max()
            .unwrap_or(0)
    }

    pub fn board(&self) -> &Board {
        &self.view.board
    }

    pub fn player(&self, seat: Seat) -> &PlayerView {
        &self.view.players[seat.index()]
    }

    pub fn my(&self) -> &PlayerView {
        self.player(self.me)
    }

    pub fn faction(&self, seat: Seat) -> &'a FactionDef {
        let id = &self.view.players[seat.index()].faction;
        self.content
            .faction(id)
            .expect("factions in the view come from the content")
    }

    /// Соперники, ещё не выбывшие.
    pub fn opponents(&self) -> Vec<Seat> {
        self.view
            .players
            .iter()
            .filter(|p| p.seat != self.me && !p.eliminated)
            .map(|p| p.seat)
            .collect()
    }

    pub fn unit_def(&self, unit: &Unit) -> Option<&'a UnitDef> {
        self.faction(unit.owner).unit(&unit.kind)
    }

    pub fn unit_def_of(&self, seat: Seat, kind: &str) -> Option<&'a UnitDef> {
        self.faction(seat).unit(kind)
    }

    pub fn units_in(&self, area: AreaId) -> impl Iterator<Item = &'a Unit> + '_ {
        let units = &self.view.units;
        self.area_units
            .get(usize::from(area.0))
            .into_iter()
            .flatten()
            .map(move |&index| &units[index])
    }

    pub fn units_of_in(&self, seat: Seat, area: AreaId) -> impl Iterator<Item = &'a Unit> + '_ {
        self.units_in(area).filter(move |unit| unit.owner == seat)
    }

    pub fn structures_in(&self, area: AreaId) -> impl Iterator<Item = &'a Structure> + '_ {
        let structures = &self.view.structures;
        self.area_structures
            .get(usize::from(area.0))
            .into_iter()
            .flatten()
            .map(move |&index| &structures[index])
    }

    pub fn has_structure(&self, seat: Seat, area: AreaId) -> bool {
        self.structures_in(area).any(|s| s.owner == seat)
    }

    pub fn has_structure_kind(&self, seat: Seat, area: AreaId, kind: StructureKind) -> bool {
        self.structures_in(area)
            .any(|s| s.owner == seat && s.kind == kind)
    }

    pub fn bastion_in(&self, area: AreaId) -> Option<&'a Structure> {
        self.structures_in(area)
            .find(|s| s.kind == StructureKind::Bastion)
    }

    /// Владельцы области по виду партии.
    pub fn owners(&self, area: AreaId) -> &[Seat] {
        self.view
            .areas
            .get(usize::from(area.0))
            .map_or(&[], |a| a.owners.as_slice())
    }

    pub fn status(&self, area: AreaId, seat: Seat) -> AreaStatus {
        let owners = self.owners(area);
        match (owners.contains(&seat), owners.len()) {
            (_, 0) => AreaStatus::Uncontrolled,
            (true, 1) => AreaStatus::Friendly,
            (true, _) => AreaStatus::Contested,
            (false, _) => AreaStatus::Enemy,
        }
    }

    /// Единственный чужой владелец области, если он есть.
    pub fn enemy_owner(&self, area: AreaId, seat: Seat) -> Option<Seat> {
        self.owners(area).iter().copied().find(|&s| s != seat)
    }

    /// Вместимость области для отрядов бота.
    pub fn capacity(&self, area: AreaId) -> u8 {
        self.view
            .areas
            .get(usize::from(area.0))
            .map_or(0, |a| a.capacity)
    }

    pub fn system_of(&self, area: AreaId) -> SystemId {
        self.board().area(area).system
    }

    pub fn is_world(&self, area: AreaId) -> bool {
        self.board().area(area).is_world()
    }

    /// Системы соседние и шторм на их границе не лежит.
    pub fn open_between(&self, a: SystemId, b: SystemId) -> bool {
        self.board()
            .border_between(a, b)
            .is_some_and(|border| !self.board().has_storm(border))
    }

    /// Соседние системы, в которые можно пройти без шторма.
    pub fn open_neighbours(&self, system: SystemId) -> Vec<SystemId> {
        self.board()
            .adjacent_systems(system)
            .into_iter()
            .filter(|&other| self.open_between(system, other))
            .collect()
    }

    /// Есть ли у игрока что-то в системе.
    pub fn present_in(&self, seat: Seat, system: SystemId) -> bool {
        self.board()
            .areas_of(system)
            .any(|area| self.owners(area.id).contains(&seat))
    }

    /// Жетоны целей на мире: чьи они.
    pub fn objectives_at(&self, area: AreaId) -> impl Iterator<Item = Seat> + '_ {
        self.view
            .objectives
            .iter()
            .filter(move |o| o.area == area)
            .map(|o| o.owner)
    }

    pub fn has_objective(&self, seat: Seat, area: AreaId) -> bool {
        self.objectives_at(area).any(|owner| owner == seat)
    }

    /// Сколько целей нужно для победы: по числу игроков в начале партии.
    pub fn objectives_to_win(&self) -> u8 {
        u8::try_from(self.view.players.len()).unwrap_or(u8::MAX)
    }

    /// Сколько целей ещё нужно собрать игроку.
    pub fn objectives_missing(&self, seat: Seat) -> u8 {
        self.objectives_to_win()
            .saturating_sub(self.player(seat).objectives_collected)
    }

    /// Раундов до конца партии, включая текущий.
    pub fn rounds_left(&self) -> i32 {
        i32::from(LAST_ROUND.saturating_sub(self.view.round)) + 1
    }

    /// Ценность отряда: цена и боевые качества. Отряд, которого нет в данных, считается
    /// самым дешёвым.
    pub fn unit_value(&self, unit: &Unit) -> i32 {
        self.unit_def(unit).map_or(W.unit_cost, unit_def_value)
    }

    /// Сила отряда в бою по его характеристикам: кубики, здоровье, дух.
    pub fn unit_power(&self, unit: &Unit) -> i32 {
        if unit.routed {
            return 0;
        }
        self.unit_def(unit).map_or(2, unit_def_power)
    }

    /// Ценность доходов, значков и места на мире для игрока: без целей.
    pub fn world_worth(&self, area: AreaId) -> i32 {
        let Some(world) = self.board().area(area).world() else {
            return W.void_worth;
        };
        let rounds = self.rounds_left().min(W.income_horizon);
        let mut worth = W.world_base + i32::from(world.materiel) * W.income_per_round * rounds;
        if let Some(icon) = world.asset {
            worth += match icon {
                AssetIcon::Any => W.asset_icon + W.asset_icon / 2,
                _ => W.asset_icon,
            };
        }
        worth + i32::from(world.capacity) * W.world_capacity
    }

    /// Ценность контроля области для игрока к концу раунда: мир, цели свои и чужие,
    /// постройки, которые там стоят.
    pub fn area_value(&self, area: AreaId, seat: Seat) -> i32 {
        let mut value = self.world_worth(area);
        for owner in self.objectives_at(area) {
            if owner == seat {
                value += self.objective_value(seat);
            } else {
                // Чужая цель под своим контролем: противник её не соберёт.
                value += self.denial_value(owner);
            }
        }
        for structure in self.structures_in(area) {
            value += structure_worth(structure.kind);
        }
        value
    }

    /// Сколько стоит собрать ещё одну цель. Победная цель стоит больше всего остального.
    pub fn objective_value(&self, seat: Seat) -> i32 {
        let missing = self.objectives_missing(seat);
        let late = W.objective_late_bonus * (i32::from(self.view.round) - 1) / 7;
        match missing {
            0 | 1 => W.winning_objective,
            _ => W.objective + late,
        }
    }

    /// Сколько стоит не дать сопернику собрать цель.
    pub fn denial_value(&self, owner: Seat) -> i32 {
        if self.objectives_missing(owner) <= 1 {
            W.deny_winning
        } else {
            W.deny_objective
        }
    }

    /// Угроза области: сумма силы чужих отрядов, которые могут дойти до неё одним
    /// наступлением (из той же системы или из соседней без шторма).
    pub fn threat(&self, area: AreaId, seat: Seat) -> i32 {
        let system = self.system_of(area);
        let world = self.is_world(area);
        let class = if world {
            UnitClass::Ground
        } else {
            UnitClass::Ship
        };
        let mut systems = vec![system];
        systems.extend(self.open_neighbours(system));
        let mut per_owner: BTreeMap<Seat, i32> = BTreeMap::new();
        for s in systems {
            for a in self.board().areas_of(s) {
                for unit in self.units_in(a.id) {
                    if unit.owner == seat || unit.class != class || unit.routed {
                        continue;
                    }
                    if self.player(unit.owner).eliminated {
                        continue;
                    }
                    *per_owner.entry(unit.owner).or_default() += self.unit_power(unit);
                }
            }
        }
        per_owner.values().copied().max().unwrap_or(0)
    }

    /// Своя сила обороны в области: отряды и бастион.
    pub fn defence(&self, area: AreaId, seat: Seat) -> i32 {
        let units: i32 = self
            .units_of_in(seat, area)
            .map(|unit| self.unit_power(unit))
            .sum();
        let bastion = self
            .bastion_in(area)
            .filter(|b| b.owner == seat)
            .map_or(0, |_| {
                let b = &self.faction(seat).bastion;
                i32::from(b.strength) * 3 + i32::from(b.health) + i32::from(b.morale)
            });
        units + bastion
    }

    /// Свои фабрики в системе.
    pub fn has_factory_in(&self, seat: Seat, system: SystemId) -> bool {
        self.board()
            .areas_of(system)
            .any(|a| self.has_structure_kind(seat, a.id, StructureKind::Factory))
    }

    /// Сколько отрядов можно купить развёртыванием в системе: сумма вместимостей своих
    /// миров с фабриками.
    pub fn deploy_limit(&self, seat: Seat, system: SystemId) -> u8 {
        self.board()
            .areas_of(system)
            .filter(|a| self.status(a.id, seat) == AreaStatus::Friendly)
            .map(|a| {
                let factories = self
                    .structures_in(a.id)
                    .filter(|s| s.owner == seat && s.kind == StructureKind::Factory)
                    .count();
                a.base_capacity()
                    .saturating_mul(u8::try_from(factories).unwrap_or(0))
            })
            .sum()
    }

    /// Свои приказы на поле, вид которых бот знает или выводит: верхние видны, нижние
    /// восстанавливаются из запаса (всего по два жетона каждого вида, минус запас, колода
    /// событий и раскрытый приказ). Если нижних несколько и вид не однозначен, они
    /// получают виды по порядку из оставшихся.
    pub fn own_orders(&self) -> Vec<(SystemId, Option<OrderKind>)> {
        let mut unknown: BTreeMap<OrderKind, i32> = BTreeMap::new();
        for (&kind, &count) in &self.faction(self.me).orders {
            unknown.insert(kind, i32::from(count));
        }
        if let Some(hand) = &self.my().own_orders_in_hand {
            for (kind, count) in hand {
                *unknown.entry(*kind).or_default() -= i32::from(*count);
            }
        }
        for kind in &self.my().event_deck_orders {
            *unknown.entry(*kind).or_default() -= 1;
        }
        if let Some(active) = &self.view.active_order
            && active.seat == self.me
        {
            *unknown.entry(active.kind).or_default() -= 1;
        }
        let mut result = Vec::new();
        for stack in &self.view.order_stacks {
            for token in &stack.tokens {
                if token.owner != self.me {
                    continue;
                }
                if let Some(kind) = token.kind {
                    *unknown.entry(kind).or_default() -= 1;
                }
                result.push((stack.system, token.kind));
            }
        }
        // Нижние приказы: виды по остатку.
        let mut pool: Vec<OrderKind> = unknown
            .iter()
            .flat_map(|(&kind, &count)| std::iter::repeat_n(kind, count.max(0) as usize))
            .collect();
        for entry in &mut result {
            if entry.1.is_none() && !pool.is_empty() {
                entry.1 = Some(pool.remove(0));
            }
        }
        result
    }

    /// Высота стопки и владелец верхнего жетона.
    pub fn stack_top(&self, system: SystemId) -> Option<Seat> {
        self.view
            .order_stacks
            .iter()
            .find(|s| s.system == system)
            .and_then(|s| s.tokens.last())
            .map(|t| t.owner)
    }

    /// Свои миры с целями в системе или рядом: что стоит защищать.
    pub fn assets_at_stake(&self, system: SystemId, seat: Seat) -> i32 {
        self.board()
            .areas_of(system)
            .filter(|a| self.owners(a.id).contains(&seat))
            .map(|a| self.area_value(a.id, seat))
            .sum()
    }

    /// Запас жетона ресурса.
    pub fn asset(&self, kind: AssetKind) -> u8 {
        self.my().assets.count(kind)
    }

    /// Области всех систем, где есть свои фигуры.
    pub fn my_systems(&self) -> BTreeSet<SystemId> {
        self.board()
            .systems()
            .iter()
            .map(|s| s.id)
            .filter(|&s| self.present_in(self.me, s))
            .collect()
    }

    /// Расстояние между системами в шагах по соседству, без учёта штормов.
    pub fn distance(&self, a: SystemId, b: SystemId) -> i32 {
        let pa = self.board().system(a).pos;
        let pb = self.board().system(b).pos;
        (i32::from(pa.x) - i32::from(pb.x)).abs() + (i32::from(pa.y) - i32::from(pb.y)).abs()
    }

    /// Домашняя система игрока, если она на поле.
    pub fn home_of(&self, seat: Seat) -> Option<SystemId> {
        let faction = &self.player(seat).faction;
        self.board()
            .systems()
            .iter()
            .find(|s| s.home.as_deref() == Some(faction.as_str()))
            .map(|s| s.id)
    }
}

/// Ценность вида отряда.
pub fn unit_def_value(def: &UnitDef) -> i32 {
    i32::from(def.cost) * W.unit_cost
        + i32::from(def.strength) * W.unit_strength
        + i32::from(u8::from(def.forge)) * W.unit_forge
}

/// Боевая сила вида отряда.
pub fn unit_def_power(def: &UnitDef) -> i32 {
    i32::from(def.strength) * 3 + i32::from(def.health) + i32::from(def.morale)
}

/// Ценность постройки, стоящей в области.
pub fn structure_worth(kind: StructureKind) -> i32 {
    match kind {
        StructureKind::City => W.city_held,
        StructureKind::Factory => W.factory_held,
        StructureKind::Bastion => W.bastion_held,
    }
}
