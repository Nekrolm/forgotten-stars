//! Правила перемещения при наступлении: откуда, куда и каким путём.
//!
//! Корабли идут в любые пустоты активной системы из пустот активной системы и не более чем
//! одной соседней; путь им не нужен, но шторм на границе пересекать нельзя. Наземные отряды
//! идут на миры активной системы из активной и не более чем одной соседней системы по
//! допустимому пути. Если корабли пришли из соседней системы, наземные отряды могут прийти
//! только из неё же. Это и есть перевозка: свои корабли делают пустоту своей, и через неё
//! проходит путь наземных отрядов.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, Link, SystemId};
use crate::modifiers;
use crate::pieces::{AreaStatus, Unit, UnitClass, UnitId};
use crate::player::Seat;
use crate::state::GameState;

/// Что уже сделано в этом наступлении и что из этого следует для следующих перемещений.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Movement {
    pub seat: Seat,
    pub active: SystemId,
    /// Отряды, уже перемещённые этим приказом. Дважды отряд не двигается.
    pub moved: BTreeSet<UnitId>,
    /// Соседняя система, из которой пришли корабли.
    pub ship_source: Option<SystemId>,
    /// Соседняя система, из которой пришли наземные отряды.
    pub ground_source: Option<SystemId>,
    /// Область, ставшая спорной. За одно наступление спорной становится не больше одной.
    pub contested: Option<AreaId>,
    /// Свои области на момент начала движения наземных отрядов. Пути проверяются по ним:
    /// все наземные отряды движутся одновременно, и занятый в этом же наступлении мир
    /// частью пути не становится.
    pub friendly_at_ground_start: BTreeSet<AreaId>,
    /// Откуда пришёл каждый перемещённый отряд. Нужно бою для отступления атакующего.
    pub origins: Vec<(UnitId, AreaId)>,
    /// Сколько наземных отрядов уже прошло через ничью пустоту по способности.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bridged: u8,
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

impl Movement {
    pub fn new(seat: Seat, active: SystemId) -> Self {
        Self {
            seat,
            active,
            moved: BTreeSet::new(),
            ship_source: None,
            ground_source: None,
            contested: None,
            friendly_at_ground_start: BTreeSet::new(),
            origins: Vec::new(),
            bridged: 0,
        }
    }

    /// Запомнить свои области перед движением наземных отрядов.
    pub fn start_ground_step(&mut self, state: &GameState) {
        self.friendly_at_ground_start = state
            .board()
            .areas()
            .iter()
            .map(|area| area.id)
            .filter(|&area| state.pieces().status(area, self.seat) == AreaStatus::Friendly)
            .collect();
    }

    /// Допустимые перемещения кораблей: отряд и пустота назначения.
    pub fn ship_moves(&self, state: &GameState) -> Vec<(UnitId, AreaId)> {
        self.moves(state, UnitClass::Ship)
    }

    /// Допустимые перемещения наземных отрядов: отряд и мир назначения.
    pub fn ground_moves(&self, state: &GameState) -> Vec<(UnitId, AreaId)> {
        self.moves(state, UnitClass::Ground)
    }

    fn moves(&self, state: &GameState, class: UnitClass) -> Vec<(UnitId, AreaId)> {
        let board = state.board();
        let destinations: Vec<AreaId> = board
            .areas_of(self.active)
            .filter(|area| area.is_void() == (class == UnitClass::Ship))
            .map(|area| area.id)
            .filter(|&area| self.may_enter(state, area))
            .collect();
        let mut result = Vec::new();
        for unit in state.pieces().units() {
            if !self.may_move(state, unit, class) {
                continue;
            }
            for &to in &destinations {
                if to == unit.area {
                    continue;
                }
                if class == UnitClass::Ground && !self.has_ground_path(state, unit.area, to) {
                    continue;
                }
                result.push((unit.id, to));
            }
        }
        result
    }

    /// Может ли отряд двигаться этим наступлением вообще, без учёта назначения.
    fn may_move(&self, state: &GameState, unit: &Unit, class: UnitClass) -> bool {
        if unit.owner != self.seat || unit.class != class || unit.routed {
            return false;
        }
        if self.moved.contains(&unit.id) {
            return false;
        }
        let from = state.board().area(unit.area).system;
        if from == self.active {
            return true;
        }
        let Some(border) = state.board().border_between(from, self.active) else {
            return false;
        };
        match class {
            UnitClass::Ship => {
                if state.board().has_storm(border)
                    && !modifiers::can_cross_storm(state, self.seat, class)
                {
                    return false;
                }
                self.ship_source.is_none_or(|source| source == from)
            }
            UnitClass::Ground => {
                self.ground_source.is_none_or(|source| source == from)
                    && self.ship_source.is_none_or(|source| source == from)
            }
        }
    }

    /// Можно ли закончить движение в этой области ещё одним отрядом.
    fn may_enter(&self, state: &GameState, to: AreaId) -> bool {
        let pieces = state.pieces();
        let limit = usize::from(modifiers::max_units_entering(state, self.seat));
        if pieces.unit_count(self.seat, to) + 1 > limit {
            return false;
        }
        let foreign = pieces.owners(to).iter().any(|&owner| owner != self.seat);
        !foreign || self.contested.is_none_or(|area| area == to)
    }

    /// Допустимый путь наземного отряда: цепочка своих областей от мира отправления до
    /// соседства с миром назначения. Мир, соседний с миром назначения, путь даёт всегда.
    /// Путь лежит только в системе отправления и в активной системе, не идёт через шторм
    /// и через спорные, ничьи и вражеские области.
    pub fn has_ground_path(&self, state: &GameState, from: AreaId, to: AreaId) -> bool {
        self.ground_route(state, from, to).is_some()
    }

    /// Промежуточные области пути наземного отряда (без областей отправления и назначения):
    /// по ним клиент показывает, как отряд шёл. `None`, если пути нет. Из нескольких путей
    /// выбирается кратчайший, при равной длине — с меньшими номерами областей.
    pub fn ground_route(&self, state: &GameState, from: AreaId, to: AreaId) -> Option<Vec<AreaId>> {
        self.route(state, from, to, None).or_else(|| {
            self.bridge(state)
                .and_then(|bridge| self.route(state, from, to, Some(bridge)))
        })
    }

    /// Ничья пустота, которую способность ещё разрешает использовать как свою.
    fn bridge(&self, state: &GameState) -> Option<AreaId> {
        let (area, units) = modifiers::void_bridge(state, self.seat)?;
        (self.bridged < units && state.pieces().status(area, self.seat) == AreaStatus::Uncontrolled)
            .then_some(area)
    }

    /// Поиск в ширину по своим областям; возвращает промежуточные области пути.
    fn route(
        &self,
        state: &GameState,
        from: AreaId,
        to: AreaId,
        bridge: Option<AreaId>,
    ) -> Option<Vec<AreaId>> {
        let board = state.board();
        let allowed = [board.area(from).system, self.active];
        let passable = |link: &Link| {
            link.border.is_none_or(|border| {
                !board.has_storm(border)
                    || modifiers::can_cross_storm(state, self.seat, UnitClass::Ground)
            })
        };
        let mut parent: BTreeMap<AreaId, AreaId> = BTreeMap::new();
        let mut reached = BTreeSet::from([from]);
        let mut frontier = VecDeque::from([from]);
        while let Some(area) = frontier.pop_front() {
            for link in board.links(area) {
                if !passable(link) {
                    continue;
                }
                if link.to == to {
                    let mut path = Vec::new();
                    let mut step = area;
                    while step != from {
                        path.push(step);
                        step = parent[&step];
                    }
                    path.reverse();
                    return Some(path);
                }
                let next = board.area(link.to);
                if allowed.contains(&next.system)
                    && (self.friendly_at_ground_start.contains(&link.to) || bridge == Some(link.to))
                    && reached.insert(link.to)
                {
                    parent.insert(link.to, area);
                    frontier.push_back(link.to);
                }
            }
        }
        None
    }

    /// Учесть перемещение отряда. Возвращает `true`, если область назначения только что
    /// стала спорной.
    pub fn record(&mut self, state: &GameState, unit: UnitId, from: AreaId, to: AreaId) -> bool {
        let ground = state
            .pieces()
            .unit(unit)
            .is_some_and(|u| u.class == UnitClass::Ground);
        // Отряд прошёл через ничью пустоту, если без неё пути не было. Отряд уже стоит
        // в области назначения, поэтому путь проверяется от области отправления.
        if ground
            && from != to
            && self.route(state, from, to, None).is_none()
            && self.bridge(state).is_some()
        {
            self.bridged += 1;
        }
        self.moved.insert(unit);
        self.origins.push((unit, from));
        let source = state.board().area(from).system;
        if source != self.active {
            let class = state.pieces().unit(unit).expect("moved unit exists").class;
            match class {
                UnitClass::Ship => self.ship_source = Some(source),
                UnitClass::Ground => self.ground_source = Some(source),
            }
        }
        let foreign = state
            .pieces()
            .owners(to)
            .iter()
            .any(|&owner| owner != self.seat);
        if foreign && self.contested.is_none() {
            self.contested = Some(to);
            return true;
        }
        false
    }
}
