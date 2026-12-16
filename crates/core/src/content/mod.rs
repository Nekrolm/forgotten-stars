//! Данные игры из `content/`: системы, фракции, готовые раскладки, карты событий, боевые карты.
//!
//! Каждый файл разбирается и проверяется сам по себе, затем [`Content`] проверяет связи
//! между ними: раскладка ссылается на существующие системы, фракции и отряды. Тексты для
//! игрока ядру не нужны, их наличие проверяет тест содержимого `tests/content.rs`.

mod combat;
mod events;
mod faction;
mod preset;
mod upgrades;

use std::fmt;

pub use combat::{
    BASTION_REQUISITE, CARD_COPIES, COMBAT_DECK_SIZE, COMBAT_HAND_SIZE, CardDuration, CardEffect,
    CardTrigger, CombatCardCatalog, CombatCardDef, Condition, DieGain, Payment, PlaceAt, Target,
    TokenFace, UnitAbility,
};
pub use events::{
    EVENT_DECK_SIZE, EventCardDef, EventCardId, EventCardKind, EventCatalog, EventEffect,
    FreeUnitsChoice, PlacementWorld, SchemeWindow,
};
pub use faction::{
    BastionDef, DominateAbility, FactionCatalog, FactionDef, MAX_UNIT_LEVEL, ORDER_TOKENS,
    PromotionStep, StartDef, StructureCosts, UnitDef,
};
pub use preset::{
    AreaRef, ForcesDef, OBJECTIVES_PER_OPPONENT, ObjectiveDef, SYSTEMS_PER_PLAYER, SetupDef,
    StormDef, SystemPlacementDef, board_limits,
};
pub use upgrades::{
    ORDER_UPGRADES_PER_FACTION, OrderUpgradeCatalog, OrderUpgradeDef, OrderUpgradeEffect,
    OrderUpgradeId,
};

use crate::combat::CombatCardId;
use crate::system::{CatalogError, SystemCatalog};

/// Тексты файлов из `content/`, встроенные в ядро при сборке.
pub mod builtin {
    pub const SYSTEMS: &str = include_str!("../../../../content/systems.toml");
    pub const FACTIONS: &str = include_str!("../../../../content/factions.toml");
    pub const SETUPS: &str = include_str!("../../../../content/setups.toml");
    pub const EVENTS: &str = include_str!("../../../../content/events.toml");
    pub const COMBAT_CARDS: &str = include_str!("../../../../content/combat.toml");
    pub const ORDER_UPGRADES: &str = include_str!("../../../../content/order_upgrades.toml");
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentError {
    Systems(CatalogError),
    Parse { file: &'static str, message: String },
    Faction { faction: String, reason: String },
    Setup { setup: String, reason: String },
    Event { card: String, reason: String },
    CombatCard { card: String, reason: String },
    OrderUpgrade { upgrade: String, reason: String },
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ContentError::Systems(error) => error.fmt(f),
            ContentError::Parse { file, message } => {
                write!(f, "cannot parse {file}: {message}")
            }
            ContentError::Faction { faction, reason } => {
                write!(f, "faction `{faction}`: {reason}")
            }
            ContentError::Setup { setup, reason } => write!(f, "setup `{setup}`: {reason}"),
            ContentError::Event { card, reason } => write!(f, "event card `{card}`: {reason}"),
            ContentError::CombatCard { card, reason } => {
                write!(f, "combat card `{card}`: {reason}")
            }
            ContentError::OrderUpgrade { upgrade, reason } => {
                write!(f, "order upgrade `{upgrade}`: {reason}")
            }
        }
    }
}

impl std::error::Error for ContentError {}

/// Все данные, нужные ядру для партии.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    systems: SystemCatalog,
    factions: FactionCatalog,
    setups: Vec<SetupDef>,
    events: EventCatalog,
    combat_cards: CombatCardCatalog,
    order_upgrades: OrderUpgradeCatalog,
}

impl Content {
    /// Разобрать и проверить данные из текстов TOML.
    pub fn from_toml(
        systems: &str,
        factions: &str,
        setups: &str,
        events: &str,
        combat_cards: &str,
        order_upgrades: &str,
    ) -> Result<Self, ContentError> {
        let systems = SystemCatalog::from_toml(systems).map_err(ContentError::Systems)?;
        let factions = FactionCatalog::from_toml(factions)?;
        let mut setups = preset::parse(setups)?;
        for faction in factions.factions() {
            if systems.home_tile(&faction.id).is_none() {
                return Err(ContentError::Faction {
                    faction: faction.id.clone(),
                    reason: "no home system in the system catalog".into(),
                });
            }
        }
        for setup in &mut setups {
            preset::complete(setup, &systems, &factions)?;
            preset::validate(setup, &systems, &factions)?;
        }
        let events = EventCatalog::from_toml(events)?;
        events.validate(&factions)?;
        let combat_cards = CombatCardCatalog::from_toml(combat_cards)?;
        combat_cards.validate(&factions)?;
        let order_upgrades = OrderUpgradeCatalog::from_toml(order_upgrades)?;
        order_upgrades.validate(&factions)?;
        Ok(Self {
            systems,
            factions,
            setups,
            events,
            combat_cards,
            order_upgrades,
        })
    }

    /// Данные из `content/` этого репозитория.
    pub fn builtin() -> Result<Self, ContentError> {
        Self::from_toml(
            builtin::SYSTEMS,
            builtin::FACTIONS,
            builtin::SETUPS,
            builtin::EVENTS,
            builtin::COMBAT_CARDS,
            builtin::ORDER_UPGRADES,
        )
    }

    pub fn systems(&self) -> &SystemCatalog {
        &self.systems
    }

    pub fn factions(&self) -> &[FactionDef] {
        self.factions.factions()
    }

    pub fn faction_catalog(&self) -> &FactionCatalog {
        &self.factions
    }

    pub fn faction(&self, id: &str) -> Option<&FactionDef> {
        self.factions.faction(id)
    }

    pub fn setups(&self) -> &[SetupDef] {
        &self.setups
    }

    pub fn setup(&self, id: &str) -> Option<&SetupDef> {
        self.setups.iter().find(|setup| setup.id == id)
    }

    /// Готовая раскладка по умолчанию для числа игроков: первая в файле раскладка с таким
    /// числом фракций.
    pub fn default_setup(&self, players: usize) -> Option<&SetupDef> {
        self.setups
            .iter()
            .find(|setup| setup.factions.len() == players)
    }

    pub fn events(&self) -> &EventCatalog {
        &self.events
    }

    /// Карта события по идентификатору.
    ///
    /// # Panics
    /// Если такой карты нет: идентификаторы в состоянии берутся только из этих данных.
    pub fn event(&self, id: &EventCardId) -> &EventCardDef {
        self.events
            .card(id)
            .unwrap_or_else(|| panic!("unknown event card {id:?}"))
    }

    pub fn order_upgrades(&self) -> &OrderUpgradeCatalog {
        &self.order_upgrades
    }

    /// Улучшение приказа по идентификатору.
    ///
    /// # Panics
    /// Если такого улучшения нет: идентификаторы в состоянии берутся только из этих данных.
    pub fn order_upgrade(&self, id: &OrderUpgradeId) -> &OrderUpgradeDef {
        self.order_upgrades
            .upgrade(id)
            .unwrap_or_else(|| panic!("unknown order upgrade {id:?}"))
    }

    pub fn combat_cards(&self) -> &CombatCardCatalog {
        &self.combat_cards
    }

    /// Боевая карта по идентификатору.
    ///
    /// # Panics
    /// Если такой карты нет: идентификаторы в состоянии берутся только из этих данных.
    pub fn combat_card(&self, id: &CombatCardId) -> &CombatCardDef {
        self.combat_cards
            .card(id)
            .unwrap_or_else(|| panic!("unknown combat card {id:?}"))
    }
}
