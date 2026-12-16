//! Бой: подготовка, три раунда исполнения, итог, отступление и захват построек.
//!
//! Правила описаны в разделе «Бой» `docs/rules-model.md`, окна и вопросы к модификаторам
//! в `docs/effect-hooks.md`. Устройство модуля:
//!
//! | Файл | Что в нём |
//! |---|---|
//! | `mod.rs` | Вход в бой ([`CombatSetup`]), итог ([`CombatOutcome`]), окна боя, очередь отложенных боёв |
//! | `state.rs` | Состояние идущего боя в `GameState::combat`: кубики, жетоны, подкрепления, карты |
//! | `forces.rs` | Участники боя, стартовая сила, боевой дух, здоровье целей |
//! | `frame.rs` | Шаг боя: стадии от броска до уборки |
//! | `damage.rs` | Распределение урона, общее с орбитальным ударом |
//! | `retreat.rs` | Отступление: куда можно, выбор, уничтожение, если некуда |
//!
//! Вход в бой: наступление кладёт в стек `Frame::Combat(CombatFrame::new(setup))`. Бой,
//! возникший не из наступления, ставится в очередь [`defer`] и начинается, когда закончится
//! текущее действие: после текущего боя или после исполнения приказа.

mod damage;
mod forces;
mod frame;
mod retreat;
mod state;

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::ops::movement::Movement;
use crate::pieces::UnitId;
use crate::player::Seat;
use crate::state::GameState;

pub(crate) use damage::DamageFrame;
pub use forces::TotalSources;
pub(crate) use forces::{Fighter, fighters, meets_requisite, morale, sources};
pub(crate) use frame::CombatFrame;
pub use retreat::RetreatBlocked;
pub(crate) use retreat::{RetreatFrame, blocked_reason, destinations as retreat_destinations};
pub use state::{
    Combat, CombatCardId, CombatSide, CombatTokens, Combatant, DamageResult, Icons, PlayedCard,
    ReinforcementToken, Role, Victory,
};

/// С чем бой начинается.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatSetup {
    pub area: AreaId,
    /// Тот, кто ввёл отряды в спорную область.
    pub attacker: Seat,
    pub defender: Seat,
    /// Бой начат наступлением, а не способностью.
    pub by_advance: bool,
    /// Откуда пришёл каждый атакующий отряд, вошедший наступлением. Отступать атакующий
    /// может только туда; если список пуст, отступить нельзя.
    pub origins: Vec<(UnitId, AreaId)>,
}

impl CombatSetup {
    /// Бой после наступления в спорную область.
    pub(crate) fn after_advance(state: &GameState, area: AreaId, movement: &Movement) -> Self {
        let attacker = movement.seat;
        let defender = state
            .pieces()
            .owners(area)
            .into_iter()
            .find(|&owner| owner != attacker)
            .expect("a contested area has a second owner");
        let origins = movement
            .origins
            .iter()
            .copied()
            .filter(|&(unit, _)| state.pieces().unit(unit).is_some_and(|u| u.area == area))
            .collect();
        Self {
            area,
            attacker,
            defender,
            by_advance: true,
            origins,
        }
    }

    /// Бой в области, ставшей спорной из-за способности: атакующий — тот, чьи отряды
    /// туда попали. Отряды пришли не наступлением, поэтому отступить ему некуда.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn by_effect(state: &GameState, area: AreaId, attacker: Seat) -> Option<Self> {
        let defender = state
            .pieces()
            .owners(area)
            .into_iter()
            .find(|&owner| owner != attacker)?;
        Some(Self {
            area,
            attacker,
            defender,
            by_advance: false,
            origins: Vec::new(),
        })
    }
}

/// Итог боя для того, кто его начал.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatOutcome {
    pub area: AreaId,
    pub winner: Seat,
}

/// Окна боя: моменты, в которые способности могут вмешаться. Ядро открывает их всегда,
/// а `abilities::combat_window` решает, есть ли кому в них действовать.
///
/// Остальные места вмешательства из `docs/effect-hooks.md` устроены иначе: подсчёт урона
/// и распределение урона спрашивают слой модификаторов (`can_suffer_damage`,
/// `can_gain_combat_tokens`, `can_be_routed`), «отряд дрогнул» — триггер на событие
/// `UnitRouted`, розыгрыш карты — стадия `ResolveCard`, конец раунда исполнения снимает
/// жетоны и эффекты со сроком `ExecutionRound`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatWindow {
    /// После стартового броска: кубики и жетоны от приказа или замысла.
    Start,
    /// После решения о подкреплениях: бесплатные жетоны сверх предела.
    Reinforcements,
    /// Обе карты раунда лежат лицом вниз: подсмотреть карту соперника.
    CardsChosen,
    /// Начало шага урона: сбросить замысел, чтобы вернуть отряд в строй, получить жетоны
    /// или увести отряды из боя.
    DamageStart,
    /// Конец шага урона: привести в дрожь отряд соперника, уничтожить постройку,
    /// повторить шаг урона.
    DamageEnd,
    /// Победитель определён, отступление и захват позади; дальше уборка.
    End,
}

/// Поставить бой в очередь отложенных. Он начнётся после текущего боя или после
/// исполнения текущего приказа, если область к тому времени останется спорной.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn defer(state: &mut GameState, setup: CombatSetup) {
    state.deferred_combats.push_back(setup);
}

/// Следующий отложенный бой, если область всё ещё спорная.
pub(crate) fn next_deferred(state: &mut GameState) -> Option<CombatFrame> {
    while let Some(setup) = state.deferred_combats.pop_front() {
        let owners = state.pieces().owners(setup.area);
        if owners.contains(&setup.attacker) && owners.contains(&setup.defender) {
            return Some(CombatFrame::new(setup));
        }
    }
    None
}
