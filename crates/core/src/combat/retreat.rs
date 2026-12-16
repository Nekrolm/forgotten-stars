//! Отступление из боя.
//!
//! Общее для обеих сторон: все отступающие отряды уходят в одну область и становятся
//! дрогнувшими; корабли идут в пустоты, наземные отряды на миры по допустимому пути;
//! вместимость можно превысить, лишнее отступивший уничтожает сразу после отступления;
//! если отступать некуда, отряды уничтожаются.
//!
//! Атакующий отступает только туда, откуда наступлением пришёл хотя бы один его отряд этого
//! боя, и только если эта область не стала вражеской или спорной. Защитник отступает в свою
//! область, а если такой нет, в ничью; область лежит в системе боя или в соседней, но не
//! там, откуда пришли атакующие, и не в соседней системе, из которой они пришли.
//!
//! Шторм на границе систем отступлению мешает так же, как движению: ни корабли, ни путь
//! наземных отрядов через него не проходят, если способность не разрешает.
//!
//! Отступление посреди боя по способности карты кладёт этот же шаг со своим списком
//! отрядов: каждое отступление отдельное и может вести в свою область.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, Link, SystemId};
use crate::combat::state::Role;
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::{DestroyCause, EventKind};
use crate::flow::capacity::CapacityFrame;
use crate::modifiers;
use crate::pieces::{AreaStatus, UnitClass, UnitId};
use crate::player::Seat;
use crate::state::GameState;

/// Почему стороне некуда отступить. Клиент коротко показывает это в подсказке
/// к неактивной кнопке отступления.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetreatBlocked {
    /// Ни один атакующий отряд не пришёл наступлением: их поставили способностью.
    NotByAdvance,
    /// Области, откуда пришли атакующие, стали вражескими или спорными либо отрезаны
    /// штормом.
    OriginsClosed,
    /// У защитника рядом нет своей или ничьей области, до которой можно дойти.
    NoArea,
}

/// Почему отступить нельзя, если [`destinations`] пуст.
pub(crate) fn blocked_reason(role: Role, origins: &[AreaId]) -> RetreatBlocked {
    match role {
        Role::Attacker if origins.is_empty() => RetreatBlocked::NotByAdvance,
        Role::Attacker => RetreatBlocked::OriginsClosed,
        Role::Defender => RetreatBlocked::NoArea,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", content = "area", rename_all = "snake_case")]
enum Stage {
    Choose,
    /// Отступили в область: проверить там вместимость.
    Retreated(AreaId),
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RetreatFrame {
    seat: Seat,
    role: Role,
    /// Область боя.
    from: AreaId,
    units: Vec<UnitId>,
    /// Области, откуда наступлением пришли атакующие этого боя.
    origins: Vec<AreaId>,
    stage: Stage,
}

impl RetreatFrame {
    pub fn new(
        seat: Seat,
        role: Role,
        from: AreaId,
        units: Vec<UnitId>,
        origins: Vec<AreaId>,
    ) -> Self {
        Self {
            seat,
            role,
            from,
            units,
            origins,
            stage: Stage::Choose,
        }
    }

    /// Отступающие отряды, которые ещё стоят в области боя.
    fn present(&self, state: &GameState) -> Vec<UnitId> {
        self.units
            .iter()
            .copied()
            .filter(|&unit| {
                state
                    .pieces()
                    .unit(unit)
                    .is_some_and(|u| u.area == self.from && u.owner == self.seat)
            })
            .collect()
    }

    fn destinations(&self, state: &GameState) -> Vec<AreaId> {
        let Some(class) = self
            .present(state)
            .first()
            .and_then(|&unit| state.pieces().unit(unit))
            .map(|unit| unit.class)
        else {
            return Vec::new();
        };
        destinations(state, self.seat, self.role, self.from, class, &self.origins)
    }

    fn retreat_to(&mut self, ctx: &mut Ctx<'_>, to: AreaId) {
        let units = self.present(ctx.state);
        for &unit in &units {
            let piece = ctx.state.pieces.unit_mut(unit).expect("present");
            piece.area = to;
            piece.routed = true;
        }
        ctx.emit(EventKind::UnitsRetreated {
            seat: self.seat,
            units,
            from: self.from,
            to,
        });
        self.stage = Stage::Retreated(to);
    }
}

/// Куда могут отступить отряды игрока этого класса из области боя.
pub(crate) fn destinations(
    state: &GameState,
    seat: Seat,
    role: Role,
    from: AreaId,
    class: UnitClass,
    origins: &[AreaId],
) -> Vec<AreaId> {
    let board = state.board();
    let home = board.area(from).system;
    let fits =
        |area: AreaId| area != from && board.area(area).is_void() == (class == UnitClass::Ship);
    let status = |area: AreaId| state.pieces().status(area, seat);
    match role {
        Role::Attacker => origins
            .iter()
            .copied()
            .filter(|&area| fits(area))
            .filter(|&area| {
                matches!(
                    status(area),
                    AreaStatus::Friendly | AreaStatus::Uncontrolled
                )
            })
            .filter(|&area| reachable(state, seat, class, from, area))
            .collect(),
        Role::Defender => {
            let closed_systems: BTreeSet<SystemId> = origins
                .iter()
                .map(|&area| board.area(area).system)
                .filter(|&system| system != home)
                .collect();
            let mut systems = board.adjacent_systems(home);
            systems.push(home);
            let candidates: Vec<AreaId> = board
                .areas()
                .iter()
                .map(|area| area.id)
                .filter(|&area| {
                    let system = board.area(area).system;
                    systems.contains(&system)
                        && !closed_systems.contains(&system)
                        && !origins.contains(&area)
                        && fits(area)
                })
                .filter(|&area| reachable(state, seat, class, from, area))
                .collect();
            let friendly: Vec<AreaId> = candidates
                .iter()
                .copied()
                .filter(|&area| status(area) == AreaStatus::Friendly)
                .collect();
            if friendly.is_empty() {
                candidates
                    .into_iter()
                    .filter(|&area| status(area) == AreaStatus::Uncontrolled)
                    .collect()
            } else {
                friendly
            }
        }
    }
}

/// Можно ли дойти из области боя до области отступления.
///
/// Кораблям путь не нужен, но граница систем со штормом закрыта. Наземным отрядам нужен
/// допустимый путь: цепочка своих областей в системе боя и в системе назначения,
/// ведущая к миру назначения; соседний мир достижим всегда.
fn reachable(state: &GameState, seat: Seat, class: UnitClass, from: AreaId, to: AreaId) -> bool {
    let board = state.board();
    let can_cross = modifiers::can_cross_storm(state, seat, class);
    let passable = |link: &Link| {
        link.border
            .is_none_or(|border| !board.has_storm(border) || can_cross)
    };
    let (start, end) = (board.area(from).system, board.area(to).system);
    if class == UnitClass::Ship {
        if start == end {
            return true;
        }
        return board
            .border_between(start, end)
            .is_some_and(|border| !board.has_storm(border) || can_cross);
    }
    let allowed = [start, end];
    let mut reached = BTreeSet::from([from]);
    let mut frontier = vec![from];
    while let Some(area) = frontier.pop() {
        for link in board.links(area) {
            if !passable(link) {
                continue;
            }
            if link.to == to {
                return true;
            }
            if allowed.contains(&board.area(link.to).system)
                && state.pieces().status(link.to, seat) == AreaStatus::Friendly
                && reached.insert(link.to)
            {
                frontier.push(link.to);
            }
        }
    }
    false
}

impl Step for RetreatFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match self.stage {
                Stage::Choose => {
                    let units = self.present(ctx.state);
                    if units.is_empty() {
                        self.stage = Stage::Finished;
                        continue;
                    }
                    let destinations = self.destinations(ctx.state);
                    match destinations.as_slice() {
                        [] => {
                            ctx.emit(EventKind::RetreatImpossible {
                                seat: self.seat,
                                area: self.from,
                                reason: blocked_reason(self.role, &self.origins),
                            });
                            for unit in units {
                                effects::destroy_unit(ctx, unit, DestroyCause::NoRetreat);
                            }
                            self.stage = Stage::Finished;
                        }
                        &[only] => self.retreat_to(ctx, only),
                        _ => return Flow::Await,
                    }
                }
                Stage::Retreated(area) => {
                    self.stage = Stage::Finished;
                    return Flow::Push(Frame::Capacity(CapacityFrame::after_retreat(
                        self.seat, area,
                    )));
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            }
        }
    }

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        vec![DecisionRequest {
            seat: self.seat,
            kind: DecisionKind::Retreat { from: self.from },
            options: self
                .destinations(state)
                .into_iter()
                .map(|to| Command::Retreat { to })
                .collect(),
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, _seat: Seat, command: Command) {
        let Command::Retreat { to } = command else {
            unreachable!("retreat got {command:?}");
        };
        self.retreat_to(ctx, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::{Duration, Effect, Modifier, Rule, Source};
    use crate::system::Quadrant;
    use crate::testkit::{CHOIR, Scenario, WARDENS};

    #[test]
    fn attacker_returns_only_to_origins_that_stayed_free_and_reachable() {
        let mut scenario = Scenario::empty();
        let (ioskara, osselun) = (scenario.world("ioskara"), scenario.world("osselun"));
        let tirrem = scenario.world("tirrem");
        let origins = [osselun, tirrem];
        let ground = |s: &Scenario| {
            destinations(
                s.state(),
                WARDENS,
                Role::Attacker,
                ioskara,
                UnitClass::Ground,
                &origins,
            )
        };
        // Оссэлун соседний: путь есть всегда. До Тиррема нужна своя пустота n01.
        assert_eq!(ground(&scenario), [osselun]);
        scenario.unit(
            WARDENS,
            "lantern_frigate",
            scenario.area("n01", Quadrant::Sw),
        );
        assert_eq!(ground(&scenario), [osselun, tirrem]);
        // Область, ставшая вражеской или спорной, закрыта.
        scenario.unit(CHOIR, "novice", osselun);
        scenario.unit(WARDENS, "watcher", tirrem);
        scenario.unit(CHOIR, "novice", tirrem);
        assert!(ground(&scenario).is_empty());
        // Без мест, откуда пришли наступлением, отступать некуда.
        assert!(
            destinations(
                scenario.state(),
                WARDENS,
                Role::Attacker,
                ioskara,
                UnitClass::Ground,
                &[]
            )
            .is_empty()
        );
    }

    #[test]
    fn defender_prefers_friendly_areas_and_avoids_the_attackers_side() {
        let mut scenario = Scenario::empty();
        let from = scenario.area("n01", Quadrant::Ne);
        let origin = scenario.area("home-wardens", Quadrant::Sw);
        let ships = |s: &Scenario| {
            destinations(
                s.state(),
                CHOIR,
                Role::Defender,
                from,
                UnitClass::Ship,
                &[origin],
            )
        };
        // Ничьи пустоты n01 и n04; домашняя система атакующих закрыта, n02 за штормом,
        // n03 не соседняя.
        assert_eq!(
            ships(&scenario),
            [
                scenario.area("n01", Quadrant::Sw),
                scenario.area("n04", Quadrant::Ne),
                scenario.area("n04", Quadrant::Sw),
            ]
        );
        // Есть своя область: ничьи уже не подходят.
        let n02 = scenario.area("n02", Quadrant::Se);
        scenario.unit(CHOIR, "herald_corvette", n02);
        let n04 = scenario.area("n04", Quadrant::Ne);
        scenario.unit(CHOIR, "herald_corvette", n04);
        assert_eq!(ships(&scenario), [n04]);
        // Способность пропускает корабли через шторм.
        scenario.state_mut().modifiers.add(Modifier {
            owner: CHOIR,
            source: Source::Card("test".into()),
            duration: Duration::Combat,
            effect: Effect::Allow(Rule::CrossStorm { class: None }),
        });
        assert_eq!(ships(&scenario), [n02, n04]);
    }

    #[test]
    fn the_reason_names_why_a_side_cannot_retreat() {
        let area = AreaId(3);
        assert_eq!(
            blocked_reason(Role::Attacker, &[]),
            RetreatBlocked::NotByAdvance
        );
        assert_eq!(
            blocked_reason(Role::Attacker, &[area]),
            RetreatBlocked::OriginsClosed
        );
        assert_eq!(
            blocked_reason(Role::Defender, &[area]),
            RetreatBlocked::NoArea
        );
    }
}
