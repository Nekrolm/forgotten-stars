//! Слой модификаторов: вопросы правил, на которые способности могут влиять.
//!
//! Правила не проверяют условия напрямую там, где способность может их изменить. Вместо
//! этого они задают вопрос функции из этого модуля: сколько стоит отряд, можно ли пересечь
//! шторм, какова вместимость. Функция берёт базовый ответ по правилам и применяет действующие
//! модификаторы игрока. Список вопросов взят из `docs/effect-hooks.md`.
//!
//! У модификатора есть срок действия. Запрет сильнее разрешения.

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, SystemId};
use crate::content::{FactionDef, UnitDef};
use crate::orders::OrderKind;
use crate::pieces::{AreaStatus, StructureKind, UnitClass};
use crate::player::Seat;
use crate::state::GameState;

/// Больше пяти отрядов в одну область за одно перемещение ввести нельзя.
pub const MAX_UNITS_ENTERING: u8 = 5;
/// Обычно на мире может стоять одна постройка.
pub const STRUCTURES_PER_WORLD: u8 = 1;

/// Срок действия модификатора.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Duration {
    /// До конца раунда исполнения в бою.
    ExecutionRound,
    /// До конца боя.
    Combat,
    /// На время исполнения приказа.
    Order,
    /// До конца раунда партии.
    Round,
    Permanent,
}

/// Откуда взялся модификатор или триггер.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Source {
    /// Способность фракции по её идентификатору.
    Faction(String),
    /// Карта по её идентификатору.
    Card(String),
    /// Улучшение приказа по его идентификатору.
    Upgrade(String),
    /// Карта события по её идентификатору.
    Event(String),
}

/// Правило, которое способность может разрешить или запретить.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum Rule {
    /// Пересекать шторм при движении. `class: None` значит любые отряды.
    CrossStorm { class: Option<UnitClass> },
    /// Покупать отряды приказом развёртывания без своей фабрики в системе.
    DeployWithoutFactory,
    /// Отряды игрока становятся дрогнувшими, когда получают урон меньше здоровья.
    /// Обычно разрешено; способность может запретить.
    BecomeRouted,
    /// Игрок получает урон на шаге урона в бою. Обычно разрешено.
    SufferDamage,
    /// Игрок получает боевые жетоны. Обычно разрешено.
    GainCombatTokens,
    /// Игрок получает боевые жетоны этой грани. Обычно разрешено.
    GainCombatTokensOf { face: crate::dice::Face },
    /// Орбитальный удар по миру с бастионом. Обычно запрещено; бастион тогда получает
    /// урон как отряд.
    StrikeBastionWorld,
    /// Бастионы считаются фабриками при развёртывании; предел развёртывания меньше
    /// на 1 за каждый свой бастион в системе.
    BastionsAsFactories,
    /// Исполнять приказ стратегии без своих отрядов и построек в активной системе.
    StrategizeAbsent,
    /// Покупать постройку приказом развёртывания до отрядов.
    StructureBeforeUnits,
    /// Провести орбитальный удар после боя, начатого наступлением.
    StrikeAfterCombat,
}

/// Что именно меняет модификатор. Числовые поправки складываются.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case")]
pub enum Effect {
    Allow(Rule),
    Forbid(Rule),
    /// Поправка к цене отряда; `unit: None` значит к любому.
    UnitCost {
        unit: Option<String>,
        delta: i8,
    },
    /// Поправка к требованию уровня командования отряда.
    CommandRequirement {
        unit: Option<String>,
        delta: i8,
    },
    StructureCost {
        structure: Option<StructureKind>,
        delta: i8,
    },
    DeployLimit {
        delta: i8,
    },
    /// Сколько ещё построек разных видов может стоять на одном мире.
    ExtraStructuresPerWorld {
        extra: u8,
    },
    UnitCapacity {
        delta: i8,
    },
    /// Поправка к числу кубиков стартового броска в бою.
    CombatDice {
        delta: i8,
    },
    /// Кубик с этой гранью в начале боя, сверх стартового броска.
    StartingDie {
        face: crate::dice::Face,
    },
    /// Поправка к числу кубиков орбитального удара.
    StrikeDice {
        delta: i8,
    },
    /// Поправка к пределу жетонов подкрепления, которые можно ввести в бой.
    ReinforcementLimit {
        delta: i8,
    },
    /// Раскрытый приказ одного вида исполняется как приказ другого.
    OrderAs {
        printed: OrderKind,
        resolved: OrderKind,
    },
    /// Ничья пустота `area` служит путём наземных отрядов при наступлении, как своя, для
    /// `units` отрядов.
    VoidBridge {
        area: AreaId,
        units: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modifier {
    /// Игрок, к чьим вопросам применяется модификатор.
    pub owner: Seat,
    pub source: Source,
    pub duration: Duration,
    pub effect: Effect,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modifiers {
    active: Vec<Modifier>,
}

impl Modifiers {
    pub fn add(&mut self, modifier: Modifier) {
        self.active.push(modifier);
    }

    /// Снять все модификаторы с истёкшим сроком.
    pub fn expire(&mut self, duration: Duration) {
        self.active.retain(|modifier| modifier.duration != duration);
    }

    pub fn iter(&self) -> impl Iterator<Item = &Modifier> {
        self.active.iter()
    }

    fn of(&self, seat: Seat) -> impl Iterator<Item = &Effect> {
        self.active
            .iter()
            .filter(move |modifier| modifier.owner == seat)
            .map(|modifier| &modifier.effect)
    }

    /// Ответ на вопрос «да или нет»: запрет сильнее разрешения, разрешение сильнее базы.
    fn permits(&self, seat: Seat, base: bool, applies: impl Fn(&Rule) -> bool) -> bool {
        let mut allowed = base;
        for effect in self.of(seat) {
            match effect {
                Effect::Forbid(rule) if applies(rule) => return false,
                Effect::Allow(rule) if applies(rule) => allowed = true,
                _ => {}
            }
        }
        allowed
    }

    fn sum(&self, seat: Seat, pick: impl Fn(&Effect) -> Option<i8>) -> i16 {
        self.of(seat).filter_map(pick).map(i16::from).sum()
    }
}

fn adjust(base: u8, delta: i16) -> u8 {
    u8::try_from((i16::from(base) + delta).clamp(0, i16::from(u8::MAX))).expect("clamped")
}

fn matches_unit(filter: &Option<String>, unit: &UnitDef) -> bool {
    filter.as_ref().is_none_or(|id| *id == unit.id)
}

/// Цена отряда в снабжении для игрока сейчас, до скидки тайника.
pub fn unit_cost(state: &GameState, seat: Seat, unit: &UnitDef) -> u8 {
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::UnitCost {
            unit: filter,
            delta,
        } if matches_unit(filter, unit) => Some(*delta),
        _ => None,
    });
    adjust(unit.cost, delta)
}

/// Требование к уровню командования для отряда, до скидки кузни.
pub fn command_requirement(state: &GameState, seat: Seat, unit: &UnitDef) -> u8 {
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::CommandRequirement {
            unit: filter,
            delta,
        } if matches_unit(filter, unit) => Some(*delta),
        _ => None,
    });
    adjust(unit.level, delta)
}

/// Цена постройки в снабжении для игрока сейчас, до скидки тайника.
pub fn structure_cost(
    state: &GameState,
    seat: Seat,
    faction: &FactionDef,
    kind: StructureKind,
) -> u8 {
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::StructureCost { structure, delta } if structure.is_none_or(|s| s == kind) => {
            Some(*delta)
        }
        _ => None,
    });
    adjust(faction.structure_costs.of(kind), delta)
}

/// Нужна ли своя фабрика в системе для обычной покупки отрядов приказом развёртывания.
pub fn factory_required(state: &GameState, seat: Seat) -> bool {
    !state.modifiers.permits(seat, false, |rule| {
        matches!(rule, Rule::DeployWithoutFactory)
    })
}

/// Вместимость области для отрядов игрока.
pub fn unit_capacity(state: &GameState, seat: Seat, area: AreaId) -> u8 {
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::UnitCapacity { delta } => Some(*delta),
        _ => None,
    });
    adjust(state.board.area(area).base_capacity(), delta)
}

/// Предел развёртывания: сумма вместимостей своих миров с фабриками в системе.
/// Мир с двумя фабриками считается дважды. Без фабрик предел равен нулю, если только
/// способность не разрешает покупать без фабрики. Если бастионы считаются фабриками,
/// они добавляют вместимость своего мира, но предел меньше на 1 за каждый бастион.
pub fn deploy_limit(state: &GameState, seat: Seat, system: SystemId) -> u8 {
    let bastions_count = bastions_as_factories(state, seat);
    let mut base: u8 = 0;
    let mut bastions: u8 = 0;
    for area in state.board.areas_of(system) {
        if state.pieces.status(area.id, seat) != AreaStatus::Friendly {
            continue;
        }
        for structure in state.pieces.structures_in(area.id) {
            if structure.owner != seat {
                continue;
            }
            let counts = match structure.kind {
                StructureKind::Factory => true,
                StructureKind::Bastion if bastions_count => {
                    bastions = bastions.saturating_add(1);
                    true
                }
                _ => false,
            };
            if counts {
                base = base.saturating_add(unit_capacity(state, seat, area.id));
            }
        }
    }
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::DeployLimit { delta } => Some(*delta),
        _ => None,
    });
    adjust(base.saturating_sub(bastions), delta)
}

/// Считаются ли бастионы игрока фабриками при развёртывании.
pub fn bastions_as_factories(state: &GameState, seat: Seat) -> bool {
    state.modifiers.permits(seat, false, |rule| {
        matches!(rule, Rule::BastionsAsFactories)
    })
}

/// Сколько построек может стоять на одном мире.
pub fn structures_per_world(state: &GameState, seat: Seat) -> u8 {
    let extra: u16 = state
        .modifiers
        .of(seat)
        .map(|effect| match effect {
            Effect::ExtraStructuresPerWorld { extra } => u16::from(*extra),
            _ => 0,
        })
        .sum();
    adjust(
        STRUCTURES_PER_WORLD,
        i16::try_from(extra).unwrap_or(i16::MAX),
    )
}

/// Может ли отряд этого класса пересечь шторм.
pub fn can_cross_storm(state: &GameState, seat: Seat, class: UnitClass) -> bool {
    state.modifiers.permits(seat, false, |rule| match rule {
        Rule::CrossStorm { class: filter } => filter.is_none_or(|c| c == class),
        _ => false,
    })
}

/// Сколько кубиков игрок бросает в начале боя. `base` — сумма боевой силы его
/// недрогнувших отрядов и бастиона; предел в восемь кубиков применяет сам бросок.
pub fn combat_dice(state: &GameState, seat: Seat, base: u8) -> u8 {
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::CombatDice { delta } => Some(*delta),
        _ => None,
    });
    adjust(base, delta)
}

/// Кубики, которые игрок получает в начале боя сверх броска.
pub fn starting_dice(state: &GameState, seat: Seat) -> Vec<crate::dice::Face> {
    state
        .modifiers
        .of(seat)
        .filter_map(|effect| match effect {
            Effect::StartingDie { face } => Some(*face),
            _ => None,
        })
        .collect()
}

/// Сколько кубиков игрок бросает при орбитальном ударе. `base` — сумма боевой силы
/// участвующих кораблей.
pub fn strike_dice(state: &GameState, seat: Seat, base: u8) -> u8 {
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::StrikeDice { delta } => Some(*delta),
        _ => None,
    });
    adjust(base, delta)
}

/// Сколько жетонов подкрепления игрок может ввести в бой. `units` — число его отрядов
/// в бою; бастион в счёт не идёт.
pub fn reinforcement_limit(state: &GameState, seat: Seat, units: u8) -> u8 {
    let delta = state.modifiers.sum(seat, |effect| match effect {
        Effect::ReinforcementLimit { delta } => Some(*delta),
        _ => None,
    });
    adjust(units, delta)
}

/// Может ли отряд игрока стать дрогнувшим от урона.
pub fn can_be_routed(state: &GameState, seat: Seat) -> bool {
    state
        .modifiers
        .permits(seat, true, |rule| matches!(rule, Rule::BecomeRouted))
}

/// Получает ли игрок урон на шаге урона в бою.
pub fn can_suffer_damage(state: &GameState, seat: Seat) -> bool {
    state
        .modifiers
        .permits(seat, true, |rule| matches!(rule, Rule::SufferDamage))
}

/// Может ли игрок получать боевые жетоны.
pub fn can_gain_combat_tokens(state: &GameState, seat: Seat) -> bool {
    state
        .modifiers
        .permits(seat, true, |rule| matches!(rule, Rule::GainCombatTokens))
}

/// Может ли игрок получить боевой жетон этой грани.
pub fn can_gain_combat_token(state: &GameState, seat: Seat, face: crate::dice::Face) -> bool {
    can_gain_combat_tokens(state, seat)
        && state.modifiers.permits(
            seat,
            true,
            |rule| matches!(rule, Rule::GainCombatTokensOf { face: f } if *f == face),
        )
}

/// Разрешено ли правило, которое обычно запрещено.
pub fn allows(state: &GameState, seat: Seat, rule: Rule) -> bool {
    state.modifiers.permits(seat, false, |r| *r == rule)
}

/// Ничья пустота, которая служит игроку путём наземных отрядов, и на сколько отрядов.
pub fn void_bridge(state: &GameState, seat: Seat) -> Option<(AreaId, u8)> {
    state.modifiers.of(seat).find_map(|effect| match effect {
        Effect::VoidBridge { area, units } => Some((*area, *units)),
        _ => None,
    })
}

/// Может ли игрок провести орбитальный удар по миру с бастионом.
pub fn can_strike_bastion_world(state: &GameState, seat: Seat) -> bool {
    state
        .modifiers
        .permits(seat, false, |rule| matches!(rule, Rule::StrikeBastionWorld))
}

/// Сколько своих отрядов может оказаться в области после перемещения.
pub fn max_units_entering(_state: &GameState, _seat: Seat) -> u8 {
    MAX_UNITS_ENTERING
}

/// Каким приказом исполняется раскрытый жетон.
pub fn resolved_order_kind(state: &GameState, seat: Seat, printed: OrderKind) -> OrderKind {
    state
        .modifiers
        .of(seat)
        .find_map(|effect| match effect {
            Effect::OrderAs {
                printed: from,
                resolved,
            } if *from == printed => Some(*resolved),
            _ => None,
        })
        .unwrap_or(printed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    fn with(effect: Effect, duration: Duration) -> GameState {
        let mut state = testkit::duel_state();
        state.modifiers.add(Modifier {
            owner: Seat(0),
            source: Source::Card("test".into()),
            duration,
            effect,
        });
        state
    }

    #[test]
    fn unit_cost_takes_deltas_and_never_drops_below_zero() {
        let content = testkit::content();
        let unit = content.faction("wardens").unwrap().unit("watcher").unwrap();
        let state = with(
            Effect::UnitCost {
                unit: Some("watcher".into()),
                delta: -5,
            },
            Duration::Order,
        );
        assert_eq!(unit_cost(&state, Seat(0), unit), 0);
        // Модификатор действует только на своего владельца и на указанный отряд.
        assert_eq!(unit_cost(&state, Seat(1), unit), unit.cost);
        let other = content
            .faction("wardens")
            .unwrap()
            .unit("siege_ark")
            .unwrap();
        assert_eq!(unit_cost(&state, Seat(0), other), other.cost);
    }

    #[test]
    fn forbid_beats_allow_for_storm_crossing() {
        let mut state = with(
            Effect::Allow(Rule::CrossStorm {
                class: Some(UnitClass::Ship),
            }),
            Duration::Order,
        );
        assert!(can_cross_storm(&state, Seat(0), UnitClass::Ship));
        assert!(!can_cross_storm(&state, Seat(0), UnitClass::Ground));
        assert!(!can_cross_storm(&state, Seat(1), UnitClass::Ship));
        state.modifiers.add(Modifier {
            owner: Seat(0),
            source: Source::Card("ban".into()),
            duration: Duration::Round,
            effect: Effect::Forbid(Rule::CrossStorm { class: None }),
        });
        assert!(!can_cross_storm(&state, Seat(0), UnitClass::Ship));
    }

    #[test]
    fn modifiers_expire_by_duration() {
        let mut state = with(Effect::Allow(Rule::DeployWithoutFactory), Duration::Order);
        assert!(!factory_required(&state, Seat(0)));
        state.modifiers.expire(Duration::Round);
        assert!(!factory_required(&state, Seat(0)));
        state.modifiers.expire(Duration::Order);
        assert!(factory_required(&state, Seat(0)));
    }

    #[test]
    fn deploy_limit_sums_capacity_of_friendly_worlds_with_own_factories() {
        let state = testkit::duel_state();
        let home = state.board.system_by_tile("home-wardens").unwrap();
        let factory_world = state.board.world_by_id("osselun").unwrap();
        assert_eq!(
            deploy_limit(&state, Seat(0), home),
            state.board.area(factory_world).base_capacity()
        );
        // У соперника в этой системе фабрик нет.
        assert_eq!(deploy_limit(&state, Seat(1), home), 0);

        let boosted = with(Effect::DeployLimit { delta: 2 }, Duration::Order);
        assert_eq!(
            deploy_limit(&boosted, Seat(0), home),
            state.board.area(factory_world).base_capacity() + 2
        );
    }

    #[test]
    fn capacity_and_structure_limits_can_be_raised() {
        let state = with(Effect::UnitCapacity { delta: 1 }, Duration::Permanent);
        let void = state.board.areas().iter().find(|a| a.is_void()).unwrap().id;
        assert_eq!(unit_capacity(&state, Seat(0), void), 4);
        assert_eq!(structures_per_world(&state, Seat(0)), 1);
        let state = with(
            Effect::ExtraStructuresPerWorld { extra: 1 },
            Duration::Permanent,
        );
        assert_eq!(structures_per_world(&state, Seat(0)), 2);
    }

    #[test]
    fn combat_questions_default_to_the_rules_and_take_modifiers() {
        let state = testkit::duel_state();
        assert!(can_be_routed(&state, Seat(0)));
        assert!(can_suffer_damage(&state, Seat(0)));
        assert!(can_gain_combat_tokens(&state, Seat(0)));
        assert!(!can_strike_bastion_world(&state, Seat(0)));
        assert_eq!(combat_dice(&state, Seat(0), 4), 4);
        assert_eq!(reinforcement_limit(&state, Seat(0), 2), 2);

        let state = with(Effect::Forbid(Rule::BecomeRouted), Duration::ExecutionRound);
        assert!(!can_be_routed(&state, Seat(0)));
        assert!(can_be_routed(&state, Seat(1)));
        let state = with(Effect::Forbid(Rule::SufferDamage), Duration::ExecutionRound);
        assert!(!can_suffer_damage(&state, Seat(0)));
        let state = with(Effect::Forbid(Rule::GainCombatTokens), Duration::Combat);
        assert!(!can_gain_combat_tokens(&state, Seat(0)));
        let state = with(Effect::Allow(Rule::StrikeBastionWorld), Duration::Order);
        assert!(can_strike_bastion_world(&state, Seat(0)));
        let state = with(Effect::CombatDice { delta: 1 }, Duration::Combat);
        assert_eq!(combat_dice(&state, Seat(0), 4), 5);
        let state = with(Effect::StrikeDice { delta: -1 }, Duration::Order);
        assert_eq!(strike_dice(&state, Seat(0), 0), 0);
        let state = with(Effect::ReinforcementLimit { delta: 2 }, Duration::Combat);
        assert_eq!(reinforcement_limit(&state, Seat(0), 1), 3);
    }

    #[test]
    fn order_can_resolve_as_another_kind() {
        let state = with(
            Effect::OrderAs {
                printed: OrderKind::Dominate,
                resolved: OrderKind::Deploy,
            },
            Duration::Order,
        );
        assert_eq!(
            resolved_order_kind(&state, Seat(0), OrderKind::Dominate),
            OrderKind::Deploy
        );
        assert_eq!(
            resolved_order_kind(&state, Seat(0), OrderKind::Advance),
            OrderKind::Advance
        );
        assert_eq!(
            resolved_order_kind(&state, Seat(1), OrderKind::Dominate),
            OrderKind::Dominate
        );
    }
}
