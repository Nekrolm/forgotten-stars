//! Проверки содержимого каталога систем из `content/`.
//!
//! Здесь закреплены правила составления набора из `docs/systems.md`: состав, бюджеты дохода
//! и вместимости, наличие названий на обоих языках.

use std::collections::BTreeSet;

use stars_core::system::{Side, SideDef, SystemCatalog, TileDef};

const SYSTEMS: &str = include_str!("../../../content/systems.toml");
const TEXT_EN: &str = include_str!("../../../content/text/en.toml");
const TEXT_RU: &str = include_str!("../../../content/text/ru.toml");

/// Фракции из `docs/setting.md`.
const FACTIONS: [&str; 4] = ["wardens", "choir", "remnant", "clans"];
/// Фракция, у которой в домашней системе два мира вместо трёх.
const TWO_WORLD_HOME: &str = "remnant";
/// Нейтральных систем должно хватать на партию вчетвером: по две на игрока.
const MIN_NEUTRAL_TILES: usize = 8;

fn catalog() -> SystemCatalog {
    SystemCatalog::from_toml(SYSTEMS).expect("каталог систем должен разбираться и быть корректным")
}

fn sides(tile: &TileDef) -> [&SideDef; 2] {
    [tile.side(Side::A), tile.side(Side::B)]
}

fn capacity(side: &SideDef) -> u8 {
    side.worlds().map(|(_, world)| world.capacity).sum()
}

fn world_names(text: &str) -> BTreeSet<String> {
    let table: toml::Table = text
        .parse()
        .expect("файл текстов должен быть корректным TOML");
    let worlds = table
        .get("world")
        .and_then(toml::Value::as_table)
        .expect("в файле текстов должна быть таблица [world]");
    for (id, name) in worlds {
        let name = name.as_str().unwrap_or_default();
        assert!(!name.trim().is_empty(), "у мира {id} пустое название");
    }
    worlds.keys().cloned().collect()
}

#[test]
fn every_faction_has_a_home_system() {
    let catalog = catalog();
    for faction in FACTIONS {
        assert!(
            catalog.home_tile(faction).is_some(),
            "нет домашней системы фракции {faction}"
        );
    }
    let homes = catalog
        .tiles()
        .iter()
        .filter(|tile| tile.home.is_some())
        .count();
    assert_eq!(homes, FACTIONS.len(), "лишние домашние системы");
}

#[test]
fn home_systems_have_three_worlds_except_one_faction() {
    let catalog = catalog();
    for faction in FACTIONS {
        let tile = catalog.home_tile(faction).expect("домашняя система");
        let expected = if faction == TWO_WORLD_HOME { 2 } else { 3 };
        for side in sides(tile) {
            assert_eq!(
                side.worlds().count(),
                expected,
                "число миров в домашней системе {faction}"
            );
        }
    }
}

#[test]
fn home_sides_share_one_budget() {
    let catalog = catalog();
    for faction in FACTIONS {
        let tile = catalog.home_tile(faction).expect("домашняя система");
        for side in sides(tile) {
            assert_eq!(side.materiel(), 3, "доход домашней системы {faction}");
            let capacity = capacity(side);
            let expected = if faction == TWO_WORLD_HOME {
                5..=6
            } else {
                6..=8
            };
            assert!(
                expected.contains(&capacity),
                "вместимость домашней системы {faction}: {capacity}"
            );
        }
    }
}

#[test]
fn neutral_pool_is_large_enough() {
    let count = catalog().neutral_tiles().count();
    assert!(
        count >= MIN_NEUTRAL_TILES,
        "нейтральных систем {count}, нужно не меньше {MIN_NEUTRAL_TILES}"
    );
}

#[test]
fn neutral_sides_stay_within_budget() {
    let catalog = catalog();
    for tile in catalog.neutral_tiles() {
        for side in sides(tile) {
            let materiel = side.materiel();
            assert!(
                (2..=3).contains(&materiel),
                "доход стороны системы {}: {materiel}",
                tile.id
            );
            let capacity = capacity(side);
            assert!(
                (4..=6).contains(&capacity),
                "вместимость стороны системы {}: {capacity}",
                tile.id
            );
        }
    }
}

#[test]
fn every_world_is_worth_holding() {
    // Мир без дохода обязан давать значок ресурса, иначе за него незачем воевать.
    let catalog = catalog();
    for tile in catalog.tiles() {
        for side in sides(tile) {
            for (_, world) in side.worlds() {
                assert!(
                    world.materiel > 0 || world.asset.is_some(),
                    "мир {} не даёт ни дохода, ни ресурса",
                    world.id
                );
            }
        }
    }
}

#[test]
fn every_world_is_named_in_both_languages() {
    let catalog = catalog();
    let ids: BTreeSet<String> = catalog
        .tiles()
        .iter()
        .flat_map(sides)
        .flat_map(|side| side.worlds().map(|(_, world)| world.id.clone()))
        .collect();
    assert_eq!(ids, world_names(TEXT_EN), "английские названия миров");
    assert_eq!(ids, world_names(TEXT_RU), "русские названия миров");
}
