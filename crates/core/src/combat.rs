//! Бой. ЗАГЛУШКА: здесь только шов, через который в бой входят приказы.
//!
//! Бой целиком (кубики, подкрепления, три раунда исполнения с тайным выбором карт,
//! распределение урона, боевой дух, отступление, захват построек) реализуется следующим
//! этапом в этом модуле, см. раздел «Бой» в `docs/rules-model.md`. Сейчас
//! [`CombatFrame`] сразу заканчивает бой победой защитника и уничтожает атакующие отряды
//! в спорной области, чтобы партия могла продолжаться.
//!
//! Как подключить настоящий бой:
//!
//! - вход остаётся прежним: наступление кладёт в стек `Frame::Combat(CombatFrame::new(setup))`,
//!   способности, сделавшие область спорной, будут делать так же;
//! - [`CombatFrame`] получает собственные стадии вместо `Stage::Placeholder` и реализует
//!   `requests` и `answer` для решений боя; одновременный тайный выбор карт хранится
//!   в `decision::SecretChoices`, а запросы выдаются обоим игрокам сразу;
//! - карты и способности, которые останавливаются на запросе к сопернику, кладут поверх боя
//!   свои шаги, а бой продолжается в `resume`;
//! - по окончании боя шаг возвращает `FrameResult::Combat` с [`CombatOutcome`] и снимает
//!   модификаторы и триггеры со сроком `Duration::Combat`.

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::content::Content;
use crate::decision::DecisionRequest;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step};
use crate::event::{DestroyCause, EventKind};
use crate::modifiers::Duration;
use crate::ops::movement::Movement;
use crate::pieces::UnitId;
use crate::player::Seat;
use crate::state::GameState;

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
}

/// Итог боя для того, кто его начал.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatOutcome {
    pub area: AreaId,
    pub winner: Seat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    /// ЗАГЛУШКА вместо всех стадий боя.
    Placeholder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CombatFrame {
    setup: CombatSetup,
    stage: Stage,
}

impl CombatFrame {
    pub fn new(setup: CombatSetup) -> Self {
        Self {
            setup,
            stage: Stage::Placeholder,
        }
    }
}

impl Step for CombatFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        let Stage::Placeholder = self.stage;
        let CombatSetup {
            area,
            attacker,
            defender,
            ..
        } = self.setup;
        ctx.emit(EventKind::CombatStarted {
            area,
            attacker,
            defender,
        });
        // ЗАГЛУШКА: защитник побеждает без розыгрыша, атакующие отряды уничтожаются.
        let attackers: Vec<UnitId> = ctx
            .state
            .pieces
            .units_in(area)
            .filter(|unit| unit.owner == attacker)
            .map(|unit| unit.id)
            .collect();
        for unit in attackers {
            effects::destroy_unit(ctx, unit, DestroyCause::Combat);
        }
        ctx.emit(EventKind::CombatEnded {
            area,
            winner: defender,
        });
        ctx.state.modifiers.expire(Duration::ExecutionRound);
        ctx.state.modifiers.expire(Duration::Combat);
        ctx.state.triggers.expire(Duration::ExecutionRound);
        ctx.state.triggers.expire(Duration::Combat);
        Flow::Done(FrameResult::Combat(CombatOutcome {
            area,
            winner: defender,
        }))
    }

    fn requests(&self, _content: &Content, _state: &GameState) -> Vec<DecisionRequest> {
        Vec::new()
    }
}
