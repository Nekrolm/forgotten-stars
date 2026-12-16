//! Каталог систем: описания тайлов, из которых собирается сектор.
//!
//! Система квадратная и делится на четыре области по четвертям. У нейтральной системы
//! на каждой стороне тайла два мира и две пустоты: на стороне A миры стоят по диагонали,
//! на стороне B рядом. У домашней системы миров два или три. Мест для жетонов целей
//! на каждой стороне ровно два, каждое на своём мире.
//!
//! Набор систем собственный и шире оригинального, см. `docs/systems.md`.

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::economy::AssetKind;

/// Вместимость пустоты одинакова везде.
pub const VOID_CAPACITY: u8 = 3;
/// Миров на стороне нейтрального тайла. Это же наименьшее число миров домашнего.
pub const NEUTRAL_WORLDS: usize = 2;
/// Наибольшее число миров на стороне домашнего тайла.
pub const MAX_HOME_WORLDS: usize = 3;
/// Мест для жетонов целей на каждой стороне любого тайла.
pub const OBJECTIVE_SLOTS_PER_SIDE: usize = 2;
pub const MIN_WORLD_CAPACITY: u8 = 1;
pub const MAX_WORLD_CAPACITY: u8 = 4;
pub const MAX_WORLD_MATERIEL: u8 = 2;

/// Четверть системы. Порядок в [`Quadrant::ALL`] идёт по часовой стрелке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quadrant {
    Nw,
    Ne,
    Se,
    Sw,
}

/// Сторона системы, по которой она граничит с соседней.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    North,
    East,
    South,
    West,
}

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::North, Edge::East, Edge::South, Edge::West];
}

impl Quadrant {
    pub const ALL: [Quadrant; 4] = [Quadrant::Nw, Quadrant::Ne, Quadrant::Se, Quadrant::Sw];

    /// Номер четверти по часовой стрелке от северо-западной.
    pub fn index(self) -> u8 {
        match self {
            Quadrant::Nw => 0,
            Quadrant::Ne => 1,
            Quadrant::Se => 2,
            Quadrant::Sw => 3,
        }
    }

    fn from_index(index: u8) -> Self {
        Self::ALL[usize::from(index % 4)]
    }

    /// Соседство внутри одной системы: общая граница есть у четвертей, идущих подряд по кругу.
    /// Четверти по диагонали соединены только через место для приказов и соседними не считаются.
    pub fn is_adjacent(self, other: Quadrant) -> bool {
        (self.index() + 4 - other.index()) % 2 == 1
    }

    /// Четверть после поворота системы на `turns` четвертей оборота по часовой стрелке.
    pub fn rotated(self, turns: u8) -> Quadrant {
        Self::from_index(self.index() + turns % 4)
    }

    pub fn touches(self, edge: Edge) -> bool {
        matches!(
            (self, edge),
            (Quadrant::Nw | Quadrant::Ne, Edge::North)
                | (Quadrant::Ne | Quadrant::Se, Edge::East)
                | (Quadrant::Se | Quadrant::Sw, Edge::South)
                | (Quadrant::Sw | Quadrant::Nw, Edge::West)
        )
    }

    /// Четверть соседней системы, которая граничит с этой четвертью через сторону `edge`.
    /// `None`, если эта четверть к стороне не примыкает.
    pub fn across(self, edge: Edge) -> Option<Quadrant> {
        if !self.touches(edge) {
            return None;
        }
        Some(match (self, edge) {
            (Quadrant::Nw, Edge::North) | (Quadrant::Se, Edge::East) => Quadrant::Sw,
            (Quadrant::Ne, Edge::North) | (Quadrant::Sw, Edge::West) => Quadrant::Se,
            (Quadrant::Ne, Edge::East) | (Quadrant::Sw, Edge::South) => Quadrant::Nw,
            _ => Quadrant::Ne,
        })
    }
}

/// Значок ресурса на мире: что игрок получает с него приказом господства.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetIcon {
    Forge,
    Cache,
    Reinforcement,
    /// Жетон любого вида на выбор игрока.
    Any,
}

impl AssetIcon {
    /// Вид жетона, если значок не оставляет выбора.
    pub fn fixed(self) -> Option<AssetKind> {
        match self {
            AssetIcon::Forge => Some(AssetKind::Forge),
            AssetIcon::Cache => Some(AssetKind::Cache),
            AssetIcon::Reinforcement => Some(AssetKind::Reinforcement),
            AssetIcon::Any => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldDef {
    /// Идентификатор мира. По нему же берётся название из текстов.
    pub id: String,
    /// Сколько отрядов одного игрока помещается на мире.
    pub capacity: u8,
    /// Доход снабжения в фазе обновления.
    #[serde(default)]
    pub materiel: u8,
    #[serde(default)]
    pub asset: Option<AssetIcon>,
    /// Есть ли на мире место для жетона цели. По умолчанию есть.
    #[serde(default = "yes")]
    pub objective: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AreaDef {
    Void,
    World(WorldDef),
}

impl AreaDef {
    pub fn capacity(&self) -> u8 {
        match self {
            AreaDef::Void => VOID_CAPACITY,
            AreaDef::World(world) => world.capacity,
        }
    }

    pub fn world(&self) -> Option<&WorldDef> {
        match self {
            AreaDef::Void => None,
            AreaDef::World(world) => Some(world),
        }
    }
}

/// Одна сторона тайла: четыре области по четвертям.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideDef {
    pub nw: AreaDef,
    pub ne: AreaDef,
    pub se: AreaDef,
    pub sw: AreaDef,
}

impl SideDef {
    pub fn area(&self, quadrant: Quadrant) -> &AreaDef {
        match quadrant {
            Quadrant::Nw => &self.nw,
            Quadrant::Ne => &self.ne,
            Quadrant::Se => &self.se,
            Quadrant::Sw => &self.sw,
        }
    }

    pub fn worlds(&self) -> impl Iterator<Item = (Quadrant, &WorldDef)> {
        Quadrant::ALL
            .into_iter()
            .filter_map(|q| self.area(q).world().map(|world| (q, world)))
    }

    /// Суммарный доход снабжения со всех миров стороны.
    pub fn materiel(&self) -> u8 {
        self.worlds().map(|(_, world)| world.materiel).sum()
    }

    /// Сторона после поворота на `turns` четвертей оборота по часовой стрелке.
    pub fn rotated(&self, turns: u8) -> SideDef {
        let at = |target: Quadrant| self.area(target.rotated(4 - turns % 4)).clone();
        SideDef {
            nw: at(Quadrant::Nw),
            ne: at(Quadrant::Ne),
            se: at(Quadrant::Se),
            sw: at(Quadrant::Sw),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Миры по диагонали.
    A,
    /// Миры рядом, в один ряд или столбец.
    B,
}

/// Двусторонний тайл системы.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileDef {
    pub id: String,
    /// Идентификатор фракции, если это её домашняя система.
    #[serde(default)]
    pub home: Option<String>,
    pub a: SideDef,
    pub b: SideDef,
}

impl TileDef {
    pub fn side(&self, side: Side) -> &SideDef {
        match side {
            Side::A => &self.a,
            Side::B => &self.b,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemCatalog {
    #[serde(rename = "tile")]
    tiles: Vec<TileDef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    Parse(String),
    EmptyId,
    DuplicateTile(String),
    DuplicateWorld(String),
    DuplicateHome(String),
    /// Недопустимое число миров: у нейтральной системы их два, у домашней два или три.
    WorldCount {
        tile: String,
        side: Side,
        count: usize,
    },
    /// Мест для жетонов целей на стороне не два.
    ObjectiveCount {
        tile: String,
        side: Side,
        count: usize,
    },
    /// Два мира стоят не так, как положено стороне: на A по диагонали, на B рядом.
    WorldLayout {
        tile: String,
        side: Side,
    },
    CapacityOutOfRange {
        world: String,
        capacity: u8,
    },
    MaterielOutOfRange {
        world: String,
        materiel: u8,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::Parse(message) => write!(f, "cannot parse system catalog: {message}"),
            CatalogError::EmptyId => write!(f, "a tile or world has an empty id"),
            CatalogError::DuplicateTile(id) => write!(f, "duplicate tile id `{id}`"),
            CatalogError::DuplicateWorld(id) => write!(f, "duplicate world id `{id}`"),
            CatalogError::DuplicateHome(faction) => {
                write!(f, "faction `{faction}` has more than one home tile")
            }
            CatalogError::WorldCount { tile, side, count } => write!(
                f,
                "tile `{tile}` side {side:?} has {count} worlds: a neutral tile needs \
                 {NEUTRAL_WORLDS}, a home tile {NEUTRAL_WORLDS} to {MAX_HOME_WORLDS}"
            ),
            CatalogError::ObjectiveCount { tile, side, count } => write!(
                f,
                "tile `{tile}` side {side:?} has {count} objective slots, \
                 expected {OBJECTIVE_SLOTS_PER_SIDE}"
            ),
            CatalogError::WorldLayout { tile, side } => write!(
                f,
                "tile `{tile}` side {side:?}: two worlds must be diagonal on side A \
                 and adjacent on side B"
            ),
            CatalogError::CapacityOutOfRange { world, capacity } => write!(
                f,
                "world `{world}` has capacity {capacity}, allowed {MIN_WORLD_CAPACITY}..={MAX_WORLD_CAPACITY}"
            ),
            CatalogError::MaterielOutOfRange { world, materiel } => write!(
                f,
                "world `{world}` has materiel {materiel}, allowed 0..={MAX_WORLD_MATERIEL}"
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

impl SystemCatalog {
    /// Разобрать каталог из текста TOML и проверить его.
    pub fn from_toml(text: &str) -> Result<Self, CatalogError> {
        let catalog: SystemCatalog =
            toml::from_str(text).map_err(|error| CatalogError::Parse(error.to_string()))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn tiles(&self) -> &[TileDef] {
        &self.tiles
    }

    pub fn tile(&self, id: &str) -> Option<&TileDef> {
        self.tiles.iter().find(|tile| tile.id == id)
    }

    pub fn home_tile(&self, faction: &str) -> Option<&TileDef> {
        self.tiles
            .iter()
            .find(|tile| tile.home.as_deref() == Some(faction))
    }

    pub fn neutral_tiles(&self) -> impl Iterator<Item = &TileDef> {
        self.tiles.iter().filter(|tile| tile.home.is_none())
    }

    fn validate(&self) -> Result<(), CatalogError> {
        let mut tile_ids = HashSet::new();
        let mut world_ids = HashSet::new();
        let mut homes = HashSet::new();

        for tile in &self.tiles {
            if tile.id.is_empty() {
                return Err(CatalogError::EmptyId);
            }
            if !tile_ids.insert(tile.id.as_str()) {
                return Err(CatalogError::DuplicateTile(tile.id.clone()));
            }
            if let Some(faction) = &tile.home
                && !homes.insert(faction.as_str())
            {
                return Err(CatalogError::DuplicateHome(faction.clone()));
            }

            for side in [Side::A, Side::B] {
                let worlds: Vec<_> = tile.side(side).worlds().collect();
                let max_worlds = if tile.home.is_some() {
                    MAX_HOME_WORLDS
                } else {
                    NEUTRAL_WORLDS
                };
                if !(NEUTRAL_WORLDS..=max_worlds).contains(&worlds.len()) {
                    return Err(CatalogError::WorldCount {
                        tile: tile.id.clone(),
                        side,
                        count: worlds.len(),
                    });
                }
                let objectives = worlds.iter().filter(|(_, world)| world.objective).count();
                if objectives != OBJECTIVE_SLOTS_PER_SIDE {
                    return Err(CatalogError::ObjectiveCount {
                        tile: tile.id.clone(),
                        side,
                        count: objectives,
                    });
                }
                if worlds.len() == NEUTRAL_WORLDS
                    && worlds[0].0.is_adjacent(worlds[1].0) != (side == Side::B)
                {
                    return Err(CatalogError::WorldLayout {
                        tile: tile.id.clone(),
                        side,
                    });
                }
                for (_, world) in worlds {
                    if world.id.is_empty() {
                        return Err(CatalogError::EmptyId);
                    }
                    if !world_ids.insert(world.id.as_str()) {
                        return Err(CatalogError::DuplicateWorld(world.id.clone()));
                    }
                    if !(MIN_WORLD_CAPACITY..=MAX_WORLD_CAPACITY).contains(&world.capacity) {
                        return Err(CatalogError::CapacityOutOfRange {
                            world: world.id.clone(),
                            capacity: world.capacity,
                        });
                    }
                    if world.materiel > MAX_WORLD_MATERIEL {
                        return Err(CatalogError::MaterielOutOfRange {
                            world: world.id.clone(),
                            materiel: world.materiel,
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
        [[tile]]
        id = "t1"
        home = "wardens"
        [tile.a]
        nw = { kind = "world", id = "alpha", capacity = 3, materiel = 2 }
        ne = { kind = "void" }
        se = { kind = "world", id = "beta", capacity = 2, materiel = 1, asset = "forge" }
        sw = { kind = "void" }
        [tile.b]
        nw = { kind = "world", id = "gamma", capacity = 1 }
        ne = { kind = "world", id = "delta", capacity = 4, asset = "any" }
        se = { kind = "void" }
        sw = { kind = "void" }
    "#;

    fn error_after(replace: &str, with: &str) -> CatalogError {
        assert!(VALID.contains(replace), "fixture has no `{replace}`");
        SystemCatalog::from_toml(&VALID.replacen(replace, with, 1)).unwrap_err()
    }

    #[test]
    fn parses_a_valid_catalog() {
        let catalog = SystemCatalog::from_toml(VALID).unwrap();
        let tile = catalog.home_tile("wardens").unwrap();
        assert_eq!(tile.id, "t1");
        assert_eq!(catalog.neutral_tiles().count(), 0);

        let beta = tile.a.se.world().unwrap();
        assert_eq!((beta.capacity, beta.materiel), (2, 1));
        assert_eq!(beta.asset, Some(AssetIcon::Forge));
        assert_eq!(tile.a.materiel(), 3);
        // Доход и значок можно не указывать.
        let gamma = tile.b.nw.world().unwrap();
        assert_eq!((gamma.materiel, gamma.asset), (0, None));
        assert_eq!(tile.a.ne.capacity(), VOID_CAPACITY);
    }

    /// Фикстура без строки `home`: тот же тайл как нейтральный.
    fn neutral() -> String {
        assert!(VALID.contains("home = \"wardens\"\n"));
        VALID.replacen("home = \"wardens\"\n", "", 1)
    }

    const VOID_NE: &str = r#"ne = { kind = "void" }"#;
    const THIRD_WORLD: &str =
        r#"ne = { kind = "world", id = "x", capacity = 1, objective = false }"#;

    #[test]
    fn home_tile_may_have_three_worlds_but_neutral_may_not() {
        let home = VALID.replacen(VOID_NE, THIRD_WORLD, 1);
        let catalog = SystemCatalog::from_toml(&home).unwrap();
        assert_eq!(catalog.tiles()[0].a.worlds().count(), 3);

        let neutral = neutral().replacen(VOID_NE, THIRD_WORLD, 1);
        assert!(matches!(
            SystemCatalog::from_toml(&neutral).unwrap_err(),
            CatalogError::WorldCount {
                side: Side::A,
                count: 3,
                ..
            }
        ));
    }

    #[test]
    fn every_side_has_exactly_two_objective_slots() {
        // Третий мир с местом для цели даёт три места.
        let with_slot = THIRD_WORLD.replace(", objective = false", "");
        assert!(matches!(
            error_after(VOID_NE, &with_slot),
            CatalogError::ObjectiveCount {
                side: Side::A,
                count: 3,
                ..
            }
        ));
        // Мир без места для цели на стороне из двух миров оставляет одно место.
        assert!(matches!(
            error_after(
                "capacity = 3, materiel = 2",
                "capacity = 3, objective = false"
            ),
            CatalogError::ObjectiveCount {
                side: Side::A,
                count: 1,
                ..
            }
        ));
    }

    #[test]
    fn rejects_single_world_side() {
        let error = error_after(
            r#"nw = { kind = "world", id = "alpha", capacity = 3, materiel = 2 }"#,
            r#"nw = { kind = "void" }"#,
        );
        assert!(matches!(
            error,
            CatalogError::WorldCount {
                side: Side::A,
                count: 1,
                ..
            }
        ));
    }

    #[test]
    fn side_a_must_be_diagonal_and_side_b_adjacent() {
        // Сторона A: переносим мир из se в ne, миры оказываются рядом.
        let moved = VALID
            .replacen(r#"ne = { kind = "void" }"#, r#"ne = { kind = "world", id = "beta", capacity = 2 }"#, 1)
            .replacen(
                r#"se = { kind = "world", id = "beta", capacity = 2, materiel = 1, asset = "forge" }"#,
                r#"se = { kind = "void" }"#,
                1,
            );
        assert!(matches!(
            SystemCatalog::from_toml(&moved).unwrap_err(),
            CatalogError::WorldLayout { side: Side::A, .. }
        ));

        // Сторона B: переносим мир из ne в se, миры оказываются по диагонали.
        let moved = VALID
            .replacen(r#"ne = { kind = "world", id = "delta", capacity = 4, asset = "any" }"#, r#"ne = { kind = "void" }"#, 1)
            .replacen("se = { kind = \"void\" }\n        sw = { kind = \"void\" }\n    ", "se = { kind = \"world\", id = \"delta\", capacity = 4 }\n        sw = { kind = \"void\" }\n    ", 1);
        assert!(matches!(
            SystemCatalog::from_toml(&moved).unwrap_err(),
            CatalogError::WorldLayout { side: Side::B, .. }
        ));
    }

    #[test]
    fn rejects_duplicate_world_ids() {
        assert_eq!(
            error_after(r#"id = "gamma""#, r#"id = "alpha""#),
            CatalogError::DuplicateWorld("alpha".into())
        );
    }

    #[test]
    fn rejects_out_of_range_values() {
        assert!(matches!(
            error_after("capacity = 3", "capacity = 5"),
            CatalogError::CapacityOutOfRange { capacity: 5, .. }
        ));
        assert!(matches!(
            error_after("capacity = 3", "capacity = 0"),
            CatalogError::CapacityOutOfRange { capacity: 0, .. }
        ));
        assert!(matches!(
            error_after("materiel = 2", "materiel = 3"),
            CatalogError::MaterielOutOfRange { materiel: 3, .. }
        ));
    }

    #[test]
    fn rejects_unknown_fields_and_bad_syntax() {
        assert!(matches!(
            error_after("capacity = 3", "capacity = 3, moons = 2"),
            CatalogError::Parse(_)
        ));
        assert!(matches!(
            error_after(r#"asset = "forge""#, r#"asset = "gold""#),
            CatalogError::Parse(_)
        ));
    }

    #[test]
    fn rejects_second_home_for_a_faction() {
        let second = VALID
            .replace(r#"id = "t1""#, r#"id = "t2""#)
            .replace("alpha", "alpha2")
            .replace("beta", "beta2")
            .replace("gamma", "gamma2")
            .replace("delta", "delta2");
        let both = format!("{VALID}\n{second}");
        assert_eq!(
            SystemCatalog::from_toml(&both).unwrap_err(),
            CatalogError::DuplicateHome("wardens".into())
        );
    }

    #[test]
    fn only_quadrants_sharing_a_border_are_adjacent() {
        use Quadrant::{Ne, Nw, Se, Sw};
        for (a, b) in [(Nw, Ne), (Ne, Se), (Se, Sw), (Sw, Nw)] {
            assert!(a.is_adjacent(b) && b.is_adjacent(a), "{a:?} {b:?}");
        }
        for (a, b) in [(Nw, Se), (Ne, Sw)] {
            assert!(!a.is_adjacent(b) && !b.is_adjacent(a), "{a:?} {b:?}");
        }
        assert!(Quadrant::ALL.into_iter().all(|q| !q.is_adjacent(q)));
    }

    #[test]
    fn quadrants_border_the_mirrored_quadrant_of_the_neighbour() {
        use Quadrant::{Ne, Nw, Se, Sw};
        assert_eq!(Ne.across(Edge::East), Some(Nw));
        assert_eq!(Se.across(Edge::East), Some(Sw));
        assert_eq!(Nw.across(Edge::North), Some(Sw));
        assert_eq!(Ne.across(Edge::North), Some(Se));
        assert_eq!(Sw.across(Edge::South), Some(Nw));
        assert_eq!(Se.across(Edge::South), Some(Ne));
        assert_eq!(Nw.across(Edge::West), Some(Ne));
        assert_eq!(Sw.across(Edge::West), Some(Se));
        assert_eq!(Nw.across(Edge::East), None);
        assert_eq!(Se.across(Edge::North), None);
    }

    #[test]
    fn rotation_moves_areas_clockwise() {
        let catalog = SystemCatalog::from_toml(VALID).unwrap();
        let side = &catalog.tiles()[0].a;
        assert_eq!(Quadrant::Nw.rotated(1), Quadrant::Ne);
        assert_eq!(Quadrant::Sw.rotated(1), Quadrant::Nw);

        let turned = side.rotated(1);
        assert_eq!(turned.ne.world().unwrap().id, "alpha");
        assert_eq!(turned.sw.world().unwrap().id, "beta");
        assert_eq!(turned.nw, AreaDef::Void);
        assert_eq!(side.rotated(4), *side);
        assert_eq!(side.rotated(1).rotated(3), *side);
    }
}
