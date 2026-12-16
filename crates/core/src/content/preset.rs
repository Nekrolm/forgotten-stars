//! Готовые раскладки партии из `content/setups.toml`.
//!
//! Раскладка описывает итог подготовки партии: где лежат системы, стартовые силы, цели
//! и штормы. Полная процедура подготовки по правилам (этап M3) будет приводить к тому же
//! описанию через решения игроков, поэтому сборка партии из раскладки в `crate::setup`
//! останется общей.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{ContentError, FactionCatalog};
use crate::board::{AreaId, Board, GridPos, Placement};
use crate::pieces::{StructureKind, UnitClass};
use crate::player::{MAX_PLAYERS, MIN_PLAYERS};
use crate::system::{Edge, Quadrant, Side, SystemCatalog};

/// Сколько жетонов целей каждый игрок отдаёт каждому сопернику.
pub const OBJECTIVES_PER_OPPONENT: usize = 2;
/// Систем у каждого игрока: домашняя и две нейтральные.
pub const SYSTEMS_PER_PLAYER: usize = 3;

/// Предельный размер поля (короткая и длинная сторона) для числа игроков.
pub fn board_limits(players: usize) -> (u8, u8) {
    match players {
        2 => (2, 3),
        3 => (3, 3),
        _ => (3, 4),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemPlacementDef {
    pub tile: String,
    pub side: Side,
    #[serde(default)]
    pub rotation: u8,
    pub x: u8,
    pub y: u8,
}

/// Область: система по идентификатору тайла и четверть после поворота.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaRef {
    pub tile: String,
    pub quadrant: Quadrant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForcesDef {
    pub faction: String,
    pub area: AreaRef,
    #[serde(default)]
    pub units: BTreeMap<String, u8>,
    #[serde(default)]
    pub structures: Vec<StructureKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectiveDef {
    /// Фракция, которая собирает этот жетон.
    pub faction: String,
    pub world: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StormDef {
    pub tile: String,
    pub edge: Edge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupDef {
    pub id: String,
    /// Фракции, для которых составлена раскладка.
    pub factions: Vec<String>,
    #[serde(rename = "system")]
    pub systems: Vec<SystemPlacementDef>,
    /// Стартовые силы. Фракция без единой записи получает расстановку по умолчанию в своей
    /// домашней системе, см. [`complete`].
    #[serde(default)]
    pub forces: Vec<ForcesDef>,
    #[serde(rename = "objective")]
    pub objectives: Vec<ObjectiveDef>,
    #[serde(rename = "storm")]
    pub storms: Vec<StormDef>,
}

impl SetupDef {
    /// Построить поле раскладки без штормов. Раскладка должна быть проверена.
    pub fn board(&self, systems: &SystemCatalog) -> Board {
        let placements: Vec<Placement<'_>> = self
            .systems
            .iter()
            .map(|placed| Placement {
                tile: systems.tile(&placed.tile).expect("validated setup"),
                side: placed.side,
                rotation: placed.rotation,
                pos: GridPos {
                    x: placed.x,
                    y: placed.y,
                },
            })
            .collect();
        Board::new(&placements)
    }

    /// Раскладка для другого набора фракций того же размера. Фракции раскладки, которых
    /// нет в наборе, по порядку заменяются недостающими фракциями набора: домашняя система
    /// заменённой фракции уступает место домашней системе новой (та же сторона, поворот
    /// и место на поле), стартовые силы новой фракции расставляются по её данным, жетоны
    /// целей и шторм остаются на своих местах и переходят к ней. Для того же набора
    /// фракций раскладка не меняется.
    pub fn for_factions(
        &self,
        wanted: &[String],
        systems: &SystemCatalog,
        factions: &FactionCatalog,
    ) -> Result<SetupDef, String> {
        if wanted.len() != self.factions.len() {
            return Err(format!(
                "{} factions, the setup is made for {}",
                wanted.len(),
                self.factions.len()
            ));
        }
        let leaving: Vec<&String> = self
            .factions
            .iter()
            .filter(|faction| !wanted.contains(faction))
            .collect();
        let coming: Vec<&String> = wanted
            .iter()
            .filter(|faction| !self.factions.contains(faction))
            .collect();
        if leaving.is_empty() {
            return Ok(self.clone());
        }
        let swap: BTreeMap<&str, &str> = leaving
            .iter()
            .zip(&coming)
            .map(|(old, new)| (old.as_str(), new.as_str()))
            .collect();
        let rename = |faction: &str| swap.get(faction).copied().unwrap_or(faction).to_owned();
        let mut setup = self.clone();
        setup.factions = self.factions.iter().map(|f| rename(f)).collect();
        // Миры с местом для цели в порядке четвертей после поворота.
        let slots = |tile: &crate::system::TileDef, side: Side, rotation: u8| -> Vec<String> {
            let side = tile.side(side).rotated(rotation);
            side.worlds()
                .filter(|(_, world)| world.objective)
                .map(|(_, world)| world.id.clone())
                .collect()
        };
        let mut moved_worlds: BTreeMap<String, String> = BTreeMap::new();
        for placed in &mut setup.systems {
            let old_tile = systems.tile(&placed.tile);
            let home = old_tile.and_then(|tile| tile.home.clone());
            if let Some(new) = home.as_deref().and_then(|old| swap.get(old)) {
                let new_tile = systems
                    .home_tile(new)
                    .ok_or_else(|| format!("no home system of `{new}`"))?;
                // Цели на мирах прежней домашней системы переходят на места для целей новой.
                let before = slots(old_tile.expect("home"), placed.side, placed.rotation);
                let after = slots(new_tile, Side::A, placed.rotation);
                moved_worlds.extend(before.into_iter().zip(after));
                placed.tile = new_tile.id.clone();
                // Сторона a: так выкладываются домашние системы в готовых раскладках.
                placed.side = Side::A;
            }
        }
        for objective in &mut setup.objectives {
            if let Some(world) = moved_worlds.get(&objective.world) {
                objective.world = world.clone();
            }
        }
        setup
            .forces
            .retain(|forces| !swap.contains_key(forces.faction.as_str()));
        for objective in &mut setup.objectives {
            objective.faction = rename(&objective.faction);
        }
        let board = setup.board(systems);
        for &new in swap.values() {
            let faction = factions
                .faction(new)
                .ok_or_else(|| format!("unknown faction `{new}`"))?;
            let tile = &systems.home_tile(new).expect("checked above").id;
            setup.forces.extend(starting_forces(&board, tile, faction)?);
        }
        check(&setup, systems, factions)?;
        Ok(setup)
    }

    /// Найти область на поле этой раскладки.
    pub fn resolve(board: &Board, area: &AreaRef) -> Option<AreaId> {
        board
            .system_by_tile(&area.tile)
            .map(|system| board.area_at(system, area.quadrant))
    }
}

/// Стартовые силы фракции в её домашней системе: постройки на самые вместительные миры,
/// наземные отряды (старшие первыми) на миры по вместимости, начиная с мира с постройкой,
/// корабли в пустоты.
fn starting_forces(
    board: &Board,
    tile: &str,
    faction: &crate::content::FactionDef,
) -> Result<Vec<ForcesDef>, String> {
    let system = board
        .system_by_tile(tile)
        .ok_or_else(|| format!("home system `{tile}` is not on the board"))?;
    let mut worlds: Vec<&crate::board::Area> = board
        .areas_of(system)
        .filter(|area| area.is_world())
        .collect();
    // Устойчивая сортировка: при равной вместимости порядок четвертей сохраняется.
    worlds.sort_by_key(|area| std::cmp::Reverse(area.base_capacity()));
    let voids: Vec<&crate::board::Area> = board
        .areas_of(system)
        .filter(|area| area.is_void())
        .collect();
    let mut forces: Vec<ForcesDef> = Vec::new();
    let entry = |area: &crate::board::Area, forces: &mut Vec<ForcesDef>| -> usize {
        if let Some(index) = forces.iter().position(|f| f.area.quadrant == area.quadrant) {
            return index;
        }
        forces.push(ForcesDef {
            faction: faction.id.clone(),
            area: AreaRef {
                tile: tile.to_owned(),
                quadrant: area.quadrant,
            },
            units: BTreeMap::new(),
            structures: Vec::new(),
        });
        forces.len() - 1
    };
    let mut next_world = 0;
    for (&kind, &count) in &faction.start.structures {
        for _ in 0..count {
            let area = worlds
                .get(next_world)
                .ok_or("not enough worlds for the starting structures")?;
            next_world += 1;
            let index = entry(area, &mut forces);
            forces[index].structures.push(kind);
        }
    }
    let mut units: Vec<&crate::content::UnitDef> = faction
        .start
        .units
        .keys()
        .filter_map(|id| faction.unit(id))
        .collect();
    units.sort_by_key(|unit| std::cmp::Reverse(unit.level));
    for unit in units {
        let areas: &[&crate::board::Area] = if unit.class == UnitClass::Ship {
            &voids
        } else {
            &worlds
        };
        for _ in 0..faction.start.units[&unit.id] {
            let area = areas
                .iter()
                .find(|area| {
                    let placed: u8 = forces
                        .iter()
                        .filter(|f| f.area.quadrant == area.quadrant)
                        .flat_map(|f| f.units.values())
                        .sum();
                    placed < area.base_capacity()
                })
                .ok_or_else(|| format!("no room for the starting `{}`", unit.id))?;
            let index = entry(area, &mut forces);
            *forces[index].units.entry(unit.id.clone()).or_default() += 1;
        }
    }
    Ok(forces)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetupFile {
    setup: Vec<SetupDef>,
}

pub(super) fn parse(text: &str) -> Result<Vec<SetupDef>, ContentError> {
    let file: SetupFile = toml::from_str(text).map_err(|error| ContentError::Parse {
        file: "setups",
        message: error.to_string(),
    })?;
    let mut ids = BTreeSet::new();
    for setup in &file.setup {
        if setup.id.is_empty() || !ids.insert(setup.id.as_str()) {
            return Err(ContentError::Setup {
                setup: setup.id.clone(),
                reason: "empty or duplicate setup id".into(),
            });
        }
    }
    Ok(file.setup)
}

/// Дополнить раскладку: фракции без единой записи сил получают расстановку по умолчанию
/// в своей домашней системе (см. [`starting_forces`]). Раскладке на троих и четверых так
/// не нужно перечислять силы вручную.
pub(super) fn complete(
    setup: &mut SetupDef,
    systems: &SystemCatalog,
    factions: &FactionCatalog,
) -> Result<(), ContentError> {
    let error = |reason: String| ContentError::Setup {
        setup: setup.id.clone(),
        reason,
    };
    let missing: Vec<String> = setup
        .factions
        .iter()
        .filter(|faction| !setup.forces.iter().any(|f| &f.faction == *faction))
        .cloned()
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    for placed in &setup.systems {
        if systems.tile(&placed.tile).is_none() {
            return Err(error(format!("unknown tile `{}`", placed.tile)));
        }
    }
    let mut positions = BTreeSet::new();
    if !setup
        .systems
        .iter()
        .all(|placed| positions.insert((placed.x, placed.y)))
    {
        return Err(error("two systems in one cell".into()));
    }
    let board = setup.board(systems);
    let mut added = Vec::new();
    for id in &missing {
        let faction = factions
            .faction(id)
            .ok_or_else(|| error(format!("unknown faction `{id}`")))?;
        let tile = &systems
            .home_tile(id)
            .ok_or_else(|| error(format!("no home system of `{id}`")))?
            .id;
        added.extend(starting_forces(&board, tile, faction).map_err(error)?);
    }
    setup.forces.extend(added);
    Ok(())
}

pub(super) fn validate(
    setup: &SetupDef,
    systems: &SystemCatalog,
    factions: &FactionCatalog,
) -> Result<(), ContentError> {
    check(setup, systems, factions).map_err(|reason| ContentError::Setup {
        setup: setup.id.clone(),
        reason,
    })
}

fn check(
    setup: &SetupDef,
    systems: &SystemCatalog,
    factions: &FactionCatalog,
) -> Result<(), String> {
    let players = setup.factions.len();
    if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&players) {
        return Err(format!(
            "{players} factions, expected {MIN_PLAYERS}..={MAX_PLAYERS}"
        ));
    }
    let mut seen = BTreeSet::new();
    for faction in &setup.factions {
        if factions.faction(faction).is_none() || !seen.insert(faction) {
            return Err(format!("unknown or repeated faction `{faction}`"));
        }
    }
    check_systems(setup, systems)?;
    let board = setup.board(systems);
    check_forces(setup, &board, factions)?;
    check_objectives(setup, &board)?;
    check_storms(setup, &board)
}

fn check_systems(setup: &SetupDef, systems: &SystemCatalog) -> Result<(), String> {
    let players = setup.factions.len();
    if setup.systems.len() != players * SYSTEMS_PER_PLAYER {
        return Err(format!(
            "{} systems, expected {} for {players} players",
            setup.systems.len(),
            players * SYSTEMS_PER_PLAYER
        ));
    }
    let mut tiles = BTreeSet::new();
    let mut positions = BTreeSet::new();
    let mut homes = BTreeSet::new();
    for placed in &setup.systems {
        let tile = systems
            .tile(&placed.tile)
            .ok_or_else(|| format!("unknown tile `{}`", placed.tile))?;
        if !tiles.insert(&placed.tile) {
            return Err(format!("tile `{}` is used twice", placed.tile));
        }
        if placed.rotation >= 4 {
            return Err(format!(
                "tile `{}` has rotation {}",
                placed.tile, placed.rotation
            ));
        }
        if !positions.insert(GridPos {
            x: placed.x,
            y: placed.y,
        }) {
            return Err(format!("two systems at ({}, {})", placed.x, placed.y));
        }
        if let Some(home) = &tile.home {
            if !setup.factions.contains(home) {
                return Err(format!("home system of `{home}`, who does not play"));
            }
            homes.insert(home.clone());
        }
    }
    if homes.len() != players {
        return Err("every faction needs its home system".into());
    }
    // Поле должно уместиться в предельный размер и быть связным.
    let width = positions.iter().map(|p| p.x).max().unwrap_or(0) + 1;
    let height = positions.iter().map(|p| p.y).max().unwrap_or(0) + 1;
    let (short, long) = board_limits(players);
    if width.min(height) > short || width.max(height) > long {
        return Err(format!("board {width}×{height} exceeds {short}×{long}"));
    }
    let start = *positions.first().expect("at least two systems");
    let mut reached = BTreeSet::from([start]);
    let mut frontier = vec![start];
    while let Some(pos) = frontier.pop() {
        for edge in Edge::ALL {
            if let Some(next) = pos.step(edge)
                && positions.contains(&next)
                && reached.insert(next)
            {
                frontier.push(next);
            }
        }
    }
    if reached.len() != positions.len() {
        return Err("systems do not form one connected board".into());
    }
    Ok(())
}

fn check_forces(setup: &SetupDef, board: &Board, factions: &FactionCatalog) -> Result<(), String> {
    // Сколько чего выставлено: по фракциям и областям.
    let mut units: BTreeMap<&str, BTreeMap<String, u8>> = BTreeMap::new();
    let mut structures: BTreeMap<&str, BTreeMap<StructureKind, u8>> = BTreeMap::new();
    let mut per_area: BTreeMap<AreaId, (&str, u8, usize)> = BTreeMap::new();
    for forces in &setup.forces {
        let faction = factions
            .faction(&forces.faction)
            .filter(|_| setup.factions.contains(&forces.faction))
            .ok_or_else(|| {
                format!(
                    "forces of a faction that does not play: `{}`",
                    forces.faction
                )
            })?;
        let area_id = SetupDef::resolve(board, &forces.area)
            .ok_or_else(|| format!("forces on unknown tile `{}`", forces.area.tile))?;
        let area = board.area(area_id);
        let entry = per_area.entry(area_id).or_insert((&faction.id, 0, 0));
        if entry.0 != faction.id {
            return Err(format!(
                "two factions start in the same area of `{}`",
                forces.area.tile
            ));
        }
        for (id, &count) in &forces.units {
            let unit = faction
                .unit(id)
                .ok_or_else(|| format!("unknown unit `{id}` of `{}`", faction.id))?;
            if (unit.class == UnitClass::Ship) != area.is_void() {
                return Err(format!("unit `{id}` is placed in the wrong kind of area"));
            }
            *units
                .entry(&faction.id)
                .or_default()
                .entry(id.clone())
                .or_default() += count;
            entry.1 += count;
        }
        for &kind in &forces.structures {
            if !area.is_world() {
                return Err("a structure must stand on a world".into());
            }
            *structures
                .entry(&faction.id)
                .or_default()
                .entry(kind)
                .or_default() += 1;
            entry.2 += 1;
        }
    }
    for (&area_id, &(_, count, built)) in &per_area {
        let area = board.area(area_id);
        if count > area.base_capacity() {
            return Err(format!(
                "starting forces exceed the capacity of area {}",
                area_id.0
            ));
        }
        if built > 1 {
            return Err(format!("more than one structure in area {}", area_id.0));
        }
    }
    for id in &setup.factions {
        let faction = factions.faction(id).expect("checked above");
        let placed_units = units.remove(id.as_str()).unwrap_or_default();
        let placed_structures = structures.remove(id.as_str()).unwrap_or_default();
        if placed_units != faction.start.units || placed_structures != faction.start.structures {
            return Err(format!("forces of `{id}` differ from its starting forces"));
        }
    }
    Ok(())
}

fn check_objectives(setup: &SetupDef, board: &Board) -> Result<(), String> {
    let mut worlds = BTreeSet::new();
    let mut per_system = BTreeSet::new();
    let mut per_faction: BTreeMap<&str, usize> = BTreeMap::new();
    for objective in &setup.objectives {
        if !setup.factions.contains(&objective.faction) {
            return Err(format!(
                "objective of `{}`, who does not play",
                objective.faction
            ));
        }
        let area = board
            .world_by_id(&objective.world)
            .ok_or_else(|| format!("objective on unknown world `{}`", objective.world))?;
        let has_slot = board
            .area(area)
            .world()
            .is_some_and(|world| world.objective);
        if !has_slot || !worlds.insert(area) {
            return Err(format!(
                "world `{}` has no free objective slot",
                objective.world
            ));
        }
        if !per_system.insert((board.area(area).system, &objective.faction)) {
            return Err(format!(
                "two objectives of `{}` in one system",
                objective.faction
            ));
        }
        *per_faction.entry(&objective.faction).or_default() += 1;
    }
    let expected = OBJECTIVES_PER_OPPONENT * (setup.factions.len() - 1);
    for faction in &setup.factions {
        let count = per_faction.get(faction.as_str()).copied().unwrap_or(0);
        if count != expected {
            return Err(format!(
                "{count} objectives of `{faction}`, expected {expected}"
            ));
        }
    }
    Ok(())
}

fn check_storms(setup: &SetupDef, board: &Board) -> Result<(), String> {
    if setup.storms.len() != setup.factions.len() {
        return Err("every player places exactly one storm".into());
    }
    let mut borders = BTreeSet::new();
    for storm in &setup.storms {
        let system = board
            .system_by_tile(&storm.tile)
            .ok_or_else(|| format!("storm on unknown tile `{}`", storm.tile))?;
        if !borders.insert(board.system(system).pos.border(storm.edge)) {
            return Err("two storms on one border".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentError, builtin};

    fn error_after(replace: &str, with: &str) -> String {
        assert!(
            builtin::SETUPS.contains(replace),
            "no `{replace}` in setups"
        );
        let text = builtin::SETUPS.replacen(replace, with, 1);
        match Content::from_toml(
            builtin::SYSTEMS,
            builtin::FACTIONS,
            &text,
            builtin::EVENTS,
            builtin::COMBAT_CARDS,
            builtin::ORDER_UPGRADES,
        ) {
            Err(ContentError::Setup { reason, .. }) => reason,
            other => panic!("expected a setup error, got {other:?}"),
        }
    }

    #[test]
    fn builtin_setups_are_valid() {
        let content = Content::builtin().unwrap();
        assert!(content.setup("duel").is_some());
    }

    #[test]
    fn starting_forces_must_match_the_faction_sheet() {
        assert!(
            error_after("units = { watcher = 2 }", "units = { watcher = 1 }").contains("differ")
        );
        assert!(error_after(r#"structures = ["factory"]"#, "").contains("differ"));
    }

    #[test]
    fn starting_forces_respect_capacity_and_area_kind() {
        // Мир вместимости 2 не вмещает трёх отрядов.
        assert!(
            error_after("units = { watcher = 2 }", "units = { watcher = 3 }").contains("capacity")
        );
        assert!(
            error_after(
                r#"quadrant = "sw" }
units = { lantern_frigate = 1 }"#,
                r#"quadrant = "nw" }
units = { lantern_frigate = 1 }"#
            )
            .contains("wrong kind")
        );
    }

    #[test]
    fn objectives_follow_the_placement_rules() {
        // Мир без места для цели.
        assert!(error_after(r#"world = "wyndral""#, r#"world = "osselun""#).contains("slot"));
        // Две цели одной фракции в одной системе.
        assert!(error_after(r#"world = "praxum""#, r#"world = "xerith""#).contains("one system"));
        // Одна цель на мир.
        assert!(error_after(r#"world = "praxum""#, r#"world = "jurmund""#).contains("slot"));
    }

    #[test]
    fn board_must_fit_and_be_connected() {
        assert!(error_after("x = 2\ny = 1", "x = 3\ny = 1").contains("exceeds"));
        assert!(error_after("x = 2\ny = 0", "x = 2\ny = 2").contains("exceeds"));
        assert!(error_after("x = 1\ny = 1", "x = 1\ny = 0").contains("two systems"));
    }

    #[test]
    fn storms_one_per_player_on_distinct_borders() {
        // Восточная сторона n01 и западная сторона n02 — одна и та же граница.
        let error = error_after(
            "tile = \"n03\"\nedge = \"east\"",
            "tile = \"n02\"\nedge = \"west\"",
        );
        assert!(error.contains("two storms"), "{error}");
    }
}
