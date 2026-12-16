//! Карты событий: указатель движения шторма и способность.
//!
//! Формат файла `content/events.toml` описан в `docs/factions.md`. В колоде фракции восемь
//! карт: четыре тактики (разыгрываются сразу) и четыре замысла (остаются в игре у игрока,
//! пока он их не сбросит ради эффекта). Способность карты — вариант [`EventEffect`];
//! тактики разыгрывает `flow::events`, замыслы — `abilities::windows` в своих окнах.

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

/// Вид карты события. Тактика разыгрывается сразу и возвращается в колоду. Замысел
/// остаётся в игре у игрока (не больше одного); новый замысел возвращает прежний в колоду.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventCardKind {
    Tactic,
    Scheme,
}

/// Когда замысел можно сбросить ради эффекта.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemeWindow {
    /// В своём бою, в начале шага урона.
    DamageStart,
    /// В своём бою, в конце шага урона.
    DamageEnd,
    /// Во время своего орбитального удара, после броска.
    StrikeAfterRoll,
    /// В начале своего приказа наступления.
    AdvanceStart,
    /// В свой ход вместо раскрытия приказа.
    InsteadOfReveal,
    /// Когда другой игрок двигает шторм.
    StormMove,
    /// В конце фазы планирования.
    PlanningEnd,
    /// Когда отряд противника в бою становится дрогнувшим.
    EnemyRouted,
    /// Когда игрок покупает отряд.
    UnitPurchase,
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
    /// Свой мир, где стоит свой отряд вида `beside`.
    WithOwnUnit,
}

/// Один из вариантов постановки бесплатных отрядов.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeUnitsChoice {
    pub unit: String,
    pub count: u8,
    pub world: PlacementWorld,
    /// Вид своего отряда, рядом с которым ставятся отряды (`with_own_unit`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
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
    /// Бастион на свой мир: бесплатно на мир без построек или за `cost` снабжения на свой
    /// мир без бастиона сверх предела построек.
    PlaceBastion { cost: u8 },
    /// Купить одно улучшение приказа со скидкой 1 за каждый свой мир со своим бастионом.
    OrderUpgradeDiscount,
    /// Уничтожить свой отряд `unit` в любой системе и бесплатно взять любое улучшение
    /// уровнем не выше числа штормов на границах этой системы.
    SacrificeForUpgrade { unit: String },
    /// Взять `count` верхних карт колоды событий и применить способность одной тактики;
    /// шторм не двигается, карты возвращаются в колоду.
    EchoDraw { count: u8 },
    /// Замысел: все кубики своего орбитального удара переворачиваются на атаку.
    StrikeAllOffence,
    /// Замысел: вернуть в строй свой дрогнувший участник боя.
    RallyUnit,
    /// Замысел: вернуть в строй все свои отряды одной системы.
    RallySystem,
    /// Замысел: `base` жетонов защиты и ещё по одному за каждый свой жетон кузни.
    AegisTokens { base: u8 },
    /// Замысел: во время наступления свои отряды пересекают штормы, а в бою, начатом этим
    /// приказом, игрок получает кубик боевого духа.
    CrossStormsAndMorale,
    /// Замысел: привести в дрожь участник боя противника.
    RoutUnit,
    /// Замысел: привести в дрожь вражеский отряд в системе, где есть свой отряд.
    RoutInSystem,
    /// Замысел: отменить чужое движение шторма и сдвинуть этот шторм в любом из восьми
    /// направлений.
    TurnStorm,
    /// Бесплатно поставить свой корабль `unit` в любую ничью пустоту или перевести такой
    /// корабль из пустоты в другую ничью пустоту.
    DriftShip { unit: String },
    /// Купить одно боевое улучшение со скидкой 1 за каждый свой мир со своим городом.
    CombatUpgradeDiscount,
    /// Заплатить `cost` снабжения и поставить город на свой или ничей мир без построек
    /// и без своих жетонов целей.
    PlaceCity { cost: u8 },
    /// Перенести свой отряд с любого мира на любой ничей мир.
    DropUnit,
    /// Получить `materiel` снабжения; выбранный противник теряет жетон ресурса по своему
    /// выбору.
    Shakedown { materiel: u8 },
    /// Замысел: в начале шага урона увести все свои отряды из боя в одну соседнюю свою
    /// область; урон они не получают.
    WithdrawAll,
    /// Замысел: в конце фазы планирования переложить свой жетон приказа в стопке наверх
    /// или вниз.
    ShiftOrder,
    /// Замысел: вместо раскрытия приказа перенести любые свои отряды одной области в одну
    /// свою или ничью область.
    RelocateGroup,
    /// Замысел: во время своего орбитального удара перебросить любые свои кубики, затем
    /// получить кубик атаки, защиты или боевого духа.
    StrikeRerollAndDie,
    /// Замысел: в конце шага урона своего боя уничтожить постройку на мире боя.
    RazeStructure,
    /// Замысел: вместо раскрытия приказа исполнить наступление в системе, где не меньше
    /// `min_units` своих отрядов.
    RaidAdvance { min_units: u8 },
    /// Замысел: когда отряд противника в бою дрогнул, уничтожить его.
    FinishRouted,
    /// Замысел: при покупке отряда снизить цену на 1 за каждый свой жетон подкрепления.
    CheapUnit,
}

impl EventEffect {
    /// Окно замысла; `None` у способностей тактик.
    pub fn scheme_window(&self) -> Option<SchemeWindow> {
        Some(match self {
            EventEffect::StrikeAllOffence => SchemeWindow::StrikeAfterRoll,
            EventEffect::RallyUnit | EventEffect::AegisTokens { .. } => SchemeWindow::DamageStart,
            EventEffect::RoutUnit => SchemeWindow::DamageEnd,
            EventEffect::RallySystem | EventEffect::RoutInSystem => SchemeWindow::InsteadOfReveal,
            EventEffect::CrossStormsAndMorale => SchemeWindow::AdvanceStart,
            EventEffect::TurnStorm => SchemeWindow::StormMove,
            EventEffect::WithdrawAll => SchemeWindow::DamageStart,
            EventEffect::RazeStructure => SchemeWindow::DamageEnd,
            EventEffect::ShiftOrder => SchemeWindow::PlanningEnd,
            EventEffect::RelocateGroup | EventEffect::RaidAdvance { .. } => {
                SchemeWindow::InsteadOfReveal
            }
            EventEffect::StrikeRerollAndDie => SchemeWindow::StrikeAfterRoll,
            EventEffect::FinishRouted => SchemeWindow::EnemyRouted,
            EventEffect::CheapUnit => SchemeWindow::UnitPurchase,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventCardDef {
    pub id: EventCardId,
    pub faction: String,
    pub kind: EventCardKind,
    /// Два направления, в которых можно передвинуть шторм.
    pub storm: [Direction; 2],
    /// Способность карты.
    #[serde(default)]
    pub effect: Option<EventEffect>,
}

impl EventCardDef {
    /// Окно, если карта — замысел.
    pub fn scheme_window(&self) -> Option<SchemeWindow> {
        if self.kind != EventCardKind::Scheme {
            return None;
        }
        self.effect.as_ref().and_then(EventEffect::scheme_window)
    }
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
                        let beside_ok = match (&choice.beside, choice.world) {
                            (Some(kind), PlacementWorld::WithOwnUnit) => {
                                faction.unit(kind).is_some()
                            }
                            (None, world) => world != PlacementWorld::WithOwnUnit,
                            _ => false,
                        };
                        if !beside_ok {
                            return Err(invalid(
                                "`beside` names an own unit and goes with `with_own_unit`".into(),
                            ));
                        }
                    }
                }
                Some(EventEffect::GainAssets { assets }) if assets.is_empty() => {
                    return Err(invalid("no assets to gain".into()));
                }
                Some(EventEffect::SacrificeForUpgrade { unit }) if faction.unit(unit).is_none() => {
                    return Err(invalid(format!("unit `{unit}` is not the faction's")));
                }
                Some(EventEffect::DriftShip { unit })
                    if faction
                        .unit(unit)
                        .is_none_or(|def| def.class != UnitClass::Ship) =>
                {
                    return Err(invalid(format!("`{unit}` must be an own ship")));
                }
                Some(EventEffect::RaidAdvance { min_units: 0 }) => {
                    return Err(invalid("a raid needs at least one unit".into()));
                }
                Some(EventEffect::EchoDraw { count: 0 }) => {
                    return Err(invalid("echo draws at least one card".into()));
                }
                _ => {}
            }
            if card.effect.is_none() {
                return Err(invalid("every card has an ability".into()));
            }
            let scheme = card.effect.as_ref().and_then(EventEffect::scheme_window);
            if (card.kind == EventCardKind::Scheme) != scheme.is_some() {
                return Err(invalid(
                    "schemes and only schemes have a scheme ability".into(),
                ));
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
                r#"storm = ["north_east", "south_west"]"#,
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
        assert!(error_after(r#"kind = "tactic""#, r#"kind = "scheme""#).contains("schemes"));
        assert!(error_after(r#"kind = "scheme""#, r#"kind = "tactic""#).contains("schemes"));
        assert!(error_after(r#"kind = "tactic""#, r#"kind = "plot""#).contains("parse"));
        assert!(error_after(r#"effect = { effect = "world_bounty" }"#, "").contains("ability"));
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
