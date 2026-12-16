//! Данные фракций: отряды, постройки, стартовые силы, жетоны приказов.
//!
//! Формат файла `content/factions.toml` и законы составления описаны в `docs/factions.md`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::ContentError;
use crate::economy::{AssetKind, MAX_ASSETS_PER_KIND, MAX_MATERIEL};
use crate::orders::OrderKind;
use crate::pieces::{StructureKind, UnitClass};

/// Наибольшее требование к уровню командования у отряда.
pub const MAX_UNIT_LEVEL: u8 = 3;
/// Жетонов приказов у каждой фракции.
pub const ORDER_TOKENS: u8 = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitDef {
    /// Идентификатор вида отряда. Он же ключ названия в файлах текстов.
    pub id: String,
    pub class: UnitClass,
    /// Требование к уровню командования.
    pub level: u8,
    /// Цена в снабжении.
    pub cost: u8,
    /// Нужен ли жетон кузни сверх цены.
    #[serde(default)]
    pub forge: bool,
    /// Боевая сила: сколько кубиков отряд даёт в бою и при орбитальном ударе.
    pub strength: u8,
    pub health: u8,
    pub morale: u8,
    /// Сколько фигурок этого вида есть у фракции.
    pub figures: u8,
}

/// Боевые характеристики бастиона.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BastionDef {
    pub strength: u8,
    pub health: u8,
    pub morale: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureCosts {
    pub bastion: u8,
    pub city: u8,
    pub factory: u8,
}

impl StructureCosts {
    pub fn of(&self, kind: StructureKind) -> u8 {
        match kind {
            StructureKind::Bastion => self.bastion,
            StructureKind::City => self.city,
            StructureKind::Factory => self.factory,
        }
    }
}

/// Стартовые силы. Жетоны ресурсов сразу идут в запас игрока, на поле не выставляются.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartDef {
    pub units: BTreeMap<String, u8>,
    #[serde(default)]
    pub structures: BTreeMap<StructureKind, u8>,
    #[serde(default)]
    pub assets: BTreeMap<AssetKind, u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactionDef {
    /// Идентификатор фракции, как в `content/systems.toml` и в файлах текстов.
    pub id: String,
    /// Снабжение в начале партии.
    pub materiel: u8,
    /// Жетонов целей у фракции.
    pub objective_tokens: u8,
    /// Маркеров контроля построек: столько построек фракция может держать одновременно.
    pub control_markers: u8,
    /// Сколько жетонов приказов каждого вида.
    pub orders: BTreeMap<OrderKind, u8>,
    pub structure_costs: StructureCosts,
    pub bastion: BastionDef,
    #[serde(rename = "unit")]
    pub units: Vec<UnitDef>,
    pub start: StartDef,
    /// Способность фракции на втором шаге приказа господства.
    #[serde(default)]
    pub dominate: Option<DominateAbility>,
}

/// Одна ступень замены: отряд вида `from` заменяется отрядом вида `to` из запаса.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromotionStep {
    pub from: String,
    pub to: String,
}

/// Способность фракции при господстве. Описание правил в `docs/factions.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ability", rename_all = "snake_case", deny_unknown_fields)]
pub enum DominateAbility {
    /// Заплатить снабжение и заменить один свой отряд активной системы на отряд следующей
    /// ступени из запаса. Новый отряд встаёт в строй.
    Promote {
        materiel: u8,
        steps: Vec<PromotionStep>,
    },
    /// Переместить один свой отряд заданного вида с мира активной системы на свой или
    /// ничей мир соседней системы.
    Relocate { unit: String },
    /// Перенести один свой отряд с мира активной системы на любой свой мир поля. Шторма
    /// это не касается: это не перемещение по полю.
    Transfer,
    /// Купить один наземный отряд по обычным правилам покупки (цена, уровень командования,
    /// кузня, тайник) и поставить его на свой мир активной системы без фабрики.
    FieldAssembly,
}

impl FactionDef {
    pub fn unit(&self, id: &str) -> Option<&UnitDef> {
        self.units.iter().find(|unit| unit.id == id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactionCatalog {
    #[serde(rename = "faction")]
    factions: Vec<FactionDef>,
}

impl FactionCatalog {
    /// Разобрать данные фракций из текста TOML и проверить их.
    pub fn from_toml(text: &str) -> Result<Self, ContentError> {
        let catalog: FactionCatalog =
            toml::from_str(text).map_err(|error| ContentError::Parse {
                file: "factions",
                message: error.to_string(),
            })?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn factions(&self) -> &[FactionDef] {
        &self.factions
    }

    pub fn faction(&self, id: &str) -> Option<&FactionDef> {
        self.factions.iter().find(|faction| faction.id == id)
    }

    fn validate(&self) -> Result<(), ContentError> {
        let mut faction_ids = BTreeSet::new();
        let mut unit_ids = BTreeSet::new();
        for faction in &self.factions {
            let invalid = |reason: String| ContentError::Faction {
                faction: faction.id.clone(),
                reason,
            };
            if faction.id.is_empty() || !faction_ids.insert(faction.id.as_str()) {
                return Err(invalid("empty or duplicate faction id".into()));
            }
            if faction.materiel > MAX_MATERIEL {
                return Err(invalid(format!("starting materiel above {MAX_MATERIEL}")));
            }
            let tokens: u32 = faction.orders.values().map(|&n| u32::from(n)).sum();
            if tokens != u32::from(ORDER_TOKENS) || faction.orders.len() != OrderKind::ALL.len() {
                return Err(invalid(format!(
                    "a faction needs {ORDER_TOKENS} order tokens of all four kinds"
                )));
            }
            if faction.bastion.health == 0 {
                return Err(invalid("bastion health must be positive".into()));
            }
            for unit in &faction.units {
                if unit.id.is_empty() || !unit_ids.insert(unit.id.as_str()) {
                    return Err(invalid(format!("empty or duplicate unit id `{}`", unit.id)));
                }
                if unit.level > MAX_UNIT_LEVEL || unit.health == 0 || unit.figures == 0 {
                    return Err(invalid(format!(
                        "unit `{}` needs level 0..={MAX_UNIT_LEVEL}, positive health and figures",
                        unit.id
                    )));
                }
            }
            validate_roster(faction).map_err(invalid)?;
            validate_start(faction).map_err(invalid)?;
            validate_ability(faction).map_err(invalid)?;
        }
        Ok(())
    }
}

/// Шесть видов отрядов: четыре наземных и два корабля; на уровнях 0 и 2 по наземному
/// отряду и кораблю, на уровнях 1 и 3 по одному наземному.
fn validate_roster(faction: &FactionDef) -> Result<(), String> {
    let mut roster: Vec<(u8, UnitClass)> = faction
        .units
        .iter()
        .map(|unit| (unit.level, unit.class))
        .collect();
    roster.sort();
    let expected = [
        (0, UnitClass::Ground),
        (0, UnitClass::Ship),
        (1, UnitClass::Ground),
        (2, UnitClass::Ground),
        (2, UnitClass::Ship),
        (3, UnitClass::Ground),
    ];
    if roster != expected {
        return Err(format!(
            "unit roster by level and class is {roster:?}, expected {expected:?}"
        ));
    }
    Ok(())
}

fn validate_ability(faction: &FactionDef) -> Result<(), String> {
    let ground = |id: &str| {
        faction
            .unit(id)
            .filter(|unit| unit.class == UnitClass::Ground)
            .map(|_| ())
            .ok_or_else(|| format!("dominate ability needs own ground unit `{id}`"))
    };
    match &faction.dominate {
        None => Ok(()),
        Some(DominateAbility::Promote { materiel, steps }) => {
            if *materiel > MAX_MATERIEL || steps.is_empty() {
                return Err("promotion needs steps and a sane price".into());
            }
            for step in steps {
                ground(&step.from)?;
                ground(&step.to)?;
                if step.from == step.to {
                    return Err(format!("promotion of `{}` into itself", step.from));
                }
            }
            Ok(())
        }
        Some(DominateAbility::Relocate { unit }) => ground(unit),
        Some(DominateAbility::Transfer | DominateAbility::FieldAssembly) => Ok(()),
    }
}

fn validate_start(faction: &FactionDef) -> Result<(), String> {
    for (id, &count) in &faction.start.units {
        let unit = faction
            .unit(id)
            .ok_or_else(|| format!("starting forces name unknown unit `{id}`"))?;
        if count == 0 || count > unit.figures {
            return Err(format!(
                "starting forces have {count} of `{id}`, figures: {}",
                unit.figures
            ));
        }
    }
    for (&kind, &count) in &faction.start.structures {
        if count == 0 || count > faction.control_markers || count > kind.supply() {
            return Err(format!("starting forces have {count} of {kind:?}"));
        }
    }
    for (&kind, &count) in &faction.start.assets {
        if count == 0 || count > MAX_ASSETS_PER_KIND {
            return Err(format!("starting forces have {count} {kind:?} tokens"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
        [[faction]]
        id = "test"
        materiel = 6
        objective_tokens = 6
        control_markers = 9
        orders = { advance = 2, deploy = 2, dominate = 2, strategize = 2 }
        structure_costs = { bastion = 2, city = 3, factory = 2 }
        bastion = { strength = 2, health = 3, morale = 2 }

        [[faction.unit]]
        id = "g0"
        class = "ground"
        level = 0
        cost = 2
        strength = 1
        health = 2
        morale = 2
        figures = 8

        [[faction.unit]]
        id = "s0"
        class = "ship"
        level = 0
        cost = 2
        strength = 2
        health = 2
        morale = 2
        figures = 4

        [[faction.unit]]
        id = "g1"
        class = "ground"
        level = 1
        cost = 3
        strength = 2
        health = 3
        morale = 3
        figures = 6

        [[faction.unit]]
        id = "g2"
        class = "ground"
        level = 2
        cost = 4
        strength = 3
        health = 4
        morale = 3
        figures = 4

        [[faction.unit]]
        id = "s2"
        class = "ship"
        level = 2
        cost = 5
        forge = true
        strength = 4
        health = 5
        morale = 4
        figures = 3

        [[faction.unit]]
        id = "g3"
        class = "ground"
        level = 3
        cost = 5
        forge = true
        strength = 3
        health = 5
        morale = 4
        figures = 2

        [faction.start]
        units = { g0 = 4, g1 = 1, s0 = 1 }
        structures = { factory = 1 }
    "#;

    fn error_after(replace: &str, with: &str) -> String {
        assert!(VALID.contains(replace), "fixture has no `{replace}`");
        FactionCatalog::from_toml(&VALID.replacen(replace, with, 1))
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn parses_a_valid_faction() {
        let catalog = FactionCatalog::from_toml(VALID).unwrap();
        let faction = catalog.faction("test").unwrap();
        assert_eq!(faction.units.len(), 6);
        let ship = faction.unit("s2").unwrap();
        assert!(ship.forge);
        assert_eq!(ship.class, UnitClass::Ship);
        assert!(!faction.unit("g1").unwrap().forge);
        assert_eq!(faction.orders[&OrderKind::Strategize], 2);
        assert_eq!(faction.structure_costs.of(StructureKind::City), 3);
        assert_eq!(faction.start.units["g0"], 4);
    }

    #[test]
    fn needs_eight_order_tokens() {
        assert!(error_after("deploy = 2", "deploy = 3").contains("order tokens"));
        assert!(error_after(", strategize = 2", "").contains("order tokens"));
    }

    #[test]
    fn needs_the_standard_roster() {
        assert!(error_after("level = 3", "level = 2").contains("roster"));
        assert!(error_after(r#"class = "ship""#, r#"class = "ground""#).contains("roster"));
    }

    #[test]
    fn rejects_starting_forces_beyond_figures_or_unknown() {
        assert!(error_after("g0 = 4", "g0 = 9").contains("starting forces"));
        assert!(error_after("g0 = 4", "x9 = 1").contains("unknown unit"));
    }

    #[test]
    fn rejects_unknown_fields_and_bad_values() {
        assert!(error_after("figures = 8", "figures = 8, speed = 2").contains("parse"));
        assert!(error_after("materiel = 6", "materiel = 15").contains("materiel"));
        assert!(error_after("level = 3", "level = 4").contains("level"));
    }

    #[test]
    fn unit_ids_are_unique_across_factions() {
        let second = VALID.replacen(r#"id = "test""#, r#"id = "other""#, 1);
        let both = format!("{VALID}\n{second}");
        assert!(
            FactionCatalog::from_toml(&both)
                .unwrap_err()
                .to_string()
                .contains("duplicate unit id")
        );
    }

    #[test]
    fn dominate_ability_must_name_own_ground_units() {
        let promote = "\n[faction.dominate]\nability = \"promote\"\nmateriel = 1\nsteps = [{ from = \"g0\", to = \"g1\" }]\n";
        FactionCatalog::from_toml(&format!("{VALID}{promote}")).unwrap();
        for bad in [
            promote.replace("to = \"g1\"", "to = \"s0\""),
            promote.replace("to = \"g1\"", "to = \"g0\""),
            promote.replace("to = \"g1\"", "to = \"nobody\""),
            "\n[faction.dominate]\nability = \"relocate\"\nunit = \"s0\"\n".to_owned(),
        ] {
            assert!(
                FactionCatalog::from_toml(&format!("{VALID}{bad}")).is_err(),
                "{bad}"
            );
        }
        let relocate = "\n[faction.dominate]\nability = \"relocate\"\nunit = \"g0\"\n";
        FactionCatalog::from_toml(&format!("{VALID}{relocate}")).unwrap();
    }
}
