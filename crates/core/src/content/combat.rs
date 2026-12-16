//! Боевые карты: значки и способности, описанные в данных.
//!
//! Формат файла `content/combat.toml` описан в `docs/factions.md`. Карта — это постоянные
//! значки и две части способностей: общая и способность отряда. Каждая часть — список
//! абзацев, абзац — одно выражение [`CardEffect`]. Выражения складываются из типовых
//! средств `docs/effect-hooks.md`: получить кубик или жетон, потратить, перевернуть,
//! перебросить, вернуть в строй, привести в дрожь, отступить, поставить отряд; условия
//! (`if`), выбор одного из нескольких (`choose`), необязательность (`may`) и выбор
//! противника «заплати, или эффект сработает» (`unless_opponent_pays`).
//!
//! Разыгрывает выражения `abilities::cards`. Новое типовое средство добавляется вариантом
//! перечисления и веткой там же; карта, которой типовых средств не хватит, получит свой
//! обработчик.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{ContentError, FactionCatalog, FactionDef, MAX_UNIT_LEVEL};
use crate::combat::{CombatCardId, Icons};
use crate::dice::Face;
use crate::pieces::UnitClass;

/// Сколько карт в боевой колоде фракции.
pub const COMBAT_DECK_SIZE: usize = 10;
/// Сколько карт игрок берёт в начале боя.
pub const COMBAT_HAND_SIZE: usize = 5;
/// Сколько копий каждой карты в колоде: улучшение заменяет обе копии вынутой карты.
pub const CARD_COPIES: u8 = 2;
/// Имя бастиона в списке отрядов, нужных для способности отряда.
pub const BASTION_REQUISITE: &str = "bastion";

/// Какой кубик получить: с заданной гранью или с броском.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DieGain {
    Rolled,
    Offence,
    Defence,
    Morale,
}

impl DieGain {
    /// Заданная грань; `None` у кубика с броском.
    pub fn face(self) -> Option<Face> {
        match self {
            DieGain::Rolled => None,
            DieGain::Offence => Some(Face::Offence),
            DieGain::Defence => Some(Face::Defence),
            DieGain::Morale => Some(Face::Morale),
        }
    }
}

/// Боевой жетон: атака или защита. Жетонов боевого духа нет.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenFace {
    Offence,
    Defence,
}

impl TokenFace {
    pub fn face(self) -> Face {
        match self {
            TokenFace::Offence => Face::Offence,
            TokenFace::Defence => Face::Defence,
        }
    }
}

/// Чьи кубики затрагивает эффект относительно того, кто его разыгрывает.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Own,
    Opponent,
    /// Оба участника боя: сначала разыгрывающий, затем противник.
    Both,
}

/// Куда ставится бесплатный отряд.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceAt {
    /// В область боя: отряд вступает в бой, но кубиков не бросает.
    CombatArea,
    /// На другой свой или ничей мир системы боя.
    OtherWorldInSystem,
}

/// Условие, от которого зависит эффект.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// Разыгрывающий атакует.
    Attacking,
    /// Разыгрывающий защищается.
    Defending,
    /// У разыгрывающего больше кубиков с этой гранью, чем у противника.
    MoreDice { face: Face },
    /// У противника в бою есть хотя бы один дрогнувший отряд.
    OpponentHasRouted,
    /// У разыгрывающего в бою больше недрогнувших отрядов, чем у противника. Жетоны
    /// подкрепления считаются отрядами, бастионы нет.
    MoreStandingUnits,
}

/// Плата, которой противник может предотвратить эффект.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cost", rename_all = "snake_case", deny_unknown_fields)]
pub enum Payment {
    /// Потратить один свой кубик с гранью.
    SpendDie { face: Face },
    /// Привести в дрожь один свой отряд по своему выбору.
    RoutUnit,
    /// Уничтожить один свой отряд в бою по своему выбору; `routed` — только дрогнувший.
    DestroyUnit {
        #[serde(default)]
        routed: bool,
    },
    /// Позволить разыгрывающему сбросить одну свою открытую карту со стола по его выбору.
    AllowDiscard,
}

/// Событие, на которое карта ставит триггер.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardTrigger {
    /// Отряд противника в бою стал дрогнувшим.
    OpponentUnitRouted,
    /// Противник получил боевой жетон.
    OpponentGainsToken,
}

/// Срок действия триггера карты.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardDuration {
    ExecutionRound,
    Combat,
}

/// Выражение способности боевой карты. «Разыгрывающий» — тот, чья это способность
/// (владелец карты; для награды за плату — заплативший противник).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case", deny_unknown_fields)]
pub enum CardEffect {
    /// Получить кубики с гранью или с броском. Сверх восьми кубиков не выдаётся.
    GainDice { die: DieGain, count: u8 },
    /// Получить боевые жетоны.
    GainTokens { token: TokenFace, count: u8 },
    /// Получить по жетону за каждый свой недрогнувший отряд перечисленных видов в бою.
    /// Жетон подкрепления считается отрядом нулевого уровня.
    GainTokensPerUnit {
        token: TokenFace,
        units: Vec<String>,
    },
    /// Противник теряет кубики с гранью: столько, сколько есть.
    LoseDice { face: Face, count: u8 },
    /// Противник теряет боевые жетоны: столько, сколько есть.
    LoseTokens { token: TokenFace, count: u8 },
    /// Потратить свои кубики с гранью, чтобы разыграть `then`. Без кубиков не применяется.
    SpendDice {
        face: Face,
        count: u8,
        then: Box<CardEffect>,
    },
    /// Перевернуть до `up_to` своих кубиков на грань `to`, по одному на выбор; только
    /// кубики с гранью `from`, если она задана.
    ConvertDice {
        to: Face,
        up_to: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Face>,
    },
    /// Перебросить кубики с гранью: свои, противника или обоих.
    RerollDice {
        target: Target,
        face: Face,
        count: u8,
    },
    /// Перебросить все кубики: свои, противника или обоих.
    RerollAllDice { target: Target },
    /// Противник перебрасывает по одному кубику с гранью `face` за каждый свой
    /// недрогнувший отряд перечисленных видов в бою.
    RerollPerUnit { face: Face, units: Vec<String> },
    /// Противник перебрасывает один свой кубик, грань которого выбирает разыгрывающий.
    RerollOpponentDie,
    /// Противник теряет один свой кубик по своему выбору.
    OpponentLosesDie,
    /// Взять карты из своей боевой колоды в руку.
    DrawCards { count: u8 },
    /// Выложить карту с руки на стол только ради значков: её способности не действуют.
    PlayForIcons,
    /// Противник сбрасывает случайную карту с руки.
    OpponentDiscardsRandom,
    /// Сбросить одну открытую карту противника со стола по своему выбору.
    DiscardOpponentPlayed,
    /// Противник сбрасывает верхнюю карту своей боевой колоды; разыгрывающий получает её
    /// значки до конца раунда исполнения.
    BorrowOpponentIcons,
    /// До конца раунда исполнения противник не может получать боевые жетоны этой грани.
    ForbidOpponentTokens { token: TokenFace },
    /// Получить такой же боевой жетон, какой только что получил противник. Только внутри
    /// триггера `opponent_gains_token`.
    MirrorToken,
    /// Поставить в область боя бесплатный жетон подкрепления из общего запаса.
    PlaceReinforcement,
    /// Привести в дрожь свой отряд по своему выбору, чтобы разыграть `then`.
    RoutOwnUnit { then: Box<CardEffect> },
    /// До срока `until` никто в бою не получает урон на шаге урона.
    PreventDamage { until: CardDuration },
    /// Увести из боя свои отряды в соседнюю область: один отряд или любое число
    /// (`any_number`), все в одну область. `max_level` — предел уровня командования,
    /// `enemy_allowed` — можно во вражескую или спорную область, тогда там будет бой.
    /// Пустоты для кораблей, миры для наземных; шторм на границе систем мешает.
    MoveOut {
        #[serde(default)]
        max_level: Option<u8>,
        #[serde(default)]
        any_number: bool,
        #[serde(default)]
        enemy_allowed: bool,
        /// Область, выбранная первым отрядом: заполняет ядро, в данных её нет.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chosen: Option<crate::board::AreaId>,
    },
    /// Противник может отступить из боя одним своим отрядом.
    OpponentMayRetreat,
    /// Выбрать отряд противника в бою; он уничтожается, если противник не потратит
    /// столько своих кубиков любых граней, каков уровень командования отряда.
    DestroyUnlessLevelDice,
    /// Вторая половина `destroy_unless_level_dice`: противник решает, платить ли за
    /// выбранный отряд. Заполняет ядро, в данных её нет.
    Ransom {
        target: crate::combat::Combatant,
        dice: u8,
    },
    /// Вернуть в строй один свой дрогнувший отряд в бою.
    Rally,
    /// Отступить из боя одним своим отрядом, по общим правилам отступления.
    RetreatUnit,
    /// Посмотреть карту, которую противник выложил лицом вниз.
    PeekCard,
    /// Поставить бесплатно один отряд одного из перечисленных видов.
    PlaceUnit { units: Vec<String>, at: PlaceAt },
    /// Противник выбирает и приводит в дрожь один свой отряд.
    OpponentRoutsUnit,
    /// Уничтожить дрогнувший отряд, на который сработал триггер.
    DestroyRoutedUnit,
    /// Поставить триггер: когда случится `on`, разыграть `then`.
    Trigger {
        on: CardTrigger,
        until: CardDuration,
        then: Box<CardEffect>,
    },
    /// Разыграть `then`, если выполнено условие.
    If {
        when: Condition,
        then: Box<CardEffect>,
    },
    /// Разыгрывающий выбирает одно из перечисленного.
    Choose { options: Vec<CardEffect> },
    /// Необязательная часть: разыгрывающий может отказаться.
    May { then: Box<CardEffect> },
    /// Противник может предотвратить `otherwise`, заплатив одно из `pay`; заплативший
    /// получает `reward`, если она есть.
    UnlessOpponentPays {
        pay: Vec<Payment>,
        #[serde(default)]
        reward: Option<Box<CardEffect>>,
        otherwise: Box<CardEffect>,
    },
    /// За каждый свой кубик с гранью `face` разыграть `each`. Кубики считаются один раз,
    /// когда выражение начинается.
    ForEachDie { face: Face, each: Box<CardEffect> },
    /// Потратить по одному любое число своих кубиков с гранью (не больше `up_to`, если
    /// задано); за каждый потраченный разыграть `each`.
    SpendAnyDice {
        face: Face,
        #[serde(default)]
        up_to: Option<u8>,
        each: Box<CardEffect>,
    },
    /// Вернуть в строй все свои дрогнувшие отряды и жетоны подкрепления в бою.
    RallyAll,
    /// До срока `until` отряды разыгрывающего не могут стать дрогнувшими никаким способом.
    PreventRout { until: CardDuration },
    /// В этом раунде исполнения шаг урона повторяется целиком ещё раз, для обеих сторон.
    RepeatDamageStep,
    /// Забрать свой наземный отряд с любого другого мира и поставить его в область боя.
    /// `units` — допустимые виды (пусто — любой наземный); `level_up_to_count_of` — уровень
    /// командования отряда не больше числа своих отрядов этого вида в системе боя.
    BringUnit {
        #[serde(default)]
        units: Vec<String>,
        #[serde(default)]
        level_up_to_count_of: Option<String>,
    },
    /// Противник выбирает и сбрасывает одну свою открытую карту со стола.
    OpponentDiscardsPlayed,
    /// Уничтожить свой отряд в бою по своему выбору (из `units`, если задано), чтобы
    /// разыграть `then`.
    DestroyOwnUnit {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        units: Vec<String>,
        then: Box<CardEffect>,
    },
    /// Уничтожить отряд противника в бою по своему выбору: не выше уровня `max_level`
    /// (жетон подкрепления — нулевой уровень), только дрогнувший, если `routed`.
    DestroyOpponentUnit {
        #[serde(default)]
        max_level: Option<u8>,
        #[serde(default)]
        routed: bool,
    },
    /// Противник выбирает и уничтожает свой отряд в бою (только дрогнувший, если `routed`).
    OpponentDestroysUnit {
        #[serde(default)]
        routed: bool,
    },
    /// Привести в дрожь все отряды противника в бою не выше уровня `max_level`.
    RoutOpponentUnits {
        #[serde(default)]
        max_level: Option<u8>,
    },
    /// Привести в дрожь отряд противника в бою по своему выбору.
    RoutOpponentUnit,
    /// Заменить свой отряд вида `from` в области боя бесплатным отрядом вида `to`. Новый
    /// отряд встаёт в строй, даже если заменённый дрогнул.
    ReplaceUnit { from: String, to: String },
}

/// Часть карты со способностью отряда.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitAbility {
    /// Виды отрядов, хотя бы один недрогнувший из которых нужен в бою. Может стоять
    /// `bastion`.
    pub requires: Vec<String>,
    /// Абзацы способности, сверху вниз.
    pub abilities: Vec<CardEffect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatCardDef {
    /// Идентификатор, он же ключ названия и текста в файлах текстов.
    pub id: CombatCardId,
    pub faction: String,
    /// Сколько копий в колоде.
    pub copies: u8,
    /// Постоянные значки карты.
    #[serde(default)]
    pub icons: Icons,
    /// Абзацы общей способности, сверху вниз.
    #[serde(default)]
    pub general: Vec<CardEffect>,
    #[serde(default)]
    pub unit: Option<UnitAbility>,
    /// Требование уровня командования улучшения. У базовых карт его нет.
    #[serde(default)]
    pub level: Option<u8>,
    /// Цена улучшения в снабжении. У базовых карт её нет: вынутую базовую карту можно
    /// вернуть за ноль.
    #[serde(default)]
    pub cost: Option<u8>,
}

impl CombatCardDef {
    /// Карта — боевое улучшение, а не базовая карта колоды.
    pub fn is_upgrade(&self) -> bool {
        self.level.is_some()
    }

    /// Требование уровня командования для покупки: у базовой карты ноль.
    pub fn command_level(&self) -> u8 {
        self.level.unwrap_or(0)
    }

    /// Цена покупки: у базовой карты ноль.
    pub fn price(&self) -> u8 {
        self.cost.unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatCardCatalog {
    #[serde(rename = "card")]
    cards: Vec<CombatCardDef>,
}

impl CombatCardCatalog {
    pub fn from_toml(text: &str) -> Result<Self, ContentError> {
        toml::from_str(text).map_err(|error| ContentError::Parse {
            file: "combat",
            message: error.to_string(),
        })
    }

    pub fn cards(&self) -> &[CombatCardDef] {
        &self.cards
    }

    pub fn card(&self, id: &CombatCardId) -> Option<&CombatCardDef> {
        self.cards.iter().find(|card| &card.id == id)
    }

    /// Начальная боевая колода фракции: каждая базовая карта в своём числе копий,
    /// в порядке файла.
    pub fn deck_of(&self, faction: &str) -> Vec<CombatCardId> {
        self.expand(&self.basic_of(faction))
    }

    /// Базовые карты фракции, по одной на вид, в порядке файла.
    pub fn basic_of(&self, faction: &str) -> Vec<CombatCardId> {
        self.cards
            .iter()
            .filter(|card| card.faction == faction && !card.is_upgrade())
            .map(|card| card.id.clone())
            .collect()
    }

    /// Все карты фракции, базовые и улучшения, в порядке файла.
    pub fn of_faction<'a>(&'a self, faction: &'a str) -> impl Iterator<Item = &'a CombatCardDef> {
        self.cards
            .iter()
            .filter(move |card| card.faction == faction)
    }

    /// Колода из видов карт: каждая в своём числе копий.
    pub fn expand(&self, kinds: &[CombatCardId]) -> Vec<CombatCardId> {
        kinds
            .iter()
            .flat_map(|id| {
                let copies = self.card(id).map_or(0, |card| card.copies);
                std::iter::repeat_n(id.clone(), usize::from(copies))
            })
            .collect()
    }

    /// Проверить карты против данных фракций.
    pub(super) fn validate(&self, factions: &FactionCatalog) -> Result<(), ContentError> {
        let mut ids = BTreeSet::new();
        let mut sizes: BTreeMap<&str, usize> = BTreeMap::new();
        for card in &self.cards {
            let invalid = |reason: String| ContentError::CombatCard {
                card: card.id.0.clone(),
                reason,
            };
            if card.id.0.is_empty() || !ids.insert(&card.id) {
                return Err(invalid("empty or duplicate card id".into()));
            }
            let faction = factions
                .faction(&card.faction)
                .ok_or_else(|| invalid(format!("unknown faction `{}`", card.faction)))?;
            if card.copies != CARD_COPIES {
                return Err(invalid(format!(
                    "a card comes in {CARD_COPIES} copies: an upgrade replaces both copies"
                )));
            }
            if card.level.is_some() != card.cost.is_some() {
                return Err(invalid("an upgrade needs both a level and a cost".into()));
            }
            if card.level.is_some_and(|level| level > MAX_UNIT_LEVEL) {
                return Err(invalid(
                    "upgrade level is above the highest command level".into(),
                ));
            }
            if !card.is_upgrade() {
                *sizes.entry(card.faction.as_str()).or_default() += usize::from(card.copies);
            }
            for effect in &card.general {
                check_effect(effect, faction, false).map_err(invalid)?;
            }
            if let Some(unit) = &card.unit {
                if unit.requires.is_empty() || unit.abilities.is_empty() {
                    return Err(invalid(
                        "a unit ability needs requisites and abilities".into(),
                    ));
                }
                for kind in &unit.requires {
                    if kind != BASTION_REQUISITE && faction.unit(kind).is_none() {
                        return Err(invalid(format!("requisite `{kind}` is not the faction's")));
                    }
                }
                for effect in &unit.abilities {
                    check_effect(effect, faction, false).map_err(invalid)?;
                }
            }
        }
        for faction in factions.factions() {
            let size = sizes.get(faction.id.as_str()).copied().unwrap_or(0);
            if size != COMBAT_DECK_SIZE {
                return Err(ContentError::Faction {
                    faction: faction.id.clone(),
                    reason: format!(
                        "basic combat deck has {size} cards, expected {COMBAT_DECK_SIZE}"
                    ),
                });
            }
        }
        Ok(())
    }
}

/// Проверить выражение. `subject` — есть ли у выражения отряд, на который сработал
/// триггер (внутри `trigger`).
fn check_effect(effect: &CardEffect, faction: &FactionDef, subject: bool) -> Result<(), String> {
    let own_units = |units: &[String]| -> Result<(), String> {
        if units.is_empty() {
            return Err("an empty list of units".into());
        }
        for kind in units {
            if faction.unit(kind).is_none() {
                return Err(format!("unit `{kind}` is not the faction's"));
            }
        }
        Ok(())
    };
    let positive = |count: u8| {
        if count == 0 {
            Err("counts must be positive".to_owned())
        } else {
            Ok(())
        }
    };
    match effect {
        CardEffect::GainDice { count, .. }
        | CardEffect::GainTokens { count, .. }
        | CardEffect::LoseDice { count, .. }
        | CardEffect::LoseTokens { count, .. }
        | CardEffect::RerollDice { count, .. } => positive(*count),
        CardEffect::ConvertDice { to, up_to, from } => {
            if *from == Some(*to) {
                return Err("a die is converted to another face".into());
            }
            positive(*up_to)
        }
        CardEffect::DrawCards { count } => positive(*count),
        CardEffect::RerollPerUnit { units, .. } => own_units(units),
        CardEffect::RerollAllDice { .. }
        | CardEffect::RerollOpponentDie
        | CardEffect::OpponentLosesDie
        | CardEffect::PlayForIcons
        | CardEffect::OpponentDiscardsRandom
        | CardEffect::DiscardOpponentPlayed
        | CardEffect::BorrowOpponentIcons
        | CardEffect::ForbidOpponentTokens { .. }
        | CardEffect::PlaceReinforcement
        | CardEffect::PreventDamage { .. }
        | CardEffect::OpponentMayRetreat
        | CardEffect::DestroyUnlessLevelDice => Ok(()),
        CardEffect::MirrorToken => {
            if subject {
                Ok(())
            } else {
                Err("mirror_token works only inside a trigger".into())
            }
        }
        CardEffect::MoveOut { chosen, .. } => {
            if chosen.is_some() {
                return Err("the destination is chosen in play".into());
            }
            Ok(())
        }
        CardEffect::Ransom { .. } => Err("ransom is filled in by the core".into()),
        CardEffect::RoutOwnUnit { then } => check_effect(then, faction, subject),
        CardEffect::GainTokensPerUnit { units, .. } => own_units(units),
        CardEffect::PlaceUnit { units, at } => {
            own_units(units)?;
            if *at == PlaceAt::OtherWorldInSystem
                && units.iter().any(|kind| {
                    faction
                        .unit(kind)
                        .is_some_and(|u| u.class != UnitClass::Ground)
                })
            {
                return Err("only ground units are placed on worlds".into());
            }
            Ok(())
        }
        CardEffect::SpendDice { count, then, .. } => {
            positive(*count)?;
            check_effect(then, faction, subject)
        }
        CardEffect::Rally
        | CardEffect::RetreatUnit
        | CardEffect::PeekCard
        | CardEffect::OpponentRoutsUnit => Ok(()),
        CardEffect::DestroyRoutedUnit => {
            if subject {
                Ok(())
            } else {
                Err("destroy_routed_unit works only inside a trigger".into())
            }
        }
        CardEffect::Trigger { then, .. } => check_effect(then, faction, true),
        CardEffect::If { then, .. } | CardEffect::May { then } => {
            check_effect(then, faction, subject)
        }
        CardEffect::Choose { options } => {
            if options.len() < 2 {
                return Err("a choice needs at least two options".into());
            }
            options
                .iter()
                .try_for_each(|option| check_effect(option, faction, subject))
        }
        CardEffect::UnlessOpponentPays {
            pay,
            reward,
            otherwise,
        } => {
            if pay.is_empty() {
                return Err("the opponent needs a way to pay".into());
            }
            if let Some(reward) = reward {
                check_effect(reward, faction, subject)?;
            }
            check_effect(otherwise, faction, subject)
        }
        CardEffect::ForEachDie { each, .. } => check_effect(each, faction, subject),
        CardEffect::DestroyOwnUnit { units, then } => {
            if !units.is_empty() {
                own_units(units)?;
            }
            check_effect(then, faction, subject)
        }
        CardEffect::SpendAnyDice { up_to, each, .. } => {
            if let Some(up_to) = up_to {
                positive(*up_to)?;
            }
            check_effect(each, faction, subject)
        }
        CardEffect::RallyAll
        | CardEffect::PreventRout { .. }
        | CardEffect::RepeatDamageStep
        | CardEffect::OpponentDiscardsPlayed
        | CardEffect::DestroyOpponentUnit { .. }
        | CardEffect::OpponentDestroysUnit { .. }
        | CardEffect::RoutOpponentUnits { .. }
        | CardEffect::RoutOpponentUnit => Ok(()),
        CardEffect::BringUnit {
            units,
            level_up_to_count_of,
        } => {
            if !units.is_empty() {
                own_units(units)?;
            }
            if let Some(kind) = level_up_to_count_of {
                own_units(std::slice::from_ref(kind))?;
            }
            let ground = |kind: &String| {
                faction
                    .unit(kind)
                    .is_some_and(|unit| unit.class == UnitClass::Ground)
            };
            if units.iter().all(ground) {
                Ok(())
            } else {
                Err("only ground units are brought to a world".into())
            }
        }
        CardEffect::ReplaceUnit { from, to } => {
            own_units(&[from.clone(), to.clone()])?;
            let class = |kind: &String| faction.unit(kind).map(|unit| unit.class);
            if class(from) == class(to) && from != to {
                Ok(())
            } else {
                Err("a unit is replaced by another kind of the same class".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::builtin;

    fn check(text: &str) -> Result<(), ContentError> {
        let factions = FactionCatalog::from_toml(builtin::FACTIONS).unwrap();
        CombatCardCatalog::from_toml(text)?.validate(&factions)
    }

    fn error_after(replace: &str, with: &str) -> String {
        assert!(
            builtin::COMBAT_CARDS.contains(replace),
            "no `{replace}` in combat cards"
        );
        match check(&builtin::COMBAT_CARDS.replacen(replace, with, 1)) {
            Err(error) => error.to_string(),
            Ok(()) => panic!("`{with}` must be rejected"),
        }
    }

    #[test]
    fn builtin_cards_are_valid() {
        check(builtin::COMBAT_CARDS).unwrap();
        let catalog = CombatCardCatalog::from_toml(builtin::COMBAT_CARDS).unwrap();
        assert_eq!(catalog.deck_of("wardens").len(), COMBAT_DECK_SIZE);
        assert_eq!(catalog.deck_of("choir").len(), COMBAT_DECK_SIZE);
    }

    #[test]
    fn rejects_bad_cards() {
        assert!(
            error_after(r#"id = "enamel_bulwark""#, r#"id = "undying_lantern""#)
                .contains("duplicate")
        );
        assert!(error_after(r#"faction = "choir""#, r#"faction = "nobody""#).contains("unknown"));
        assert!(error_after("copies = 2", "copies = 3").contains("copies"));
        assert!(error_after("level = 0\ncost = 0", "level = 0").contains("both"));
        assert!(error_after("level = 3", "level = 4").contains("level"));
        // Базовая карта, ставшая улучшением, оставляет в колоде восемь карт.
        assert!(
            error_after(
                "id = \"far_watch\"\nfaction = \"wardens\"\ncopies = 2",
                "id = \"far_watch\"\nfaction = \"wardens\"\ncopies = 2\nlevel = 0\ncost = 0"
            )
            .contains("basic combat deck")
        );
        assert!(
            error_after(
                r#"from = "novice", to = "blade_cantor""#,
                r#"from = "novice", to = "herald_corvette""#
            )
            .contains("same class")
        );
        assert!(
            error_after(
                r#"units = ["watcher", "plated_guard"]"#,
                r#"units = ["watcher", "lantern_frigate"]"#
            )
            .contains("ground")
        );
        assert!(
            error_after(r#"requires = ["novice""#, r#"requires = ["watcher""#)
                .contains("requisite")
        );
        assert!(
            error_after(r#"units = ["novice""#, r#"units = ["watcher""#)
                .contains("not the faction's")
        );
        assert!(
            error_after(
                r#"die = "rolled", count = 1"#,
                r#"die = "rolled", count = 0"#
            )
            .contains("positive")
        );
        assert!(error_after(r#"effect = "peek_card""#, r#"effect = "peek""#).contains("parse"));
        assert!(
            error_after(
                r#"effect = "peek_card""#,
                r#"effect = "destroy_routed_unit""#
            )
            .contains("inside a trigger")
        );
        assert!(
            error_after(
                r#"units = ["novice"], at = "other_world_in_system""#,
                r#"units = ["herald_corvette"], at = "other_world_in_system""#
            )
            .contains("ground")
        );
        assert!(error_after("icons = { offence = 1 }", "icons = { valour = 1 }").contains("parse"));
    }
}
