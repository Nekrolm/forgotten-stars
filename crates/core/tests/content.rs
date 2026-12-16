//! Проверки содержимого `content/`.
//!
//! Здесь закреплены правила составления набора систем из `docs/systems.md` (состав, бюджеты
//! дохода и вместимости), правила данных фракций из `docs/factions.md` и наличие названий
//! на обоих языках.

use std::collections::BTreeSet;

use stars_core::content::{Content, builtin};
use stars_core::economy::AssetKind;
use stars_core::orders::OrderKind;
use stars_core::pieces::StructureKind;
use stars_core::system::{Side, SideDef, SystemCatalog, TileDef};

const SYSTEMS: &str = builtin::SYSTEMS;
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

/// Ключи таблицы `[section]` файла текстов. Пустых названий быть не должно.
fn names(text: &str, section: &str) -> BTreeSet<String> {
    let table: toml::Table = text
        .parse()
        .expect("файл текстов должен быть корректным TOML");
    let entries = table
        .get(section)
        .and_then(toml::Value::as_table)
        .unwrap_or_else(|| panic!("в файле текстов должна быть таблица [{section}]"));
    for (id, name) in entries {
        let name = name.as_str().unwrap_or_default();
        assert!(!name.trim().is_empty(), "у {section}.{id} пустое название");
    }
    entries.keys().cloned().collect()
}

fn world_names(text: &str) -> BTreeSet<String> {
    names(text, "world")
}

/// Идентификатор так, как он записан в данных: `snake_case` через serde.
fn key(value: impl serde::Serialize) -> String {
    serde_json::to_value(value)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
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

#[test]
fn all_content_loads_and_cross_checks() {
    let content = Content::builtin().expect("данные игры должны загружаться");
    assert_eq!(content.factions().len(), 4, "в игре четыре фракции");
    assert!(content.setup("duel").is_some());
}

#[test]
fn factions_and_units_are_named_in_both_languages() {
    let content = Content::builtin().unwrap();
    for text in [TEXT_EN, TEXT_RU] {
        let factions = names(text, "faction");
        let units = names(text, "unit");
        for faction in content.factions() {
            assert!(
                factions.contains(&faction.id),
                "нет названия фракции {}",
                faction.id
            );
            for unit in &faction.units {
                assert!(units.contains(&unit.id), "нет названия отряда {}", unit.id);
            }
        }
        let all_units: BTreeSet<String> = content
            .factions()
            .iter()
            .flat_map(|f| f.units.iter().map(|u| u.id.clone()))
            .collect();
        assert_eq!(units, all_units, "лишние названия отрядов");
    }
}

#[test]
fn rule_terms_are_named_in_both_languages() {
    for text in [TEXT_EN, TEXT_RU] {
        let structures: BTreeSet<String> = StructureKind::ALL.into_iter().map(key).collect();
        assert_eq!(names(text, "structure"), structures);
        let orders: BTreeSet<String> = OrderKind::ALL.into_iter().map(key).collect();
        assert_eq!(names(text, "order"), orders);
        let assets: BTreeSet<String> = AssetKind::ALL.into_iter().map(key).collect();
        assert_eq!(names(text, "asset"), assets);
    }
}

#[test]
fn factions_follow_their_sheets() {
    let content = Content::builtin().unwrap();
    // Фигурок и стартовых кораблей по листам фракций.
    let expected = [
        ("wardens", 27, 1),
        ("choir", 27, 1),
        ("remnant", 24, 2),
        ("clans", 27, 0),
    ];
    for (id, total, start_ships) in expected {
        let faction = content.faction(id).unwrap();
        assert_eq!(faction.materiel, 6, "стартовое снабжение {}", faction.id);
        let figures: u32 = faction.units.iter().map(|u| u32::from(u.figures)).sum();
        assert_eq!(figures, total, "фигурок у {}", faction.id);
        assert_eq!(
            faction.start.structures.get(&StructureKind::Factory),
            Some(&1)
        );
        let ships: u32 = faction
            .start
            .units
            .iter()
            .filter(|(id, _)| {
                faction.unit(id).unwrap().class == stars_core::pieces::UnitClass::Ship
            })
            .map(|(_, &n)| u32::from(n))
            .sum();
        assert_eq!(ships, start_ships, "стартовых кораблей у {}", faction.id);
    }
}

#[test]
fn figure_supply_matches_the_components() {
    use stars_core::pieces::UnitClass::{Ground, Ship};
    // Число фигурок по видам из docs/factions.md: наземные уровней 0-3, корабли уровней 0 и 2.
    let expected = [
        ("wardens", [6, 6, 6, 3, 3, 3]),
        ("choir", [9, 6, 3, 3, 3, 3]),
        ("remnant", [6, 3, 3, 3, 6, 3]),
        ("clans", [9, 6, 3, 3, 3, 3]),
    ];
    let content = Content::builtin().unwrap();
    for (id, counts) in expected {
        let faction = content.faction(id).unwrap();
        let kinds = [
            (Ground, 0),
            (Ground, 1),
            (Ground, 2),
            (Ground, 3),
            (Ship, 0),
            (Ship, 2),
        ];
        for ((class, level), count) in kinds.into_iter().zip(counts) {
            let unit = faction
                .units
                .iter()
                .find(|u| u.class == class && u.level == level)
                .unwrap();
            assert_eq!(unit.figures, count, "фигурок `{}` у {id}", unit.id);
        }
    }
}

#[test]
fn event_cards_and_abilities_are_named_and_described_in_both_languages() {
    let content = Content::builtin().unwrap();
    let cards: BTreeSet<String> = content
        .events()
        .cards()
        .iter()
        .map(|card| card.id.0.clone())
        .collect();
    let factions: BTreeSet<String> = content
        .factions()
        .iter()
        .filter(|f| f.dominate.is_some())
        .map(|f| f.id.clone())
        .collect();
    for text in [TEXT_EN, TEXT_RU] {
        assert_eq!(names(text, "event"), cards, "названия карт событий");
        assert_eq!(names(text, "event_text"), cards, "тексты карт событий");
        assert_eq!(names(text, "ability"), factions, "названия способностей");
        assert_eq!(names(text, "ability_text"), factions, "тексты способностей");
    }
}

#[test]
fn starter_factions_have_an_ability_and_four_tactics_and_four_schemes() {
    let content = Content::builtin().unwrap();
    for faction in content.factions() {
        assert!(faction.dominate.is_some(), "способность {}", faction.id);
        let deck: Vec<_> = content.events().deck_of(&faction.id).collect();
        assert_eq!(deck.len(), stars_core::content::EVENT_DECK_SIZE);
        assert!(deck.iter().all(|card| card.effect.is_some()));
        let schemes = deck
            .iter()
            .filter(|card| card.kind == stars_core::content::EventCardKind::Scheme)
            .count();
        assert_eq!(schemes, 4, "замыслов у {}", faction.id);
    }
}

#[test]
fn combat_cards_are_named_and_described_in_both_languages() {
    let content = Content::builtin().unwrap();
    let cards: BTreeSet<String> = content
        .combat_cards()
        .cards()
        .iter()
        .map(|card| card.id.0.clone())
        .collect();
    for text in [TEXT_EN, TEXT_RU] {
        assert_eq!(names(text, "combat_card"), cards, "названия боевых карт");
        assert_eq!(names(text, "combat_card_text"), cards, "тексты боевых карт");
    }
}

#[test]
fn starter_factions_have_five_basic_and_nine_upgrade_combat_cards() {
    let content = Content::builtin().unwrap();
    for faction in content.factions() {
        let cards: Vec<_> = content.combat_cards().of_faction(&faction.id).collect();
        let basic = cards.iter().filter(|card| !card.is_upgrade()).count();
        assert_eq!(basic, 5, "базовых карт у {}", faction.id);
        assert_eq!(cards.len() - basic, 9, "улучшений у {}", faction.id);
        assert!(cards.iter().all(|card| card.copies == 2));
        assert_eq!(
            content.combat_cards().deck_of(&faction.id).len(),
            stars_core::content::COMBAT_DECK_SIZE
        );
    }
}

#[test]
fn starter_factions_have_five_order_upgrades_named_in_both_languages() {
    let content = Content::builtin().unwrap();
    let ids: BTreeSet<String> = content
        .order_upgrades()
        .upgrades()
        .iter()
        .map(|upgrade| upgrade.id.0.clone())
        .collect();
    for faction in content.factions() {
        let count = content.order_upgrades().of_faction(&faction.id).count();
        assert_eq!(count, 5, "улучшений приказов у {}", faction.id);
    }
    for text in [TEXT_EN, TEXT_RU] {
        assert_eq!(
            names(text, "order_upgrade"),
            ids,
            "названия улучшений приказов"
        );
        assert_eq!(
            names(text, "order_upgrade_text"),
            ids,
            "тексты улучшений приказов"
        );
    }
}

/// Строка из таблицы файла текстов.
fn text_of(text: &str, section: &str, key: &str) -> String {
    let table: toml::Table = text.parse().expect("файл текстов — корректный TOML");
    table[section][key]
        .as_str()
        .unwrap_or_else(|| panic!("нет текста {section}.{key}"))
        .to_owned()
}

#[test]
fn every_combat_card_has_a_short_text_in_both_languages() {
    let content = Content::builtin().unwrap();
    let cards: BTreeSet<String> = content
        .combat_cards()
        .cards()
        .iter()
        .map(|card| card.id.0.clone())
        .collect();
    for text in [TEXT_EN, TEXT_RU] {
        assert_eq!(names(text, "combat_card_short"), cards, "короткие тексты");
    }
}

/// Полный текст боевой карты: общая способность и способность отряда через « / », перед
/// двоеточием — перечень нужных отрядов их точными названиями в порядке `unit.requires`.
/// Клиент заменяет перечень значками отрядов, поэтому формат обязателен.
#[test]
fn combat_card_texts_name_the_required_units() {
    let content = Content::builtin().unwrap();
    for text in [TEXT_EN, TEXT_RU] {
        for card in content.combat_cards().cards() {
            let id = &card.id.0;
            let full = text_of(text, "combat_card_text", id);
            let has_general = !card.general.is_empty();
            let Some(unit) = &card.unit else {
                assert!(!full.contains(" / "), "{id}: без отряда нет второй части");
                continue;
            };
            let unit_part = if has_general {
                let (_, rest) = full
                    .split_once(" / ")
                    .unwrap_or_else(|| panic!("{id}: нет разделителя « / »: {full}"));
                rest.to_owned()
            } else {
                assert!(!full.contains(" / "), "{id}: без общей способности");
                full.clone()
            };
            let (list, _) = unit_part
                .split_once(": ")
                .unwrap_or_else(|| panic!("{id}: нет перечня отрядов: {unit_part}"));
            let list = list.to_lowercase();
            let mut from = 0;
            for kind in &unit.requires {
                let name = if kind == "bastion" {
                    text_of(text, "structure", kind)
                } else {
                    text_of(text, "unit", kind)
                }
                .to_lowercase();
                let at = list[from..]
                    .find(&name)
                    .unwrap_or_else(|| panic!("{id}: в «{list}» нет «{name}» по порядку"));
                from += at + name.len();
            }
        }
    }
}

/// Метки значков граней (`[offence]` и т. п.) в коротких текстах одинаковы в обоих языках.
#[test]
fn icon_marks_match_between_languages() {
    let marks = |text: &str| -> Vec<String> {
        let mut found: Vec<String> = text
            .split('[')
            .skip(1)
            .filter_map(|part| part.split_once(']').map(|(mark, _)| mark.to_owned()))
            .collect();
        found.sort();
        found
    };
    let content = Content::builtin().unwrap();
    for card in content.combat_cards().cards() {
        let id = &card.id.0;
        let en = marks(&text_of(TEXT_EN, "combat_card_short", id));
        let ru = marks(&text_of(TEXT_RU, "combat_card_short", id));
        assert_eq!(en, ru, "метки значков в {id}");
        for mark in en {
            assert!(
                ["offence", "defence", "morale"].contains(&mark.as_str()),
                "неизвестная метка [{mark}] в {id}"
            );
        }
    }
}

/// Библия мира `docs/setting.md` называет всё так же, как файлы текстов: у каждого
/// идентификатора фракции, способности, отряда, карты, улучшения и мира есть строка
/// с русским названием перед `(`идентификатор`` и английским названием в той же строке.
#[test]
fn setting_names_match_the_texts() {
    let setting = include_str!("../../../docs/setting.md");
    let ru: toml::Table = TEXT_RU.parse().unwrap();
    let en: toml::Table = TEXT_EN.parse().unwrap();
    let mut missing = Vec::new();
    for table in [
        "faction",
        "ability",
        "unit",
        "combat_card",
        "order_upgrade",
        "event",
        "world",
    ] {
        let ru_names = ru[table].as_table().unwrap();
        for (id, ru_name) in ru_names {
            let ru_name = ru_name.as_str().unwrap();
            let en_name = en[table][id.as_str()].as_str().unwrap();
            let found = setting.lines().any(|line| {
                (line.contains(&format!("{ru_name} (`{id}`"))
                    || line.contains(&format!("{ru_name} / {en_name} (`{id}`")))
                    && line.contains(en_name)
            });
            if !found {
                missing.push(format!("{table}.{id}: {ru_name} / {en_name}"));
            }
        }
    }
    assert!(missing.is_empty(), "нет в docs/setting.md: {missing:#?}");
}

/// У каждого отряда есть строка образа для справочника фракции в обоих языках.
#[test]
fn every_unit_has_a_blurb_in_both_languages() {
    let content = Content::builtin().unwrap();
    let units: BTreeSet<String> = content
        .factions()
        .iter()
        .flat_map(|faction| faction.units.iter().map(|unit| unit.id.clone()))
        .collect();
    for text in [TEXT_EN, TEXT_RU] {
        assert_eq!(names(text, "unit_blurb"), units, "образы отрядов");
    }
}
