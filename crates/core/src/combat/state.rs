//! Состояние идущего боя. Лежит в `GameState::combat`, пока бой не закончится.
//!
//! Здесь собрано всё, что бой должен помнить по `docs/effect-hooks.md`: кубики, боевые
//! жетоны, введённые подкрепления, руки и сыгранные карты каждой стороны, откуда пришли
//! атакующие отряды, номер раунда исполнения и итог. Модификаторы и триггеры со сроком
//! «до конца раунда исполнения» и «до конца боя» лежат в общих `modifiers` и `triggers`.

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::decision::SecretChoices;
use crate::dice::{DicePool, Face};
use crate::pieces::{StructureId, UnitId};
use crate::player::Seat;

/// Сторона боя.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Attacker,
    Defender,
}

impl Role {
    pub fn opponent(self) -> Role {
        match self {
            Role::Attacker => Role::Defender,
            Role::Defender => Role::Attacker,
        }
    }
}

/// Значки атаки, защиты и боевого духа.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Icons {
    pub offence: u8,
    pub defence: u8,
    pub morale: u8,
}

/// Идентификатор боевой карты из `content/combat.toml`.
impl Icons {
    pub fn is_empty(&self) -> bool {
        *self == Icons::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CombatCardId(pub String);

/// Открытая карта на столе. Остаётся до конца боя, если её не сбросят.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayedCard {
    pub card: CombatCardId,
    /// Постоянные значки карты. Учитываются во всех следующих раундах и в итоге боя.
    pub icons: Icons,
    /// `false` у карты, сыгранной только ради значков: её способности не действуют.
    pub abilities: bool,
}

/// Жетон подкрепления в бою: отряд нулевого уровня без кубиков.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReinforcementToken {
    /// Номер жетона внутри стороны боя. Не меняется, пока жетон в бою.
    pub id: u8,
    pub routed: bool,
}

/// Боевые жетоны атаки и защиты. Снимаются в конце каждого раунда исполнения.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatTokens {
    pub offence: u8,
    pub defence: u8,
}

impl CombatTokens {
    pub fn count(self, face: Face) -> u8 {
        match face {
            Face::Offence => self.offence,
            Face::Defence => self.defence,
            Face::Morale => 0,
        }
    }
}

/// Участник боя, которому можно направить урон.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "combatant", rename_all = "snake_case")]
pub enum Combatant {
    Unit { unit: UnitId },
    Reinforcement { token: u8 },
    Bastion { structure: StructureId },
}

/// Чем закончился урон для одной цели.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageResult {
    Destroyed,
    Routed,
    /// Цель уцелела и не дрогнула: бастион, уже дрогнувший отряд, отряд под запретом
    /// дрогнуть или любой отряд при орбитальном ударе.
    Ignored,
}

/// Как определён победитель боя.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Victory {
    /// У защитника в начале боя не было ни недрогнувших отрядов, ни бастиона.
    Unopposed,
    /// После урона силы остались только у одной стороны.
    Elimination,
    /// Сравнение боевого духа; при равенстве побеждает защитник.
    Morale,
}

/// Одна сторона боя.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatSide {
    pub seat: Seat,
    pub dice: DicePool,
    pub tokens: CombatTokens,
    pub reinforcements: Vec<ReinforcementToken>,
    next_token: u8,
    /// Рука боевых карт. Скрыта от соперника и зрителей.
    pub hand: Vec<CombatCardId>,
    /// Карта, выбранная в этом раунде и ещё не раскрытая. Скрыта до раскрытия.
    pub face_down: Option<CombatCardId>,
    /// Соперник подсмотрел карту, лежащую лицом вниз. Сбрасывается при раскрытии.
    pub face_down_seen: bool,
    /// Открытые карты на столе, включая сыгранные только ради значков.
    pub played: Vec<PlayedCard>,
    /// Урон, который сторона получит на текущем шаге урона.
    pub pending_damage: u8,
    /// Значки чужой карты, полученные способностью до конца раунда исполнения.
    #[serde(default, skip_serializing_if = "Icons::is_empty")]
    pub borrowed: Icons,
}

impl CombatSide {
    pub fn new(seat: Seat) -> Self {
        Self {
            seat,
            dice: DicePool::default(),
            tokens: CombatTokens::default(),
            reinforcements: Vec::new(),
            next_token: 0,
            hand: Vec::new(),
            face_down: None,
            face_down_seen: false,
            played: Vec::new(),
            pending_damage: 0,
            borrowed: Icons::default(),
        }
    }

    /// Ввести в бой ещё один жетон подкрепления, недрогнувшим.
    pub fn add_reinforcement(&mut self) -> u8 {
        let id = self.next_token;
        self.next_token += 1;
        self.reinforcements
            .push(ReinforcementToken { id, routed: false });
        id
    }

    pub fn reinforcement_mut(&mut self, id: u8) -> Option<&mut ReinforcementToken> {
        self.reinforcements.iter_mut().find(|token| token.id == id)
    }

    pub fn remove_reinforcement(&mut self, id: u8) -> bool {
        let before = self.reinforcements.len();
        self.reinforcements.retain(|token| token.id != id);
        self.reinforcements.len() < before
    }

    /// Значки с карт на столе.
    pub fn card_icons(&self) -> Icons {
        self.played
            .iter()
            .map(|card| card.icons)
            .chain(std::iter::once(self.borrowed))
            .fold(Icons::default(), |sum, card| Icons {
                offence: sum.offence.saturating_add(card.offence),
                defence: sum.defence.saturating_add(card.defence),
                morale: sum.morale.saturating_add(card.morale),
            })
    }

    /// Атака или защита стороны: значки на кубиках, жетонах и открытых картах.
    pub fn total(&self, face: Face) -> u8 {
        let cards = self.card_icons();
        let from_cards = match face {
            Face::Offence => cards.offence,
            Face::Defence => cards.defence,
            Face::Morale => cards.morale,
        };
        u8::try_from(self.dice.count(face))
            .unwrap_or(u8::MAX)
            .saturating_add(self.tokens.count(face))
            .saturating_add(from_cards)
    }
}

/// Идущий бой.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Combat {
    pub area: AreaId,
    /// Бой на мире; иначе в пустоте. В пустоте нет бастионов и захвата построек,
    /// а жетоны подкрепления считаются кораблями.
    pub on_world: bool,
    pub attacker: CombatSide,
    pub defender: CombatSide,
    /// Бой начат наступлением, а не способностью.
    pub by_advance: bool,
    /// Откуда наступлением пришёл каждый атакующий отряд. По этому списку отступает
    /// атакующий, и сюда же не может отступить защитник.
    pub origins: Vec<(UnitId, AreaId)>,
    /// Номер раунда исполнения, 1–3. Ноль во время подготовки.
    pub round: u8,
    /// Тайный выбор карт текущего раунда, пока не ответили все.
    pub card_choice: Option<SecretChoices<CombatCardId>>,
    /// Победитель и как он определён. Пусто, пока бой не решён.
    pub outcome: Option<(Seat, Victory)>,
    /// Способность карты велела повторить шаг урона в этом раунде исполнения.
    #[serde(default)]
    pub repeat_damage: bool,
}

impl Combat {
    pub fn side(&self, role: Role) -> &CombatSide {
        match role {
            Role::Attacker => &self.attacker,
            Role::Defender => &self.defender,
        }
    }

    pub fn side_mut(&mut self, role: Role) -> &mut CombatSide {
        match role {
            Role::Attacker => &mut self.attacker,
            Role::Defender => &mut self.defender,
        }
    }

    pub fn seat(&self, role: Role) -> Seat {
        self.side(role).seat
    }

    /// Сторона игрока, если он участвует в бою.
    pub fn role_of(&self, seat: Seat) -> Option<Role> {
        [Role::Attacker, Role::Defender]
            .into_iter()
            .find(|&role| self.seat(role) == seat)
    }

    /// Все боевые карты игрока, вышедшие из колоды в этот бой: рука, карта лицом вниз,
    /// ещё не раскрытый тайный выбор и карты на столе.
    pub fn cards_of(&self, seat: Seat) -> Vec<CombatCardId> {
        let Some(role) = self.role_of(seat) else {
            return Vec::new();
        };
        let side = self.side(role);
        let mut cards = side.hand.clone();
        cards.extend(side.face_down.iter().cloned());
        cards.extend(side.played.iter().map(|played| played.card.clone()));
        if let Some(choice) = &self.card_choice {
            cards.extend(choice.answer_of(seat).cloned());
        }
        cards
    }

    /// Области, откуда наступлением пришли атакующие, без повторов, по возрастанию.
    pub fn origin_areas(&self) -> Vec<AreaId> {
        let mut areas: Vec<AreaId> = self.origins.iter().map(|&(_, area)| area).collect();
        areas.sort();
        areas.dedup();
        areas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_add_dice_tokens_and_cards() {
        let mut side = CombatSide::new(Seat(0));
        side.dice.gain(Face::Offence);
        side.dice.gain(Face::Offence);
        side.dice.gain(Face::Morale);
        side.tokens.defence = 2;
        side.played.push(PlayedCard {
            card: CombatCardId("x".into()),
            icons: Icons {
                offence: 1,
                defence: 0,
                morale: 2,
            },
            abilities: true,
        });
        assert_eq!(side.total(Face::Offence), 3);
        assert_eq!(side.total(Face::Defence), 2);
        assert_eq!(side.total(Face::Morale), 3);
    }

    #[test]
    fn reinforcement_tokens_keep_their_ids() {
        let mut side = CombatSide::new(Seat(0));
        let first = side.add_reinforcement();
        let second = side.add_reinforcement();
        assert!(side.remove_reinforcement(first));
        assert!(!side.remove_reinforcement(first));
        assert_eq!(
            side.reinforcements,
            [ReinforcementToken {
                id: second,
                routed: false
            }]
        );
        assert_eq!(side.add_reinforcement(), 2, "ids are not reused");
    }
}
