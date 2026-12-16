//! Розыгрыш способностей боевых карт.
//!
//! Карта описана в данных (`content/combat.toml`, [`CardEffect`]). Шаг [`CardFrame`] кладётся
//! поверх боя, когда карта раскрыта, и разыгрывает сначала абзацы общей способности, затем,
//! если в бою есть недрогнувший отряд нужного вида, абзацы способности отряда. Тот же шаг
//! разыгрывает реакцию на триггер, который поставила карта.
//!
//! Работа шага — очередь выражений. У каждого выражения есть план ([`Plan`]):
//!
//! - `Skip` — сейчас оно ничего не изменит (нет кубиков, нет дрогнувших, условие не
//!   выполнено), и оно пропускается без вопроса;
//! - `Auto` — выбирать нечего, оно разыгрывается сразу;
//! - `Ask` — нужен ответ игрока: владельца карты или его соперника. Если вариант один,
//!   выбирать не из чего, и он применяется без вопроса.
//!
//! Применение выражения может добавить в начало очереди продолжения: выбранный вариант,
//! часть после платы, награду заплатившему. Так эффект останавливается на запросе к другому
//! игроку и продолжается после ответа, а очередь сериализуется вместе с партией.
//!
//! Если розыгрыш вызвал триггеры, шаг уступает ход реакциям ([`Flow::Yield`]) и продолжается
//! после них: способность доигрывается целиком, следующая ждёт.

use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::board::AreaId;
use crate::combat::{
    Combat, CombatCardId, Combatant, RetreatFrame, Role, fighters, meets_requisite,
};
use crate::content::{
    CardDuration, CardEffect, CardTrigger, CombatCardDef, Condition, Content, Payment, PlaceAt,
    Target,
};
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::dice::Face;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step, faction_of};
use crate::event::{EventKind, PlacementSource};
use crate::modifiers::{self, Duration, Modifier, Rule, Source};
use crate::pieces::{AreaStatus, UnitClass};
use crate::player::Seat;
use crate::state::GameState;
use crate::triggers::{Trigger, TriggerEvent, Whose};

/// Выражение и тот, кто его разыгрывает.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Task {
    actor: Seat,
    effect: CardEffect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "work", rename_all = "snake_case")]
enum Work {
    Effect(Task),
    /// Дошли до способности отряда: проверить требование и разыграть её абзацы.
    UnitSection,
}

/// Что нужно, чтобы разыграть выражение сейчас.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Plan {
    Skip,
    Auto,
    Ask { seat: Seat, options: Vec<Command> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardFrame {
    /// Владелец карты.
    owner: Seat,
    card: CombatCardId,
    /// Участник боя, на которого сработал триггер: только у реакций.
    subject: Option<Combatant>,
    /// Шаг разыгрывает реакцию на триггер, а не раскрытую карту.
    reaction: bool,
    work: VecDeque<Work>,
    /// Отступление по способности: ляжет поверх этого шага при следующем запуске.
    retreat: Option<RetreatFrame>,
}

impl CardFrame {
    /// Розыгрыш раскрытой карты: общая способность, затем способность отряда.
    pub fn play(owner: Seat, def: &CombatCardDef) -> Self {
        let mut work: VecDeque<Work> = def
            .general
            .iter()
            .map(|effect| {
                Work::Effect(Task {
                    actor: owner,
                    effect: effect.clone(),
                })
            })
            .collect();
        if def.unit.is_some() {
            work.push_back(Work::UnitSection);
        }
        Self {
            owner,
            card: def.id.clone(),
            subject: None,
            reaction: false,
            work,
            retreat: None,
        }
    }

    /// Реакция на триггер карты: разыграть `effect` для участника `subject`.
    pub fn reaction(
        owner: Seat,
        card: CombatCardId,
        effect: CardEffect,
        subject: Combatant,
    ) -> Self {
        Self {
            owner,
            card,
            subject: Some(subject),
            reaction: true,
            work: VecDeque::from([Work::Effect(Task {
                actor: owner,
                effect,
            })]),
            retreat: None,
        }
    }

    /// Начать способность отряда, если требование выполнено. Оно больше не проверяется.
    fn unit_section(&mut self, ctx: &mut Ctx<'_>) {
        let def = ctx.content.combat_card(&self.card);
        let Some(unit) = &def.unit else {
            return;
        };
        let active = ctx.state.combat().is_some_and(|combat| {
            meets_requisite(ctx.content, ctx.state, combat, self.owner, &unit.requires)
        });
        ctx.emit(EventKind::CardUnitAbility {
            seat: self.owner,
            card: self.card.clone(),
            active,
        });
        if active {
            for effect in unit.abilities.iter().rev() {
                self.work.push_front(Work::Effect(Task {
                    actor: self.owner,
                    effect: effect.clone(),
                }));
            }
        }
    }

    fn plan(&self, content: &Content, state: &GameState, task: &Task) -> Plan {
        let Some(combat) = state.combat() else {
            return Plan::Skip;
        };
        let Some(scope) = Scope::new(content, state, combat, task.actor) else {
            return Plan::Skip;
        };
        scope.plan(&task.effect, self.subject)
    }

    /// Разыграть выражение с ответом игрока или без него. Продолжения встают в начало очереди.
    fn apply(&mut self, ctx: &mut Ctx<'_>, task: Task, command: Option<Command>) {
        let follow = self.resolve(ctx, task, command);
        for task in follow.into_iter().rev() {
            self.work.push_front(Work::Effect(task));
        }
    }

    #[allow(clippy::too_many_lines)]
    fn resolve(&mut self, ctx: &mut Ctx<'_>, task: Task, command: Option<Command>) -> Vec<Task> {
        let actor = task.actor;
        let Some(combat) = ctx.state.combat() else {
            return Vec::new();
        };
        let area = combat.area;
        let Some(role) = combat.role_of(actor) else {
            return Vec::new();
        };
        let opponent = combat.seat(role.opponent());
        match task.effect {
            CardEffect::GainDice { die, count } => {
                for _ in 0..count {
                    effects::gain_die(ctx, actor, die.face());
                }
            }
            CardEffect::GainTokens { token, count } => {
                for _ in 0..count {
                    effects::gain_combat_token(ctx, actor, token.face());
                }
            }
            CardEffect::GainTokensPerUnit { token, ref units } => {
                let count = standing_of_kinds(ctx.content, ctx.state, actor, units);
                for _ in 0..count {
                    effects::gain_combat_token(ctx, actor, token.face());
                }
            }
            CardEffect::LoseDice { face, count } => {
                effects::lose_dice(ctx, opponent, face, count, false);
            }
            CardEffect::LoseTokens { token, count } => {
                effects::lose_combat_tokens(ctx, opponent, token.face(), count);
            }
            CardEffect::SpendDice {
                face,
                count,
                ref then,
            } => {
                effects::lose_dice(ctx, actor, face, count, true);
                let next = Task {
                    actor,
                    effect: (**then).clone(),
                };
                return match command {
                    Some(command) => self.resolve(ctx, next, Some(command)),
                    None => vec![next],
                };
            }
            CardEffect::ConvertDice { to, up_to } => {
                if let Some(Command::ConvertDie { from }) = command {
                    effects::convert_die(ctx, actor, from, to);
                    if up_to > 1 {
                        return vec![Task {
                            actor,
                            effect: CardEffect::ConvertDice {
                                to,
                                up_to: up_to - 1,
                            },
                        }];
                    }
                }
            }
            CardEffect::RerollDice {
                target,
                face,
                count,
            } => {
                let seat = match target {
                    Target::Own => actor,
                    Target::Opponent => opponent,
                };
                effects::reroll_dice(ctx, seat, face, count);
            }
            CardEffect::Rally => {
                if let Some(Command::RallyUnit { target }) = command {
                    effects::rally(ctx, actor, area, target);
                }
            }
            CardEffect::RetreatUnit => {
                if let Some(Command::RetreatUnit { unit }) = command {
                    let combat = ctx.state.combat().expect("checked above");
                    self.retreat = Some(RetreatFrame::new(
                        actor,
                        role,
                        area,
                        vec![unit],
                        combat.origin_areas(),
                    ));
                }
            }
            CardEffect::PeekCard => {
                let combat = ctx.state.combat.as_mut().expect("checked above");
                let side = combat.side_mut(role.opponent());
                if let Some(card) = side.face_down.clone() {
                    side.face_down_seen = true;
                    ctx.emit_private(
                        actor,
                        EventKind::FaceDownCardSeen {
                            seat: opponent,
                            card,
                        },
                    );
                }
            }
            CardEffect::PlaceUnit { .. } => {
                if let Some(Command::PlaceUnits { unit, area, .. }) = command {
                    let source = PlacementSource::CombatCard(self.card.clone());
                    effects::place_free_unit(ctx, actor, &unit, area, source);
                }
            }
            CardEffect::OpponentRoutsUnit => {
                if let Some(Command::RoutUnit { target }) = command {
                    effects::rout(ctx, opponent, area, target);
                }
            }
            CardEffect::DestroyRoutedUnit => {
                if let Some(subject) = self.subject {
                    effects::destroy_combatant(ctx, opponent, area, subject);
                }
            }
            CardEffect::Trigger { on, until, .. } => {
                ctx.state.triggers.add(Trigger {
                    owner: actor,
                    source: Source::Card(self.card.0.clone()),
                    duration: duration(until),
                    on: trigger_event(on),
                });
            }
            CardEffect::If { ref then, .. } => {
                return self.resolve(ctx, then_task(then, actor), command);
            }
            CardEffect::Choose { ref options } => {
                if let Some(Command::ChooseAlternative { index }) = command {
                    return vec![then_task(&options[usize::from(index)], actor)];
                }
            }
            CardEffect::May { ref then } => match command {
                Some(Command::Done) => ctx.emit(EventKind::CardAbilityDeclined {
                    seat: actor,
                    card: self.card.clone(),
                }),
                Some(Command::Execute) | None => return vec![then_task(then, actor)],
                Some(command) => return self.resolve(ctx, then_task(then, actor), Some(command)),
            },
            CardEffect::UnlessOpponentPays {
                ref pay,
                ref reward,
                ref otherwise,
            } => {
                let rewarded = reward
                    .iter()
                    .map(|reward| then_task(reward, opponent))
                    .collect();
                match command {
                    Some(Command::SpendDie { face }) => {
                        effects::lose_dice(ctx, opponent, face, 1, true);
                        return rewarded;
                    }
                    Some(Command::RoutUnit { target }) if pay.contains(&Payment::RoutUnit) => {
                        effects::rout(ctx, opponent, area, target);
                        return rewarded;
                    }
                    Some(Command::DestroyOwn { target })
                        if pay.iter().any(|p| matches!(p, Payment::DestroyUnit { .. })) =>
                    {
                        effects::destroy_combatant(ctx, opponent, area, target);
                        return rewarded;
                    }
                    None | Some(Command::Done) => return vec![then_task(otherwise, actor)],
                    Some(command) => {
                        return self.resolve(ctx, then_task(otherwise, actor), Some(command));
                    }
                }
            }
            CardEffect::ForEachDie { face, ref each } => {
                let count = combat.side(role).dice.count(face);
                return (0..count).map(|_| then_task(each, actor)).collect();
            }
            CardEffect::SpendAnyDice {
                face,
                up_to,
                ref each,
            } => {
                if let Some(Command::SpendDie { .. }) = command {
                    effects::lose_dice(ctx, actor, face, 1, true);
                    let mut follow = vec![then_task(each, actor)];
                    let left = up_to.map(|n| n.saturating_sub(1));
                    if left != Some(0) {
                        follow.push(Task {
                            actor,
                            effect: CardEffect::SpendAnyDice {
                                face,
                                up_to: left,
                                each: each.clone(),
                            },
                        });
                    }
                    return follow;
                }
            }
            CardEffect::RallyAll => {
                let routed: Vec<Combatant> = fighters(ctx.content, ctx.state, combat, actor)
                    .into_iter()
                    .filter(|fighter| fighter.routed)
                    .map(|fighter| fighter.combatant)
                    .collect();
                for target in routed {
                    effects::rally(ctx, actor, area, target);
                }
            }
            CardEffect::PreventRout { until } => {
                ctx.state.modifiers.add(Modifier {
                    owner: actor,
                    source: Source::Card(self.card.0.clone()),
                    duration: duration(until),
                    effect: modifiers::Effect::Forbid(Rule::BecomeRouted),
                });
            }
            CardEffect::RepeatDamageStep => {
                ctx.state
                    .combat
                    .as_mut()
                    .expect("checked above")
                    .repeat_damage = true;
            }
            CardEffect::BringUnit { .. } => {
                if let Some(Command::MoveUnit { unit, to }) = command {
                    effects::move_unit(ctx, unit, to);
                }
            }
            CardEffect::OpponentDiscardsPlayed => {
                if let Some(Command::DiscardCard { card }) = command {
                    effects::discard_played(ctx, opponent, &card);
                }
            }
            CardEffect::DestroyOwnUnit { ref then } => {
                if let Some(Command::DestroyOwn { target }) = command {
                    effects::destroy_combatant(ctx, actor, area, target);
                    return vec![then_task(then, actor)];
                }
            }
            CardEffect::DestroyOpponentUnit { .. } => {
                if let Some(Command::TargetEnemy { target }) = command {
                    effects::destroy_combatant(ctx, opponent, area, target);
                }
            }
            CardEffect::OpponentDestroysUnit { .. } => {
                if let Some(Command::DestroyOwn { target }) = command {
                    effects::destroy_combatant(ctx, opponent, area, target);
                }
            }
            CardEffect::RoutOpponentUnits { max_level } => {
                let targets: Vec<Combatant> = fighters(ctx.content, ctx.state, combat, opponent)
                    .into_iter()
                    .filter(|fighter| {
                        max_level.is_none_or(|max| {
                            fighter_level(ctx.content, ctx.state, opponent, fighter) <= max
                        })
                    })
                    .map(|fighter| fighter.combatant)
                    .collect();
                for target in targets {
                    effects::rout(ctx, opponent, area, target);
                }
            }
            CardEffect::RoutOpponentUnit => {
                if let Some(Command::TargetEnemy { target }) = command {
                    effects::rout(ctx, opponent, area, target);
                }
            }
            CardEffect::ReplaceUnit { .. } => {
                if let Some(Command::ReplaceUnit { unit, with }) = command {
                    effects::replace_unit(ctx, actor, unit, &with);
                }
            }
        }
        Vec::new()
    }
}

fn then_task(effect: &CardEffect, actor: Seat) -> Task {
    Task {
        actor,
        effect: effect.clone(),
    }
}

fn duration(until: CardDuration) -> Duration {
    match until {
        CardDuration::ExecutionRound => Duration::ExecutionRound,
        CardDuration::Combat => Duration::Combat,
    }
}

fn trigger_event(on: CardTrigger) -> TriggerEvent {
    match on {
        CardTrigger::OpponentUnitRouted => TriggerEvent::UnitRouted {
            whose: Whose::Opponent,
        },
    }
}

/// Сколько у игрока недрогнувших отрядов этих видов в бою, жетоны подкрепления включая.
fn standing_of_kinds(content: &Content, state: &GameState, seat: Seat, kinds: &[String]) -> u8 {
    let Some(combat) = state.combat() else {
        return 0;
    };
    let count = fighters(content, state, combat, seat)
        .iter()
        .filter(|fighter| !fighter.routed && kinds.contains(&fighter.kind))
        .count();
    u8::try_from(count).unwrap_or(u8::MAX)
}

/// Всё, что нужно для плана выражения: бой, стороны и разыгрывающий.
struct Scope<'a> {
    content: &'a Content,
    state: &'a GameState,
    combat: &'a Combat,
    actor: Seat,
    role: Role,
    opponent: Seat,
}

impl<'a> Scope<'a> {
    fn new(
        content: &'a Content,
        state: &'a GameState,
        combat: &'a Combat,
        actor: Seat,
    ) -> Option<Self> {
        let role = combat.role_of(actor)?;
        Some(Self {
            content,
            state,
            combat,
            actor,
            role,
            opponent: combat.seat(role.opponent()),
        })
    }

    fn dice(&self, seat: Seat, face: Face) -> usize {
        self.combat
            .role_of(seat)
            .map_or(0, |role| self.combat.side(role).dice.count(face))
    }

    fn holds(&self, when: Condition) -> bool {
        match when {
            Condition::Attacking => self.role == Role::Attacker,
            Condition::Defending => self.role == Role::Defender,
            Condition::MoreDice { face } => {
                self.dice(self.actor, face) > self.dice(self.opponent, face)
            }
            Condition::OpponentHasRouted => {
                fighters(self.content, self.state, self.combat, self.opponent)
                    .iter()
                    .any(|fighter| fighter.routed)
            }
        }
    }

    /// Различимые участники боя игрока, отобранные условием: по одному на вид и состояние.
    fn fighter_options(
        &self,
        seat: Seat,
        keep: impl Fn(&crate::combat::Fighter) -> bool,
        command: impl Fn(Combatant) -> Command,
    ) -> Vec<Command> {
        let mut seen = BTreeSet::new();
        fighters(self.content, self.state, self.combat, seat)
            .iter()
            .filter(|fighter| keep(fighter))
            .filter(|fighter| {
                let (token, kind, routed) = fighter.group();
                seen.insert((token, kind.to_owned(), routed))
            })
            .map(|fighter| command(fighter.combatant))
            .collect()
    }

    fn routable(&self, seat: Seat) -> Vec<Command> {
        self.fighter_options(
            seat,
            |fighter| effects::can_rout(self.state, seat, fighter.combatant),
            |target| Command::RoutUnit { target },
        )
    }

    fn place_options(&self, units: &[String], at: PlaceAt) -> Vec<Command> {
        let faction = faction_of(self.content, self.state, self.actor);
        let board = self.state.board();
        let areas: Vec<AreaId> = match at {
            PlaceAt::CombatArea => vec![self.combat.area],
            PlaceAt::OtherWorldInSystem => board
                .areas_of(board.area(self.combat.area).system)
                .filter(|area| area.is_world() && area.id != self.combat.area)
                .map(|area| area.id)
                .filter(|&area| {
                    matches!(
                        self.state.pieces().status(area, self.actor),
                        AreaStatus::Friendly | AreaStatus::Uncontrolled
                    )
                })
                .collect(),
        };
        let mut options = Vec::new();
        for &area in &areas {
            let class = if board.area(area).is_void() {
                UnitClass::Ship
            } else {
                UnitClass::Ground
            };
            for kind in units {
                let fits = faction.unit(kind).is_some_and(|unit| unit.class == class);
                if fits && effects::figure_available(self.state, faction, self.actor, kind) {
                    options.push(Command::PlaceUnits {
                        unit: kind.clone(),
                        area,
                        count: 1,
                    });
                }
            }
        }
        options
    }

    fn plan(&self, effect: &CardEffect, subject: Option<Combatant>) -> Plan {
        let own = self.combat.side(self.role);
        let theirs = self.combat.side(self.role.opponent());
        let auto_if = |possible: bool| if possible { Plan::Auto } else { Plan::Skip };
        let ask = |seat: Seat, options: Vec<Command>| {
            if options.is_empty() {
                Plan::Skip
            } else {
                Plan::Ask { seat, options }
            }
        };
        match effect {
            CardEffect::GainDice { .. } => auto_if(!own.dice.is_full()),
            CardEffect::GainTokens { .. } => {
                auto_if(modifiers::can_gain_combat_tokens(self.state, self.actor))
            }
            CardEffect::GainTokensPerUnit { units, .. } => auto_if(
                modifiers::can_gain_combat_tokens(self.state, self.actor)
                    && standing_of_kinds(self.content, self.state, self.actor, units) > 0,
            ),
            CardEffect::LoseDice { face, .. } => auto_if(theirs.dice.count(*face) > 0),
            CardEffect::LoseTokens { token, .. } => auto_if(theirs.tokens.count(token.face()) > 0),
            CardEffect::SpendDice { face, count, then } => {
                if own.dice.count(*face) < usize::from(*count) {
                    return Plan::Skip;
                }
                match self.plan(then, subject) {
                    Plan::Ask { seat, options } if seat == self.actor => {
                        Plan::Ask { seat, options }
                    }
                    Plan::Skip => Plan::Skip,
                    _ => Plan::Auto,
                }
            }
            CardEffect::ConvertDice { to, .. } => {
                let mut options: Vec<Command> = [Face::Offence, Face::Defence, Face::Morale]
                    .into_iter()
                    .filter(|from| from != to && own.dice.count(*from) > 0)
                    .map(|from| Command::ConvertDie { from })
                    .collect();
                if options.is_empty() {
                    return Plan::Skip;
                }
                options.push(Command::Done);
                ask(self.actor, options)
            }
            CardEffect::RerollDice { target, face, .. } => {
                let side = match target {
                    Target::Own => own,
                    Target::Opponent => theirs,
                };
                auto_if(side.dice.count(*face) > 0)
            }
            CardEffect::Rally => ask(
                self.actor,
                self.fighter_options(
                    self.actor,
                    |f| f.routed,
                    |target| Command::RallyUnit { target },
                ),
            ),
            CardEffect::RetreatUnit => {
                // Жетоны подкрепления вне боя не существуют: отступают только отряды.
                let options = self.fighter_options(
                    self.actor,
                    |f| matches!(f.combatant, Combatant::Unit { .. }),
                    |target| match target {
                        Combatant::Unit { unit } => Command::RetreatUnit { unit },
                        _ => unreachable!("filtered above"),
                    },
                );
                ask(self.actor, options)
            }
            CardEffect::PeekCard => auto_if(theirs.face_down.is_some() && !theirs.face_down_seen),
            CardEffect::PlaceUnit { units, at } => ask(self.actor, self.place_options(units, *at)),
            CardEffect::OpponentRoutsUnit => ask(self.opponent, self.routable(self.opponent)),
            CardEffect::DestroyRoutedUnit => {
                let present = subject.is_some_and(|subject| {
                    fighters(self.content, self.state, self.combat, self.opponent)
                        .iter()
                        .any(|f| f.combatant == subject && f.routed)
                });
                auto_if(present)
            }
            CardEffect::Trigger { .. } => Plan::Auto,
            CardEffect::If { when, then } => {
                if self.holds(*when) {
                    self.plan(then, subject)
                } else {
                    Plan::Skip
                }
            }
            CardEffect::Choose { options } => {
                let viable: Vec<Command> = options
                    .iter()
                    .enumerate()
                    .filter(|(_, option)| self.plan(option, subject) != Plan::Skip)
                    .map(|(index, _)| Command::ChooseAlternative {
                        index: u8::try_from(index).expect("few options"),
                    })
                    .collect();
                ask(self.actor, viable)
            }
            CardEffect::May { then } => match self.plan(then, subject) {
                Plan::Skip => Plan::Skip,
                Plan::Ask { seat, mut options } if seat == self.actor => {
                    if !options.contains(&Command::Done) {
                        options.push(Command::Done);
                    }
                    Plan::Ask { seat, options }
                }
                _ => Plan::Ask {
                    seat: self.actor,
                    options: vec![Command::Execute, Command::Done],
                },
            },
            CardEffect::UnlessOpponentPays {
                pay,
                reward,
                otherwise,
            } => {
                let mut options = Vec::new();
                for payment in pay {
                    match payment {
                        Payment::SpendDie { face } => {
                            if theirs.dice.count(*face) > 0 {
                                options.push(Command::SpendDie { face: *face });
                            }
                        }
                        Payment::RoutUnit => options.extend(self.routable(self.opponent)),
                        Payment::DestroyUnit { routed } => {
                            options.extend(self.destroyable(self.opponent, *routed));
                        }
                    }
                }
                let other = self.plan(otherwise, subject);
                if options.is_empty() {
                    // Платить нечем: спрашивать противника не о чем, `otherwise` разыгрывается
                    // отдельным шагом со своими вопросами.
                    return if other == Plan::Skip {
                        Plan::Skip
                    } else {
                        Plan::Auto
                    };
                }
                if other == Plan::Skip && reward.is_none() {
                    return Plan::Skip;
                }
                match other {
                    Plan::Ask {
                        seat,
                        options: forced,
                    } if seat == self.opponent => options.extend(forced),
                    _ => options.push(Command::Done),
                }
                ask(self.opponent, options)
            }
            CardEffect::ForEachDie { face, .. } => auto_if(own.dice.count(*face) > 0),
            CardEffect::SpendAnyDice { face, each, .. } => {
                // Трата освобождает место под новые кубики, поэтому при полном наборе
                // продолжение считается возможным.
                let viable = own.dice.is_full() || self.plan(each, subject) != Plan::Skip;
                if own.dice.count(*face) == 0 || !viable {
                    return Plan::Skip;
                }
                ask(
                    self.actor,
                    vec![Command::SpendDie { face: *face }, Command::Done],
                )
            }
            CardEffect::RallyAll => auto_if(
                fighters(self.content, self.state, self.combat, self.actor)
                    .iter()
                    .any(|f| f.routed),
            ),
            CardEffect::PreventRout { .. } => Plan::Auto,
            CardEffect::RepeatDamageStep => auto_if(!self.combat.repeat_damage),
            CardEffect::BringUnit {
                units,
                level_up_to_count_of,
            } => ask(
                self.actor,
                self.bring_options(units, level_up_to_count_of.as_deref()),
            ),
            CardEffect::OpponentDiscardsPlayed => {
                let mut cards: Vec<CombatCardId> =
                    theirs.played.iter().map(|p| p.card.clone()).collect();
                cards.sort();
                cards.dedup();
                ask(
                    self.opponent,
                    cards
                        .into_iter()
                        .map(|card| Command::DiscardCard { card })
                        .collect(),
                )
            }
            CardEffect::DestroyOwnUnit { then } => {
                if self.plan(then, subject) == Plan::Skip {
                    return Plan::Skip;
                }
                ask(self.actor, self.destroyable(self.actor, false))
            }
            CardEffect::DestroyOpponentUnit { max_level, routed } => {
                let options = self.fighter_options(
                    self.opponent,
                    |f| {
                        (!routed || f.routed)
                            && max_level.is_none_or(|max| {
                                fighter_level(self.content, self.state, self.opponent, f) <= max
                            })
                    },
                    |target| Command::TargetEnemy { target },
                );
                ask(self.actor, options)
            }
            CardEffect::OpponentDestroysUnit { routed } => {
                ask(self.opponent, self.destroyable(self.opponent, *routed))
            }
            CardEffect::RoutOpponentUnits { max_level } => auto_if(
                fighters(self.content, self.state, self.combat, self.opponent)
                    .iter()
                    .any(|f| {
                        effects::can_rout(self.state, self.opponent, f.combatant)
                            && max_level.is_none_or(|max| {
                                fighter_level(self.content, self.state, self.opponent, f) <= max
                            })
                    }),
            ),
            CardEffect::RoutOpponentUnit => {
                let options = self.fighter_options(
                    self.opponent,
                    |f| effects::can_rout(self.state, self.opponent, f.combatant),
                    |target| Command::TargetEnemy { target },
                );
                ask(self.actor, options)
            }
            CardEffect::ReplaceUnit { from, to } => {
                let faction = faction_of(self.content, self.state, self.actor);
                if !effects::figure_available(self.state, faction, self.actor, to) {
                    return Plan::Skip;
                }
                let options = self.fighter_options(
                    self.actor,
                    |f| matches!(f.combatant, Combatant::Unit { .. }) && f.kind == *from,
                    |target| match target {
                        Combatant::Unit { unit } => Command::ReplaceUnit {
                            unit,
                            with: to.clone(),
                        },
                        _ => unreachable!("filtered above"),
                    },
                );
                ask(self.actor, options)
            }
        }
    }

    /// Свои участники боя, которых игрок может уничтожить: по одному на вид и состояние.
    fn destroyable(&self, seat: Seat, routed_only: bool) -> Vec<Command> {
        self.fighter_options(
            seat,
            |f| !routed_only || f.routed,
            |target| Command::DestroyOwn { target },
        )
    }

    /// Свои наземные отряды на других мирах, которые можно перенести в область боя.
    fn bring_options(&self, units: &[String], level_by: Option<&str>) -> Vec<Command> {
        if !self.combat.on_world {
            return Vec::new();
        }
        let faction = faction_of(self.content, self.state, self.actor);
        let board = self.state.board();
        let system = board.area(self.combat.area).system;
        let cap = level_by.map(|kind| {
            board
                .areas_of(system)
                .map(|area| {
                    self.state
                        .pieces()
                        .units_in(area.id)
                        .filter(|u| u.owner == self.actor && u.kind == kind)
                        .count()
                })
                .sum::<usize>()
        });
        let mut seen = BTreeSet::new();
        self.state
            .pieces()
            .units()
            .filter(|u| u.owner == self.actor && u.class == UnitClass::Ground)
            .filter(|u| u.area != self.combat.area)
            .filter(|u| units.is_empty() || units.contains(&u.kind))
            .filter(|u| {
                cap.is_none_or(|cap| {
                    faction
                        .unit(&u.kind)
                        .is_some_and(|def| usize::from(def.level) <= cap)
                })
            })
            .filter(|u| seen.insert((u.area, u.kind.clone(), u.routed)))
            .map(|u| Command::MoveUnit {
                unit: u.id,
                to: self.combat.area,
            })
            .collect()
    }
}

/// Уровень командования участника боя: у жетона подкрепления нулевой.
fn fighter_level(
    content: &Content,
    state: &GameState,
    seat: Seat,
    fighter: &crate::combat::Fighter,
) -> u8 {
    match fighter.combatant {
        Combatant::Unit { .. } => faction_of(content, state, seat)
            .unit(&fighter.kind)
            .map_or(0, |unit| unit.level),
        _ => 0,
    }
}

impl Step for CardFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            if let Some(retreat) = self.retreat.take() {
                return Flow::Push(Frame::Retreat(retreat));
            }
            if !ctx.state.reactions.is_empty() {
                return Flow::Yield;
            }
            let Some(work) = self.work.front().cloned() else {
                return Flow::Done(if self.reaction {
                    FrameResult::Reaction
                } else {
                    FrameResult::Finished
                });
            };
            match work {
                Work::UnitSection => {
                    self.work.pop_front();
                    self.unit_section(ctx);
                }
                Work::Effect(task) => match self.plan(ctx.content, ctx.state, &task) {
                    Plan::Skip => {
                        self.work.pop_front();
                    }
                    Plan::Auto => {
                        self.work.pop_front();
                        self.apply(ctx, task, None);
                    }
                    Plan::Ask { options, .. } if options.len() == 1 => {
                        self.work.pop_front();
                        let only = options.into_iter().next();
                        self.apply(ctx, task, only);
                    }
                    Plan::Ask { .. } => return Flow::Await,
                },
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let Some(Work::Effect(task)) = self.work.front() else {
            return Vec::new();
        };
        match self.plan(content, state, task) {
            Plan::Ask { seat, options } => vec![DecisionRequest {
                seat,
                kind: DecisionKind::CardAbility {
                    card: self.card.clone(),
                    owner: self.owner,
                    effect: task.effect.clone(),
                },
                options,
            }],
            Plan::Skip | Plan::Auto => Vec::new(),
        }
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, _seat: Seat, command: Command) {
        let Some(Work::Effect(task)) = self.work.pop_front() else {
            unreachable!("card step got {command:?} without a question");
        };
        self.apply(ctx, task, Some(command));
    }
}
