//! Карты событий: указатель движения шторма и способность.
//!
//! Формат файла `content/events.toml` описан в `docs/factions.md`. Сейчас колоды урезаны,
//! как задумано в стартовом наборе (`docs/roadmap.md`): у каждой карты есть указатель
//! шторма, а способность есть только у нескольких простейших тактик. Замыслы и остальные
//! тактики появятся на этапе M3; модель способности ([`EventEffect`]) расширяется новыми
//! вариантами, а карта, которой типовых средств не хватит, получит свой обработчик.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{ContentError, FactionCatalog};
use crate::economy::AssetKind;
use crate::pieces::UnitClass;
use crate::storm::Direction;

/// Идентификатор карты события. Он же ключ названия и текста в файлах текстов.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventCardId(pub String);

/// Вид карты события. Тактика разыгрывается сразу и возвращается в колоду.
/// Замыслы (остаются в игре у игрока) появятся на этапе M3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventCardKind {
    Tactic,
}

/// На какой свой мир можно поставить бесплатные отряды.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacementWorld {
    /// Любой свой мир.
    Any,
    /// Свой мир, где стоит своя постройка.
    WithOwnStructure,
    /// Свой мир в системе, где ещё нет своих отрядов этого вида.
    SystemWithoutKind,
}

/// Один из вариантов постановки бесплатных отрядов.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeUnitsChoice {
    pub unit: String,
    pub count: u8,
    pub world: PlacementWorld,
}

/// Способность карты события. Каждый вариант — типовое средство из `docs/effect-hooks.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case", deny_unknown_fields)]
pub enum EventEffect {
    /// Поставить бесплатные отряды на свой мир; игрок выбирает один из вариантов.
    PlaceFreeUnits { choices: Vec<FreeUnitsChoice> },
    /// Выбрать свой мир и получить либо ресурсы по его значку, либо снабжение по его доходу.
    WorldBounty,
    /// Получить перечисленные жетоны ресурсов.
    GainAssets { assets: Vec<AssetKind> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventCardDef {
    pub id: EventCardId,
    pub faction: String,
    pub kind: EventCardKind,
    /// Два направления, в которых можно передвинуть шторм.
    pub storm: [Direction; 2],
    /// Способность карты. У карт урезанной колоды её может не быть.
    #[serde(default)]
    pub effect: Option<EventEffect>,
}

/// Сколько карт событий в колоде каждой фракции.
pub const EVENT_DECK_SIZE: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventCatalog {
    #[serde(rename = "event")]
    cards: Vec<EventCardDef>,
}

impl EventCatalog {
    pub fn from_toml(text: &str) -> Result<Self, ContentError> {
        toml::from_str(text).map_err(|error| ContentError::Parse {
            file: "events",
            message: error.to_string(),
        })
    }

    pub fn cards(&self) -> &[EventCardDef] {
        &self.cards
    }

    pub fn card(&self, id: &EventCardId) -> Option<&EventCardDef> {
        self.cards.iter().find(|card| &card.id == id)
    }

    /// Колода фракции в порядке файла.
    pub fn deck_of<'a>(&'a self, faction: &'a str) -> impl Iterator<Item = &'a EventCardDef> {
        self.cards
            .iter()
            .filter(move |card| card.faction == faction)
    }

    /// Проверить колоды против данных фракций.
    pub(super) fn validate(&self, factions: &FactionCatalog) -> Result<(), ContentError> {
        let mut ids = BTreeSet::new();
        for card in &self.cards {
            let invalid = |reason: String| ContentError::Event {
                card: card.id.0.clone(),
                reason,
            };
            if card.id.0.is_empty() || !ids.insert(&card.id) {
                return Err(invalid("empty or duplicate card id".into()));
            }
            let faction = factions
                .faction(&card.faction)
                .ok_or_else(|| invalid(format!("unknown faction `{}`", card.faction)))?;
            if card.storm[0] == card.storm[1] {
                return Err(invalid("storm pointer needs two directions".into()));
            }
            match &card.effect {
                Some(EventEffect::PlaceFreeUnits { choices }) => {
                    if choices.is_empty() {
                        return Err(invalid("no placement choices".into()));
                    }
                    for choice in choices {
                        let unit = faction.unit(&choice.unit).ok_or_else(|| {
                            invalid(format!("unit `{}` is not the faction's", choice.unit))
                        })?;
                        if unit.class != UnitClass::Ground || choice.count == 0 {
                            return Err(invalid(format!(
                                "free units go to worlds: `{}` must be ground, count positive",
                                choice.unit
                            )));
                        }
                    }
                }
                Some(EventEffect::GainAssets { assets }) if assets.is_empty() => {
                    return Err(invalid("no assets to gain".into()));
                }
                _ => {}
            }
        }
        for faction in factions.factions() {
            let size = self.deck_of(&faction.id).count();
            if size != EVENT_DECK_SIZE {
                return Err(ContentError::Faction {
                    faction: faction.id.clone(),
                    reason: format!("event deck has {size} cards, expected {EVENT_DECK_SIZE}"),
                });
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
        EventCatalog::from_toml(text)?.validate(&factions)
    }

    fn error_after(replace: &str, with: &str) -> String {
        assert!(
            builtin::EVENTS.contains(replace),
            "no `{replace}` in events"
        );
        match check(&builtin::EVENTS.replacen(replace, with, 1)) {
            Err(error) => error.to_string(),
            Ok(()) => panic!("`{with}` must be rejected"),
        }
    }

    #[test]
    fn builtin_decks_are_valid() {
        check(builtin::EVENTS).unwrap();
    }

    #[test]
    fn rejects_bad_cards() {
        assert!(error_after(r#"id = "tithe""#, r#"id = "garrison_call""#).contains("duplicate"));
        assert!(error_after(r#"faction = "choir""#, r#"faction = "nobody""#).contains("unknown"));
        assert!(
            error_after(
                r#"storm = ["south", "west"]"#,
                r#"storm = ["west", "west"]"#
            )
            .contains("two directions")
        );
        assert!(
            error_after(
                r#"unit = "watcher", count = 1"#,
                r#"unit = "novice", count = 1"#
            )
            .contains("not the faction's")
        );
        assert!(
            error_after(
                r#"unit = "watcher", count = 1"#,
                r#"unit = "lantern_frigate", count = 1"#
            )
            .contains("ground")
        );
        assert!(
            error_after(r#"assets = ["forge", "reinforcement"]"#, "assets = []")
                .contains("no assets")
        );
        assert!(error_after(r#"kind = "tactic""#, r#"kind = "scheme""#).contains("parse"));
        // Колода из семи карт.
        assert!(
            error_after(
                "id = \"void_hum\"\nfaction = \"choir\"",
                "id = \"void_hum\"\nfaction = \"wardens\""
            )
            .contains("event deck")
        );
    }
}
