//! Орбитальный удар после наступления без боя.
//!
//! Недрогнувшие корабли игрока из одной пустоты активной системы бьют по соседней (по
//! стороне, не по диагонали) вражеской планете той же системы. Ничья планета целью быть не
//! может; планета с бастионом — только если способность это разрешает, и тогда бастион
//! получает урон как отряд. Планета, где у врага одни постройки без бастиона, доступна:
//! урон никому не достанется, но окна удара откроются. Игрок бросает кубики по сумме
//! боевой силы участвующих кораблей, не больше восьми; отряды на планете получают урон по
//! числу выпавших значков атаки и распределяют его сами; уцелевшие не дрожат, недобранный
//! урон пропадает. Участвуют все недрогнувшие корабли выбранной пустоты: меньший набор
//! только уменьшил бы бросок.
//!
//! Стадии: выбор удара → объявление улучшений приказа (`abilities::upgrades`) и окно
//! `BeforeRoll` → бросок → улучшения и окно `AfterRoll` (получить, перевернуть,
//! перебросить кубики) → улучшения и окно `SpendDice` (кубики, которые способность
//! требует потратить, тратятся до урона) → урон → окно `AfterDamage`. Если целью выбран
//! мир с бастионом, улучшение, которое это разрешает, объявляется вместе с выбором цели.

use serde::{Deserialize, Serialize};

use crate::abilities;
use crate::abilities::UpgradePlace;
use crate::abilities::upgrades;
use crate::board::{AreaId, SystemId};
use crate::combat::DamageFrame;
use crate::content::{Content, OrderUpgradeId, UnitDef};
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::dice::{DicePool, Face};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step, faction_of};
use crate::event::EventKind;
use crate::modifiers;
use crate::pieces::{AreaStatus, StructureKind, UnitClass, UnitId};
use crate::player::Seat;
use crate::state::GameState;

/// Идущий орбитальный удар. Лежит в `GameState::orbital`, пока удар не закончится.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrbitalStrike {
    pub seat: Seat,
    /// Пустота, из которой бьют корабли.
    pub from: AreaId,
    pub target: AreaId,
    pub ships: Vec<UnitId>,
    pub dice: DicePool,
    /// Объявленные для этого удара улучшения приказа.
    #[serde(default)]
    pub upgrades: Vec<OrderUpgradeId>,
    /// Потрачен кубик устрашения: уцелевшие отряды, получившие урон, дрогнут.
    #[serde(default)]
    pub terror: bool,
    /// Отряды на мире-цели, получившие урон и уцелевшие.
    #[serde(default)]
    pub damaged: Vec<UnitId>,
    /// Вражеский отряд, выбранный способностью: он получает урон первым.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aimed: Option<UnitId>,
}

/// Окна орбитального удара, см. `docs/effect-hooks.md`. Выбор цели и распределение урона
/// устроены иначе: бастион спрашивается у слоя модификаторов
/// (`can_strike_bastion_world`), а урон распределяет `DamageFrame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrikeWindow {
    /// Цель выбрана, кубики ещё не брошены: объявить улучшения приказа.
    BeforeRoll,
    /// После броска: получить, перевернуть или перебросить кубики.
    AfterRoll,
    /// Потратить кубики ради эффектов до нанесения урона.
    SpendDice,
    /// Урон распределён: привести в дрожь отряд, получивший урон.
    AfterDamage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Choose,
    /// Объявить улучшения приказа для удара.
    BeforeRollUpgrades,
    BeforeRollWindow,
    Roll,
    AfterRollUpgrades,
    AfterRollWindow,
    SpendDiceUpgrades,
    SpendDiceWindow,
    Damage,
    AfterDamageWindow,
    Finish,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OrbitalFrame {
    seat: Seat,
    system: SystemId,
    stage: Stage,
}

/// Шаг орбитального удара, если в активной системе есть хоть одна цель.
pub(crate) fn offer(ctx: &mut Ctx<'_>, seat: Seat, system: SystemId) -> Option<Frame> {
    if targets(ctx.content, ctx.state, seat, system).is_empty() {
        return None;
    }
    Some(Frame::Orbital(OrbitalFrame {
        seat,
        system,
        stage: Stage::Choose,
    }))
}

fn unrouted_ships(state: &GameState, seat: Seat, void: AreaId) -> Vec<UnitId> {
    state
        .pieces()
        .units_in(void)
        .filter(|u| u.owner == seat && u.class == UnitClass::Ship && !u.routed)
        .map(|u| u.id)
        .collect()
}

/// Допустимые удары: пустота с кораблями и соседний вражеский мир той же системы. Мир
/// с бастионом доступен, если это разрешает способность или готовое улучшение приказа.
pub(crate) fn targets(
    content: &Content,
    state: &GameState,
    seat: Seat,
    system: SystemId,
) -> Vec<(AreaId, AreaId)> {
    let board = state.board();
    let bastion_allowed = upgrades::may_strike_bastion(content, state, seat);
    let mut result = Vec::new();
    for void in board.areas_of(system).filter(|area| area.is_void()) {
        if unrouted_ships(state, seat, void.id).is_empty() {
            continue;
        }
        for link in board.links(void.id) {
            // Соседство внутри системы; связь через границу систем ведёт в другую систему.
            if link.border.is_some() || !board.area(link.to).is_world() {
                continue;
            }
            if state.pieces().status(link.to, seat) != AreaStatus::Enemy {
                continue;
            }
            let bastion = state
                .pieces()
                .structures_in(link.to)
                .any(|s| s.kind == StructureKind::Bastion);
            if bastion && !bastion_allowed {
                continue;
            }
            result.push((void.id, link.to));
        }
    }
    result
}

fn strike(state: &GameState) -> &OrbitalStrike {
    state.orbital.as_ref().expect("strike is under way")
}

impl OrbitalFrame {
    fn window(&mut self, ctx: &mut Ctx<'_>, window: StrikeWindow, next: Stage) -> Option<Flow> {
        self.stage = next;
        abilities::strike_window(ctx, window).map(Flow::Push)
    }

    fn roll(&mut self, ctx: &mut Ctx<'_>) {
        let seat = self.seat;
        let ships = strike(ctx.state).ships.clone();
        let faction = faction_of(ctx.content, ctx.state, seat);
        let base = ships
            .iter()
            .filter_map(|&id| ctx.state.pieces().unit(id))
            .filter_map(|unit| faction.unit(&unit.kind))
            .map(|def: &UnitDef| def.strength)
            .fold(0, u8::saturating_add);
        let count = modifiers::strike_dice(ctx.state, seat, base);
        let pool = effects::roll_dice(ctx.state, usize::from(count));
        ctx.emit(EventKind::DiceRolled {
            seat,
            faces: pool.dice().to_vec(),
        });
        ctx.state
            .orbital
            .as_mut()
            .expect("strike is under way")
            .dice = pool;
        self.stage = Stage::AfterRollUpgrades;
    }

    fn upgrades(&mut self, ctx: &mut Ctx<'_>, place: UpgradePlace, next: Stage) -> Option<Flow> {
        self.stage = next;
        upgrades::offer(ctx, self.seat, self.system, place).map(Flow::Push)
    }

    fn damage(&mut self, ctx: &mut Ctx<'_>) -> Option<Flow> {
        self.stage = Stage::AfterDamageWindow;
        let strike = strike(ctx.state);
        let target = strike.target;
        let mut damage = u8::try_from(strike.dice.count(Face::Offence)).unwrap_or(u8::MAX);
        let aimed = strike.aimed;
        let owner = ctx
            .state
            .pieces()
            .owners(target)
            .into_iter()
            .find(|&owner| owner != self.seat)?;
        // Выбранный способностью отряд получает урон первым: погибает, если урона хватает,
        // иначе уцелевает, и распределение на этом кончается.
        if let Some(unit) = aimed
            && damage > 0
            && let Some(piece) = ctx.state.pieces().unit(unit).filter(|u| u.area == target)
        {
            let health = faction_of(ctx.content, ctx.state, piece.owner)
                .unit(&piece.kind)
                .map_or(1, |def| def.health);
            if damage >= health {
                damage -= health;
                effects::destroy_unit(ctx, unit, crate::event::DestroyCause::OrbitalStrike);
            } else {
                damage = 0;
                let strike = ctx.state.orbital.as_mut().expect("strike is under way");
                if !strike.damaged.contains(&unit) {
                    strike.damaged.push(unit);
                }
            }
        }
        let bastion = modifiers::can_strike_bastion_world(ctx.state, self.seat);
        (damage > 0).then(|| {
            Flow::Push(Frame::Damage(DamageFrame::strike(
                owner, target, damage, bastion,
            )))
        })
    }
}

impl Step for OrbitalFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            let flow = match self.stage {
                Stage::Choose => return Flow::Await,
                Stage::BeforeRollUpgrades => {
                    upgrades::declare_strike_dice(ctx, self.seat);
                    self.stage = Stage::BeforeRollWindow;
                    None
                }
                Stage::BeforeRollWindow => self.window(ctx, StrikeWindow::BeforeRoll, Stage::Roll),
                Stage::Roll => {
                    self.roll(ctx);
                    None
                }
                Stage::AfterRollUpgrades => {
                    self.upgrades(ctx, UpgradePlace::StrikeAfterRoll, Stage::AfterRollWindow)
                }
                Stage::AfterRollWindow => {
                    self.window(ctx, StrikeWindow::AfterRoll, Stage::SpendDiceUpgrades)
                }
                Stage::SpendDiceUpgrades => {
                    self.upgrades(ctx, UpgradePlace::StrikeSpend, Stage::SpendDiceWindow)
                }
                Stage::SpendDiceWindow => self.window(ctx, StrikeWindow::SpendDice, Stage::Damage),
                Stage::Damage => self.damage(ctx),
                Stage::AfterDamageWindow => {
                    upgrades::after_strike_damage(ctx);
                    self.window(ctx, StrikeWindow::AfterDamage, Stage::Finish)
                }
                Stage::Finish => {
                    let strike = ctx.state.orbital.take().expect("strike is under way");
                    let damage = u8::try_from(strike.dice.count(Face::Offence)).unwrap_or(u8::MAX);
                    ctx.emit(EventKind::OrbitalStrikeEnded {
                        seat: strike.seat,
                        target: strike.target,
                        damage,
                    });
                    self.stage = Stage::Finished;
                    None
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            };
            if let Some(flow) = flow {
                return flow;
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        if self.stage != Stage::Choose {
            return Vec::new();
        }
        let mut options: Vec<Command> = targets(content, state, self.seat, self.system)
            .into_iter()
            .map(|(from, target)| Command::OrbitalStrike { from, target })
            .collect();
        options.push(Command::Done);
        vec![DecisionRequest {
            seat: self.seat,
            kind: DecisionKind::OrbitalStrike {
                system: self.system,
            },
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match command {
            Command::OrbitalStrike { from, target } => {
                let ships = unrouted_ships(ctx.state, seat, from);
                ctx.state.orbital = Some(OrbitalStrike {
                    seat,
                    from,
                    target,
                    ships: ships.clone(),
                    dice: DicePool::default(),
                    upgrades: Vec::new(),
                    terror: false,
                    damaged: Vec::new(),
                    aimed: None,
                });
                ctx.emit(EventKind::OrbitalStrikeStarted {
                    seat,
                    from,
                    target,
                    ships,
                });
                let bastion = ctx
                    .state
                    .pieces()
                    .structures_in(target)
                    .any(|s| s.kind == StructureKind::Bastion);
                if bastion {
                    upgrades::declare_for_bastion(ctx, seat);
                }
                self.stage = Stage::BeforeRollUpgrades;
            }
            Command::Done => self.stage = Stage::Finished,
            other => unreachable!("orbital strike got {other:?}"),
        }
    }
}
