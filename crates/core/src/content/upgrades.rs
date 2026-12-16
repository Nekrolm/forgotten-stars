//! Улучшения приказов: постоянные карты игрока, которые меняют исполнение одного вида
//! приказа. Каждое применяется не чаще раза за раунд, в том числе в раунд покупки.
//!
//! Формат файла `content/order_upgrades.toml` описан в `docs/factions.md`. Способность
//! улучшения — вариант [`OrderUpgradeEffect`]; разыгрывает их `abilities::upgrades`
//! в тех местах приказов, где правила спрашивают об улучшениях.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{ContentError, FactionCatalog, MAX_UNIT_LEVEL};
use crate::dice::Face;
use crate::orders::OrderKind;
use crate::pieces::UnitClass;

/// Идентификатор улучшения приказа. Он же ключ названия и текста в файлах текстов.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrderUpgradeId(pub String);

/// Что делает улучшение приказа.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case", deny_unknown_fields)]
pub enum OrderUpgradeEffect {
    /// Орбитальный удар: бастионы противника его не останавливают (бастион получает урон
    /// как отряд); во время удара можно потратить `count` кубиков `spend`, чтобы бесплатно
    /// поставить отряд `unit` на мир-цель. Возникший бой начнётся после удара.
    StrikeLanding {
        spend: Face,
        count: u8,
        unit: String,
    },
    /// Орбитальный удар: бастионы его не останавливают; можно потратить `count` кубиков
    /// `spend`, чтобы противник уничтожил на мире-цели свой отряд или постройку по выбору.
    StrikeDemolition { spend: Face, count: u8 },
    /// Орбитальный удар: ещё один брошенный кубик; можно перевернуть один кубик `from`
    /// на `to`.
    StrikeVolley { from: Face, to: Face },
    /// Орбитальный удар: ещё один брошенный кубик; можно потратить кубик `spend`, чтобы все
    /// уцелевшие отряды противника, получившие урон этим ударом, стали дрогнувшими.
    StrikeTerror { spend: Face },
    /// При раскрытии приказа можно заменить свою постройку в активной системе постройкой
    /// другого вида.
    SwapStructure,
    /// Во время приказа бастионы активной системы считаются фабриками, а предел
    /// развёртывания уменьшается на 1 за каждый свой бастион в системе.
    BastionFactories,
    /// Жетон подкрепления, если этот приказ начал бой в системе без своих миров.
    ReinforceAbroad,
    /// После приказа можно купить отряд не выше уровня `max_level` в свою область активной
    /// системы; цена ниже на 1 за каждый свой отряд вида `discount_per` в системе.
    SummonAfterOrder { max_level: u8, discount_per: String },
    /// После приказа можно положить на свою колоду событий ещё до `count` жетонов
    /// приказов из запаса.
    ExtraEventTokens { count: u8 },
    /// Во время приказа отряды класса `class` пересекают штормы.
    CrossStorms { class: UnitClass },
    /// Орбитальный удар: бастионы его не останавливают; можно потратить `count` кубиков
    /// `spend`, чтобы перевести любые свои корабли активной системы в одну свою или ничью
    /// пустоту соседней системы.
    StrikeWithdraw { spend: Face, count: u8 },
    /// Орбитальный удар: ещё один брошенный кубик; можно потратить кубик `spend`, чтобы
    /// выбрать вражеский отряд, который получит урон первым.
    StrikeAim { spend: Face },
    /// Орбитальный удар: бастионы его не останавливают; можно потратить кубик `spend`,
    /// чтобы противник сбросил выбранный жетон ресурса, а игрок получил такой же.
    StrikePlunder { spend: Face },
    /// Орбитальный удар: ещё один брошенный кубик; можно потратить один кубик любой грани,
    /// чтобы получить 1 снабжения, а противник потерял 1.
    StrikeSkim,
    /// Приказ стратегии можно исполнить без своих отрядов и построек в активной системе.
    StrategizeAbsent,
    /// Купленную постройку можно поставить на свой мир, где уже стоит одна своя постройка
    /// другого вида.
    ShareWorld,
    /// После боя, начатого этим наступлением, можно провести орбитальный удар в активной
    /// системе.
    StrikeAfterCombat,
    /// Раскрытый приказ стратегии можно исполнить как развёртывание, господство или
    /// наступление.
    OrderAsAny,
    /// Постройку можно купить до отрядов.
    StructureFirst,
    /// До `units` наземных отрядов могут пройти через одну ничью пустоту как через свою.
    VoidBridge { units: u8 },
}

impl OrderUpgradeEffect {
    /// Улучшение орбитального удара: объявляется до броска.
    pub fn is_strike(&self) -> bool {
        self.ignores_bastions() || self.adds_strike_die()
    }

    /// Позволяет бить по миру с бастионом.
    pub fn ignores_bastions(&self) -> bool {
        matches!(
            self,
            OrderUpgradeEffect::StrikeLanding { .. }
                | OrderUpgradeEffect::StrikeDemolition { .. }
                | OrderUpgradeEffect::StrikeWithdraw { .. }
                | OrderUpgradeEffect::StrikePlunder { .. }
        )
    }

    /// Даёт удару ещё один брошенный кубик. Такое улучшение обязательно: оно объявляется
    /// само в начале каждого удара, пока готово.
    pub fn adds_strike_die(&self) -> bool {
        matches!(
            self,
            OrderUpgradeEffect::StrikeVolley { .. }
                | OrderUpgradeEffect::StrikeTerror { .. }
                | OrderUpgradeEffect::StrikeAim { .. }
                | OrderUpgradeEffect::StrikeSkim
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderUpgradeDef {
    pub id: OrderUpgradeId,
    pub faction: String,
    /// Вид приказа, к которому относится улучшение. Улучшения удара относятся к наступлению.
    pub order: OrderKind,
    /// Требование уровня командования.
    pub level: u8,
    /// Цена в снабжении.
    pub cost: u8,
    pub effect: OrderUpgradeEffect,
}

/// Сколько улучшений приказов у фракции.
pub const ORDER_UPGRADES_PER_FACTION: usize = 5;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderUpgradeCatalog {
    #[serde(rename = "upgrade", default)]
    upgrades: Vec<OrderUpgradeDef>,
}

impl OrderUpgradeCatalog {
    pub fn from_toml(text: &str) -> Result<Self, ContentError> {
        toml::from_str(text).map_err(|error| ContentError::Parse {
            file: "order_upgrades",
            message: error.to_string(),
        })
    }

    pub fn upgrades(&self) -> &[OrderUpgradeDef] {
        &self.upgrades
    }

    pub fn upgrade(&self, id: &OrderUpgradeId) -> Option<&OrderUpgradeDef> {
        self.upgrades.iter().find(|upgrade| &upgrade.id == id)
    }

    /// Улучшения фракции в порядке файла.
    pub fn of_faction<'a>(&'a self, faction: &'a str) -> impl Iterator<Item = &'a OrderUpgradeDef> {
        self.upgrades
            .iter()
            .filter(move |upgrade| upgrade.faction == faction)
    }

    pub(super) fn validate(&self, factions: &FactionCatalog) -> Result<(), ContentError> {
        let mut ids = BTreeSet::new();
        for upgrade in &self.upgrades {
            let invalid = |reason: String| ContentError::OrderUpgrade {
                upgrade: upgrade.id.0.clone(),
                reason,
            };
            if upgrade.id.0.is_empty() || !ids.insert(&upgrade.id) {
                return Err(invalid("empty or duplicate upgrade id".into()));
            }
            let faction = factions
                .faction(&upgrade.faction)
                .ok_or_else(|| invalid(format!("unknown faction `{}`", upgrade.faction)))?;
            if upgrade.level > MAX_UNIT_LEVEL {
                return Err(invalid("level is above the highest command level".into()));
            }
            let order = match &upgrade.effect {
                effect if effect.is_strike() => OrderKind::Advance,
                OrderUpgradeEffect::ReinforceAbroad
                | OrderUpgradeEffect::CrossStorms { .. }
                | OrderUpgradeEffect::StrikeAfterCombat
                | OrderUpgradeEffect::VoidBridge { .. } => OrderKind::Advance,
                OrderUpgradeEffect::BastionFactories
                | OrderUpgradeEffect::SummonAfterOrder { .. }
                | OrderUpgradeEffect::ShareWorld
                | OrderUpgradeEffect::StructureFirst => OrderKind::Deploy,
                _ => OrderKind::Strategize,
            };
            if upgrade.order != order {
                return Err(invalid(format!("the effect belongs to {order:?} orders")));
            }
            match &upgrade.effect {
                OrderUpgradeEffect::StrikeLanding { unit, count, .. } => {
                    let ground = faction
                        .unit(unit)
                        .is_some_and(|def| def.class == UnitClass::Ground);
                    if !ground || *count == 0 {
                        return Err(invalid(format!(
                            "`{unit}` must be an own ground unit, count positive"
                        )));
                    }
                }
                OrderUpgradeEffect::StrikeDemolition { count, .. }
                | OrderUpgradeEffect::StrikeWithdraw { count, .. }
                | OrderUpgradeEffect::VoidBridge { units: count }
                | OrderUpgradeEffect::ExtraEventTokens { count } => {
                    if *count == 0 {
                        return Err(invalid("counts must be positive".into()));
                    }
                }
                OrderUpgradeEffect::SummonAfterOrder {
                    max_level,
                    discount_per,
                } if faction.unit(discount_per).is_none() || *max_level > MAX_UNIT_LEVEL => {
                    return Err(invalid(format!(
                        "`{discount_per}` must be an own unit, level at most {MAX_UNIT_LEVEL}"
                    )));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::builtin;

    fn check(text: &str) -> Result<(), ContentError> {
        let factions = FactionCatalog::from_toml(builtin::FACTIONS).unwrap();
        OrderUpgradeCatalog::from_toml(text)?.validate(&factions)
    }

    fn error_after(replace: &str, with: &str) -> String {
        assert!(
            builtin::ORDER_UPGRADES.contains(replace),
            "no `{replace}` in order upgrades"
        );
        match check(&builtin::ORDER_UPGRADES.replacen(replace, with, 1)) {
            Err(error) => error.to_string(),
            Ok(()) => panic!("`{with}` must be rejected"),
        }
    }

    #[test]
    fn builtin_upgrades_are_valid() {
        check(builtin::ORDER_UPGRADES).unwrap();
        let catalog = OrderUpgradeCatalog::from_toml(builtin::ORDER_UPGRADES).unwrap();
        for faction in ["wardens", "choir"] {
            assert_eq!(
                catalog.of_faction(faction).count(),
                ORDER_UPGRADES_PER_FACTION
            );
        }
    }

    #[test]
    fn rejects_bad_upgrades() {
        assert!(error_after(r#"faction = "choir""#, r#"faction = "nobody""#).contains("unknown"));
        assert!(error_after("level = 2", "level = 4").contains("level"));
        assert!(error_after(r#"order = "deploy""#, r#"order = "dominate""#).contains("belongs"));
        assert!(error_after(r#"unit = "plated_guard""#, r#"unit = "novice""#).contains("ground"));
        assert!(
            error_after(r#"effect = "swap_structure""#, r#"effect = "swap""#).contains("parse")
        );
    }
}
