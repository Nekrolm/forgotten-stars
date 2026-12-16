//! Поле партии: выложенные системы, их области, соседство и штормы.
//!
//! Поле строится один раз при подготовке и дальше меняется только штормами. Описание
//! областей копируется из каталога систем, поэтому сохранение партии самодостаточно.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::system::{AreaDef, Edge, Quadrant, Side, TileDef, WorldDef};

/// Номер системы на поле.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SystemId(pub u8);

/// Номер области на поле: четыре области системы идут подряд по часовой стрелке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AreaId(pub u8);

/// Клетка поля: `x` растёт на восток, `y` на юг.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GridPos {
    pub x: u8,
    pub y: u8,
}

impl GridPos {
    /// Соседняя клетка через сторону. `None`, если она за краем координат.
    pub fn step(self, edge: Edge) -> Option<GridPos> {
        let GridPos { x, y } = self;
        Some(match edge {
            Edge::North => GridPos {
                x,
                y: y.checked_sub(1)?,
            },
            Edge::East => GridPos {
                x: x.checked_add(1)?,
                y,
            },
            Edge::South => GridPos {
                x,
                y: y.checked_add(1)?,
            },
            Edge::West => GridPos {
                x: x.checked_sub(1)?,
                y,
            },
        })
    }

    /// Граница клетки со стороны `edge`. Общая граница двух соседних клеток одна и та же.
    pub fn border(self, edge: Edge) -> Border {
        let GridPos { x, y } = self;
        match edge {
            Edge::North => Border::Horizontal { x, y },
            Edge::South => Border::Horizontal { x, y: y + 1 },
            Edge::West => Border::Vertical { x, y },
            Edge::East => Border::Vertical { x: x + 1, y },
        }
    }
}

/// Отрезок линии сетки длиной в сторону системы. Здесь лежат штормы.
///
/// `Vertical { x, y }` идёт между клетками `(x - 1, y)` и `(x, y)`,
/// `Horizontal { x, y }` между клетками `(x, y - 1)` и `(x, y)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "line", rename_all = "snake_case")]
pub enum Border {
    Vertical { x: u8, y: u8 },
    Horizontal { x: u8, y: u8 },
}

/// Система, выложенная на поле.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedSystem {
    pub id: SystemId,
    /// Идентификатор тайла из каталога систем.
    pub tile: String,
    pub side: Side,
    /// Поворот в четвертях оборота по часовой стрелке.
    pub rotation: u8,
    pub pos: GridPos,
    /// Фракция, если это домашняя система.
    pub home: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub id: AreaId,
    pub system: SystemId,
    /// Четверть уже после поворота системы.
    pub quadrant: Quadrant,
    pub def: AreaDef,
}

impl Area {
    pub fn world(&self) -> Option<&WorldDef> {
        self.def.world()
    }

    pub fn is_world(&self) -> bool {
        self.world().is_some()
    }

    pub fn is_void(&self) -> bool {
        !self.is_world()
    }

    /// Вместимость по описанию области. Правила спрашивают её через слой модификаторов.
    pub fn base_capacity(&self) -> u8 {
        self.def.capacity()
    }
}

/// Соседняя область и граница систем, которую нужно пересечь, чтобы в неё попасть.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub to: AreaId,
    /// `None` для соседей внутри одной системы.
    pub border: Option<Border>,
}

/// Описание системы для построения поля.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement<'a> {
    pub tile: &'a TileDef,
    pub side: Side,
    pub rotation: u8,
    pub pos: GridPos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    systems: Vec<PlacedSystem>,
    areas: Vec<Area>,
    links: Vec<Vec<Link>>,
    storms: BTreeSet<Border>,
}

impl Board {
    /// Построить поле из выложенных систем. Позиции не должны повторяться.
    ///
    /// # Panics
    /// Если две системы лежат в одной клетке. Раскладка проверяется до построения поля.
    pub fn new(placements: &[Placement<'_>]) -> Self {
        let mut board = Board {
            systems: Vec::new(),
            areas: Vec::new(),
            links: Vec::new(),
            storms: BTreeSet::new(),
        };
        for placement in placements {
            board.push_system(placement);
        }
        board.relink();
        board
    }

    /// Выложить ещё одну систему: так поле растёт во время подготовки партии. Номера уже
    /// лежащих систем и областей не меняются.
    ///
    /// # Panics
    /// Если клетка уже занята.
    pub fn add_system(&mut self, placement: &Placement<'_>) -> SystemId {
        let id = self.push_system(placement);
        self.relink();
        id
    }

    fn push_system(&mut self, placement: &Placement<'_>) -> SystemId {
        assert!(
            self.system_at(placement.pos).is_none(),
            "two systems at {:?}",
            placement.pos
        );
        let id = SystemId(u8::try_from(self.systems.len()).expect("too many systems"));
        let side = placement
            .tile
            .side(placement.side)
            .rotated(placement.rotation);
        for quadrant in Quadrant::ALL {
            self.areas.push(Area {
                id: AreaId(u8::try_from(self.areas.len()).expect("too many areas")),
                system: id,
                quadrant,
                def: side.area(quadrant).clone(),
            });
        }
        self.systems.push(PlacedSystem {
            id,
            tile: placement.tile.id.clone(),
            side: placement.side,
            rotation: placement.rotation % 4,
            pos: placement.pos,
            home: placement.tile.home.clone(),
        });
        id
    }

    fn relink(&mut self) {
        self.links = self
            .areas
            .iter()
            .map(|area| self.compute_links(area))
            .collect();
    }

    /// Ширина и высота прямоугольника, в который вписаны все системы поля (с клеткой
    /// `extra`, если она задана). Ноль на пустом поле.
    pub fn extent_with(&self, extra: Option<GridPos>) -> (u8, u8) {
        let cells: Vec<GridPos> = self.systems.iter().map(|s| s.pos).chain(extra).collect();
        let (Some(min_x), Some(max_x)) = (
            cells.iter().map(|p| p.x).min(),
            cells.iter().map(|p| p.x).max(),
        ) else {
            return (0, 0);
        };
        let min_y = cells.iter().map(|p| p.y).min().expect("not empty");
        let max_y = cells.iter().map(|p| p.y).max().expect("not empty");
        (max_x - min_x + 1, max_y - min_y + 1)
    }

    fn compute_links(&self, area: &Area) -> Vec<Link> {
        let mut links = Vec::new();
        for other in Quadrant::ALL {
            if area.quadrant.is_adjacent(other) {
                links.push(Link {
                    to: self.area_at(area.system, other),
                    border: None,
                });
            }
        }
        let pos = self.system(area.system).pos;
        for edge in Edge::ALL {
            let Some(across) = area.quadrant.across(edge) else {
                continue;
            };
            let Some(neighbour) = pos.step(edge).and_then(|p| self.system_at(p)) else {
                continue;
            };
            links.push(Link {
                to: self.area_at(neighbour, across),
                border: Some(pos.border(edge)),
            });
        }
        links.sort_by_key(|link| link.to);
        links
    }

    pub fn systems(&self) -> &[PlacedSystem] {
        &self.systems
    }

    pub fn areas(&self) -> &[Area] {
        &self.areas
    }

    pub fn system(&self, id: SystemId) -> &PlacedSystem {
        &self.systems[usize::from(id.0)]
    }

    pub fn area(&self, id: AreaId) -> &Area {
        &self.areas[usize::from(id.0)]
    }

    pub fn system_at(&self, pos: GridPos) -> Option<SystemId> {
        self.systems
            .iter()
            .find(|system| system.pos == pos)
            .map(|system| system.id)
    }

    pub fn system_by_tile(&self, tile: &str) -> Option<SystemId> {
        self.systems
            .iter()
            .find(|system| system.tile == tile)
            .map(|system| system.id)
    }

    /// Область системы в заданной четверти (после поворота).
    pub fn area_at(&self, system: SystemId, quadrant: Quadrant) -> AreaId {
        AreaId(system.0 * 4 + quadrant.index())
    }

    pub fn areas_of(&self, system: SystemId) -> impl Iterator<Item = &Area> {
        self.areas.iter().filter(move |area| area.system == system)
    }

    pub fn world_by_id(&self, world: &str) -> Option<AreaId> {
        self.areas
            .iter()
            .find(|area| area.world().is_some_and(|w| w.id == world))
            .map(|area| area.id)
    }

    /// Соседние области, включая соседей через границу систем, даже если там шторм.
    pub fn links(&self, area: AreaId) -> &[Link] {
        &self.links[usize::from(area.0)]
    }

    pub fn are_adjacent_areas(&self, a: AreaId, b: AreaId) -> bool {
        self.links(a).iter().any(|link| link.to == b)
    }

    /// Граница между двумя системами, если они соседние. Шторм соседства не отменяет.
    pub fn border_between(&self, a: SystemId, b: SystemId) -> Option<Border> {
        let (pa, pb) = (self.system(a).pos, self.system(b).pos);
        Edge::ALL
            .into_iter()
            .find(|&edge| pa.step(edge) == Some(pb))
            .map(|edge| pa.border(edge))
    }

    pub fn are_adjacent_systems(&self, a: SystemId, b: SystemId) -> bool {
        self.border_between(a, b).is_some()
    }

    /// Соседние системы по возрастанию номера.
    pub fn adjacent_systems(&self, system: SystemId) -> Vec<SystemId> {
        let pos = self.system(system).pos;
        let mut result: Vec<SystemId> = Edge::ALL
            .into_iter()
            .filter_map(|edge| pos.step(edge).and_then(|p| self.system_at(p)))
            .collect();
        result.sort();
        result
    }

    /// Все стороны систем, на которых может лежать шторм: общие границы и внешний край.
    pub fn borders(&self) -> BTreeSet<Border> {
        self.systems
            .iter()
            .flat_map(|system| Edge::ALL.map(|edge| system.pos.border(edge)))
            .collect()
    }

    pub fn storms(&self) -> &BTreeSet<Border> {
        &self.storms
    }

    pub fn has_storm(&self, border: Border) -> bool {
        self.storms.contains(&border)
    }

    /// Положить шторм. `false`, если такой стороны на поле нет или она уже занята.
    pub fn place_storm(&mut self, border: Border) -> bool {
        self.borders().contains(&border) && self.storms.insert(border)
    }

    /// Снять шторм. Нужен фазе обновления, когда шторм двигается.
    pub fn remove_storm(&mut self, border: Border) -> bool {
        self.storms.remove(&border)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::SystemCatalog;

    const TILES: &str = r#"
        [[tile]]
        id = "west"
        [tile.a]
        nw = { kind = "world", id = "w1", capacity = 2, materiel = 1 }
        ne = { kind = "void" }
        se = { kind = "world", id = "w2", capacity = 3, materiel = 1 }
        sw = { kind = "void" }
        [tile.b]
        nw = { kind = "world", id = "w3", capacity = 2 }
        ne = { kind = "world", id = "w4", capacity = 2 }
        se = { kind = "void" }
        sw = { kind = "void" }

        [[tile]]
        id = "east"
        [tile.a]
        nw = { kind = "world", id = "e1", capacity = 2, materiel = 1 }
        ne = { kind = "void" }
        se = { kind = "world", id = "e2", capacity = 3, materiel = 1 }
        sw = { kind = "void" }
        [tile.b]
        nw = { kind = "world", id = "e3", capacity = 2 }
        ne = { kind = "world", id = "e4", capacity = 2 }
        se = { kind = "void" }
        sw = { kind = "void" }
    "#;

    fn board() -> Board {
        let catalog = SystemCatalog::from_toml(TILES).unwrap();
        Board::new(&[
            Placement {
                tile: catalog.tile("west").unwrap(),
                side: Side::A,
                rotation: 0,
                pos: GridPos { x: 0, y: 0 },
            },
            Placement {
                tile: catalog.tile("east").unwrap(),
                side: Side::B,
                rotation: 1,
                pos: GridPos { x: 1, y: 0 },
            },
        ])
    }

    #[test]
    fn rotation_is_applied_to_areas() {
        let board = board();
        // Сторона b с поворотом на четверть: миры из nw и ne уходят в ne и se.
        let east = SystemId(1);
        assert_eq!(
            board
                .area(board.area_at(east, Quadrant::Ne))
                .world()
                .unwrap()
                .id,
            "e3"
        );
        assert_eq!(
            board
                .area(board.area_at(east, Quadrant::Se))
                .world()
                .unwrap()
                .id,
            "e4"
        );
        assert!(board.area(board.area_at(east, Quadrant::Nw)).is_void());
        assert_eq!(
            board.world_by_id("e4"),
            Some(board.area_at(east, Quadrant::Se))
        );
    }

    #[test]
    fn areas_link_inside_a_system_and_across_the_shared_border() {
        let board = board();
        let w1 = board.area_at(SystemId(0), Quadrant::Nw);
        let w_ne = board.area_at(SystemId(0), Quadrant::Ne);
        let w_se = board.area_at(SystemId(0), Quadrant::Se);
        let e_nw = board.area_at(SystemId(1), Quadrant::Nw);
        let e_sw = board.area_at(SystemId(1), Quadrant::Sw);

        assert!(board.are_adjacent_areas(w1, w_ne));
        // Диагональ не считается.
        assert!(!board.are_adjacent_areas(w1, w_se));
        // Через общую сторону систем: ne западной граничит с nw восточной.
        assert!(board.are_adjacent_areas(w_ne, e_nw));
        assert!(board.are_adjacent_areas(w_se, e_sw));
        assert!(!board.are_adjacent_areas(w_ne, e_sw));

        let link = board.links(w_ne).iter().find(|l| l.to == e_nw).unwrap();
        assert_eq!(link.border, Some(Border::Vertical { x: 1, y: 0 }));
        assert_eq!(
            board.border_between(SystemId(0), SystemId(1)),
            Some(Border::Vertical { x: 1, y: 0 })
        );
        assert_eq!(board.adjacent_systems(SystemId(0)), [SystemId(1)]);
    }

    #[test]
    fn storms_lie_on_existing_sides_only_once() {
        let mut board = board();
        // Две системы в ряд: 7 сторон (общая сторона считается одна).
        assert_eq!(board.borders().len(), 7);
        let shared = Border::Vertical { x: 1, y: 0 };
        assert!(board.place_storm(shared));
        assert!(!board.place_storm(shared));
        assert!(!board.place_storm(Border::Vertical { x: 5, y: 0 }));
        // Внешний край тоже годится.
        assert!(board.place_storm(Border::Horizontal { x: 0, y: 0 }));
        assert!(board.has_storm(shared));
        // Шторм не отменяет соседства.
        assert!(board.are_adjacent_systems(SystemId(0), SystemId(1)));
        assert!(board.remove_storm(shared));
    }

    #[test]
    fn shared_border_is_the_same_from_both_sides() {
        let a = GridPos { x: 0, y: 0 };
        let b = GridPos { x: 1, y: 0 };
        let c = GridPos { x: 0, y: 1 };
        assert_eq!(a.border(Edge::East), b.border(Edge::West));
        assert_eq!(a.border(Edge::South), c.border(Edge::North));
        assert_eq!(a.step(Edge::North), None);
    }
}
