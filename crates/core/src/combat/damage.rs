//! Распределение урона: в бою и при орбитальном ударе.
//!
//! Урон распределяет его получатель. Он выбирает свой бастион или недрогнувший отряд
//! (дрогнувший — только если все его отряды дрогнули и бастиона нет). Если оставшийся урон
//! не меньше здоровья цели, она уничтожается и урон уменьшается на её здоровье; шаг
//! повторяется. Иначе отряд дрожит (в бою), бастион урон игнорирует, и распределение
//! заканчивается. При орбитальном ударе уцелевшие не дрожат.
//!
//! Вариантами выбора служат различимые цели: по одной на вид и состояние отряда, на
//! состояние жетона подкрепления, на бастион. Если различимая цель одна или урона хватает
//! на всех, выбирать не из чего, и урон распределяется без запроса.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::combat::forces;
use crate::combat::state::{Combatant, DamageResult};
use crate::content::Content;
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step};
use crate::event::{DestroyCause, EventKind};
use crate::player::Seat;
use crate::state::GameState;

/// Откуда урон.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub(crate) enum DamageSource {
    /// Шаг урона в бою: участвуют жетоны подкрепления и бастионы, уцелевший отряд дрожит.
    Combat,
    /// Орбитальный удар. Бастион становится целью, только если удар по миру с бастионом
    /// разрешён способностью; тогда он получает урон как отряд.
    Strike { bastion: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DamageFrame {
    /// Кто получает и распределяет урон.
    seat: Seat,
    area: AreaId,
    remaining: u8,
    source: DamageSource,
}

/// Цель с признаками, по которым цели различимы для выбора.
struct Target {
    combatant: Combatant,
    routed: bool,
    bastion: bool,
    group: (u8, String, bool),
}

impl DamageFrame {
    pub fn combat(seat: Seat, area: AreaId, damage: u8) -> Self {
        Self {
            seat,
            area,
            remaining: damage,
            source: DamageSource::Combat,
        }
    }

    pub fn strike(seat: Seat, area: AreaId, damage: u8, bastion: bool) -> Self {
        Self {
            seat,
            area,
            remaining: damage,
            source: DamageSource::Strike { bastion },
        }
    }

    fn cause(&self) -> DestroyCause {
        match self.source {
            DamageSource::Combat => DestroyCause::Combat,
            DamageSource::Strike { .. } => DestroyCause::OrbitalStrike,
        }
    }

    fn on_world(&self, state: &GameState) -> bool {
        state.board().area(self.area).is_world()
    }

    /// Все, кто может получить этот урон, в любом состоянии.
    fn targets(&self, state: &GameState) -> Vec<Target> {
        let mut targets: Vec<Target> = forces::units(state, self.area, self.seat)
            .map(|unit| Target {
                combatant: Combatant::Unit { unit: unit.id },
                routed: unit.routed,
                bastion: false,
                group: (0, unit.kind.clone(), unit.routed),
            })
            .collect();
        if self.source == DamageSource::Combat {
            let combat = state.combat().expect("combat damage needs a combat");
            if let Some(role) = combat.role_of(self.seat) {
                targets.extend(combat.side(role).reinforcements.iter().map(|token| Target {
                    combatant: Combatant::Reinforcement { token: token.id },
                    routed: token.routed,
                    bastion: false,
                    group: (1, String::new(), token.routed),
                }));
            }
        }
        let bastions_hit = match self.source {
            DamageSource::Combat => true,
            DamageSource::Strike { bastion } => bastion,
        };
        if bastions_hit {
            targets.extend(
                forces::bastions(state, self.area, self.seat)
                    .into_iter()
                    .map(|structure| Target {
                        combatant: Combatant::Bastion { structure },
                        routed: false,
                        bastion: true,
                        group: (2, String::new(), false),
                    }),
            );
        }
        targets
    }

    /// Различимые цели, которые можно выбрать сейчас.
    fn options(&self, state: &GameState) -> Vec<Combatant> {
        let targets = self.targets(state);
        let any_standing = targets.iter().any(|t| t.bastion || !t.routed);
        let mut groups: BTreeMap<(u8, String, bool), Combatant> = BTreeMap::new();
        for target in targets {
            // Дрогнувших можно выбрать, только если все дрогнули и бастиона нет.
            if any_standing && target.routed {
                continue;
            }
            groups.entry(target.group).or_insert(target.combatant);
        }
        groups.into_values().collect()
    }

    fn total_health(&self, content: &Content, state: &GameState) -> u16 {
        let on_world = self.on_world(state);
        self.targets(state)
            .iter()
            .map(|t| {
                u16::from(forces::health(
                    content,
                    state,
                    self.seat,
                    on_world,
                    t.combatant,
                ))
            })
            .sum()
    }

    fn apply(&mut self, ctx: &mut Ctx<'_>, target: Combatant) {
        let on_world = self.on_world(ctx.state);
        let health = forces::health(ctx.content, ctx.state, self.seat, on_world, target);
        let owner = self.seat;
        if self.remaining >= health {
            self.remaining -= health;
            ctx.emit(EventKind::DamageSuffered {
                owner,
                target,
                damage: health,
                result: DamageResult::Destroyed,
            });
            match target {
                Combatant::Unit { unit } => effects::destroy_unit(ctx, unit, self.cause()),
                Combatant::Reinforcement { token } => {
                    effects::remove_reinforcement(ctx, owner, token);
                }
                Combatant::Bastion { structure } => {
                    effects::destroy_structure(ctx, structure, self.cause());
                }
            }
            return;
        }
        let damage = std::mem::take(&mut self.remaining);
        let routs = self.source == DamageSource::Combat
            && !matches!(target, Combatant::Bastion { .. })
            && effects::can_rout(ctx.state, owner, target);
        let result = if routs {
            DamageResult::Routed
        } else {
            DamageResult::Ignored
        };
        ctx.emit(EventKind::DamageSuffered {
            owner,
            target,
            damage,
            result,
        });
        if routs {
            effects::rout(ctx, owner, self.area, target);
        }
        // Улучшение удара может привести в дрожь уцелевших, получивших урон.
        if let (Combatant::Unit { unit }, Some(strike)) = (target, ctx.state.orbital.as_mut())
            && damage > 0
            && !strike.damaged.contains(&unit)
        {
            strike.damaged.push(unit);
        }
    }
}

impl Step for DamageFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            if self.remaining == 0 {
                return Flow::Done(FrameResult::Finished);
            }
            let options = self.options(ctx.state);
            let Some(&first) = options.first() else {
                // Целей не осталось: недобранный урон пропадает.
                self.remaining = 0;
                continue;
            };
            let no_choice = options.len() == 1
                || u16::from(self.remaining) >= self.total_health(ctx.content, ctx.state);
            if !no_choice {
                return Flow::Await;
            }
            self.apply(ctx, first);
        }
    }

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        vec![DecisionRequest {
            seat: self.seat,
            kind: DecisionKind::AssignDamage {
                area: self.area,
                damage: self.remaining,
            },
            options: self
                .options(state)
                .into_iter()
                .map(|target| Command::AssignDamage { target })
                .collect(),
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, _seat: Seat, command: Command) {
        let Command::AssignDamage { target } = command else {
            unreachable!("damage assignment got {command:?}");
        };
        self.apply(ctx, target);
    }
}
