//! Шаг боя. Стадии идут по порядку из `docs/rules-model.md`:
//!
//! ```text
//! Begin ─┬─ защитнику нечем держать бой ──────────────────────────────┐
//!        └─ Roll → окно Start → Draw → Reinforce(атакующий) →         │
//!           Reinforce(защитник) → окно Reinforcements →               │
//!           ┌─ RoundStart → ChooseCards → окно CardsChosen →          │
//!           │  ResolveCard(атакующий) → ResolveCard(защитник) →       │
//!           │  окно DamageStart → AssessDamage → AssignDamage(атак.) →│
//!           │  AssignDamage(защ.) → окно DamageEnd → RoundEnd ─┐      │
//!           └──── следующий раунд, пока их меньше трёх ────────┤      │
//!                 DetermineWinner (боевой дух) ←───────────────┤      │
//!                                                              ▼      ▼
//!                 Retreat → Capture → окно End → CleanUp → Deferred → Finished
//! ```
//!
//! Карты встают в стадии так: `Draw` берёт по пять карт из боевых колод в
//! `CombatSide::hand`; `ChooseCards` проводит тайный одновременный выбор через
//! `SecretChoices` для всех, у кого рука не пуста; `ResolveCard` раскрывает выбранную карту,
//! кладёт её на стол со значками из данных и кладёт поверх боя шаг розыгрыша её
//! способностей (`abilities::combat_card`); `CleanUp` замешивает руку и сыгранные карты
//! обратно в колоду.

use serde::{Deserialize, Serialize};

use super::damage::DamageFrame;
use super::forces;
use super::retreat::RetreatFrame;
use super::state::{Combat, CombatSide, PlayedCard, Role, Victory};
use super::{CombatOutcome, CombatSetup, CombatWindow};
use crate::abilities;
use crate::content::{COMBAT_HAND_SIZE, Content};
use crate::decision::{Command, DecisionKind, DecisionRequest, SecretChoices};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::{DestroyCause, EventKind};
use crate::modifiers::{self, Duration};
use crate::player::Seat;
use crate::state::GameState;

/// Раундов исполнения в бою.
pub const EXECUTION_ROUNDS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", content = "role", rename_all = "snake_case")]
enum Stage {
    Begin,
    Roll,
    StartWindow,
    Draw,
    Reinforce(Role),
    ReinforcementsWindow,
    RoundStart,
    ChooseCards,
    CardsChosenWindow,
    ResolveCard(Role),
    DamageStartWindow,
    AssessDamage,
    AssignDamage(Role),
    DamageEndWindow,
    RoundEnd,
    DetermineWinner,
    Retreat,
    Capture,
    EndWindow,
    CleanUp,
    Deferred,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CombatFrame {
    setup: CombatSetup,
    stage: Stage,
    outcome: Option<CombatOutcome>,
}

fn current(state: &GameState) -> &Combat {
    state.combat.as_ref().expect("combat is under way")
}

fn current_mut(state: &mut GameState) -> &mut Combat {
    state.combat.as_mut().expect("combat is under way")
}

/// Сколько жетонов подкрепления сторона может ввести: не больше, чем есть в запасе,
/// и не больше числа её отрядов в бою.
fn reinforcement_max(state: &GameState, role: Role) -> u8 {
    let combat = current(state);
    let seat = combat.seat(role);
    let units = forces::unit_count(state, combat.area, seat);
    let limit = modifiers::reinforcement_limit(state, seat, units);
    let stock = state.player(seat).assets.count(AssetKind::Reinforcement);
    limit.min(stock)
}

/// Карты на руке, которые можно выбрать: по одной на вид, копии неразличимы.
fn hand_options(side: &CombatSide) -> Vec<Command> {
    let mut cards = side.hand.clone();
    cards.sort();
    cards.dedup();
    cards
        .into_iter()
        .map(|card| Command::PlayCombatCard { card })
        .collect()
}

impl CombatFrame {
    pub fn new(setup: CombatSetup) -> Self {
        Self {
            setup,
            stage: Stage::Begin,
            outcome: None,
        }
    }

    /// Перейти к `next`, открыв окно. Если в окне действует способность, её шаг ложится
    /// поверх боя, и бой продолжится с `next`, когда она закончится.
    fn window(&mut self, ctx: &mut Ctx<'_>, window: CombatWindow, next: Stage) -> Option<Flow> {
        self.stage = next;
        abilities::combat_window(ctx, window).map(Flow::Push)
    }

    fn decide(&mut self, ctx: &mut Ctx<'_>, winner: Role, by: Victory) {
        let combat = current_mut(ctx.state);
        let seat = combat.seat(winner);
        combat.outcome = Some((seat, by));
        let area = combat.area;
        ctx.emit(EventKind::CombatDecided {
            area,
            winner: seat,
            by,
        });
        self.stage = Stage::Retreat;
    }

    fn begin(&mut self, ctx: &mut Ctx<'_>) {
        let setup = &self.setup;
        let combat = Combat {
            area: setup.area,
            on_world: ctx.state.board().area(setup.area).is_world(),
            attacker: CombatSide::new(setup.attacker),
            defender: CombatSide::new(setup.defender),
            by_advance: setup.by_advance,
            origins: setup.origins.clone(),
            round: 0,
            card_choice: None,
            outcome: None,
            repeat_damage: false,
        };
        ctx.emit(EventKind::CombatStarted {
            area: setup.area,
            attacker: setup.attacker,
            defender: setup.defender,
        });
        let unopposed = !forces::can_fight(ctx.state, &combat, Role::Defender);
        ctx.state.combat = Some(combat);
        if unopposed {
            // Подготовка и исполнение пропускаются, дрогнувшие защитники отступают.
            self.decide(ctx, Role::Attacker, Victory::Unopposed);
        } else {
            self.stage = Stage::Roll;
        }
    }

    fn roll(&mut self, ctx: &mut Ctx<'_>) {
        for role in [Role::Attacker, Role::Defender] {
            let (area, seat) = {
                let combat = current(ctx.state);
                (combat.area, combat.seat(role))
            };
            let base = forces::strength(ctx.content, ctx.state, area, seat);
            let count = modifiers::combat_dice(ctx.state, seat, base);
            let pool = effects::roll_dice(ctx.state, usize::from(count));
            ctx.emit(EventKind::DiceRolled {
                seat,
                faces: pool.dice().to_vec(),
            });
            current_mut(ctx.state).side_mut(role).dice = pool;
            for face in modifiers::starting_dice(ctx.state, seat) {
                effects::gain_die(ctx, seat, Some(face));
            }
        }
        self.stage = Stage::StartWindow;
    }

    /// Каждый берёт карты из своей боевой колоды, сначала атакующий.
    fn draw(&mut self, ctx: &mut Ctx<'_>) {
        for role in [Role::Attacker, Role::Defender] {
            let seat = current(ctx.state).seat(role);
            let deck = &mut ctx.state.player_mut(seat).combat_deck;
            let at = deck.len().saturating_sub(COMBAT_HAND_SIZE);
            let mut cards = deck.split_off(at);
            // Верх колоды — её конец: первой берётся последняя карта.
            cards.reverse();
            if cards.is_empty() {
                continue;
            }
            current_mut(ctx.state).side_mut(role).hand = cards.clone();
            ctx.emit(EventKind::CombatCardsDrawn {
                seat,
                count: u8::try_from(cards.len()).expect("five cards"),
            });
            ctx.emit_private(seat, EventKind::OwnCombatCardsDrawn { cards });
        }
        self.stage = Stage::Reinforce(Role::Attacker);
    }

    fn commit_reinforcements(&mut self, ctx: &mut Ctx<'_>, role: Role, count: u8) {
        let seat = current(ctx.state).seat(role);
        for _ in 0..count {
            ctx.state
                .player_mut(seat)
                .assets
                .spend(AssetKind::Reinforcement)
                .expect("the option never exceeds the stock");
            current_mut(ctx.state).side_mut(role).add_reinforcement();
        }
        if count > 0 {
            ctx.emit(EventKind::ReinforcementsCommitted { seat, count });
        }
        self.stage = match role {
            Role::Attacker => Stage::Reinforce(Role::Defender),
            Role::Defender => Stage::ReinforcementsWindow,
        };
    }

    /// Тайный выбор карт. `true`, если нужно ждать ответов.
    fn choose_cards(&mut self, ctx: &mut Ctx<'_>) -> bool {
        let combat = current_mut(ctx.state);
        match &mut combat.card_choice {
            None => {
                let seats: Vec<Seat> = [Role::Attacker, Role::Defender]
                    .into_iter()
                    .map(|role| combat.side(role))
                    .filter(|side| !side.hand.is_empty())
                    .map(|side| side.seat)
                    .collect();
                if seats.is_empty() {
                    self.stage = Stage::ResolveCard(Role::Attacker);
                    return false;
                }
                combat.card_choice = Some(SecretChoices::new(seats));
                true
            }
            Some(choice) => {
                let Some(answers) = choice.reveal() else {
                    return true;
                };
                combat.card_choice = None;
                for (seat, card) in answers {
                    let role = combat.role_of(seat).expect("only fighters choose");
                    combat.side_mut(role).face_down = Some(card);
                }
                self.stage = Stage::CardsChosenWindow;
                false
            }
        }
    }

    /// Раскрыть и разыграть карту стороны. Карта остаётся на столе до конца боя.
    fn resolve_card(&mut self, ctx: &mut Ctx<'_>, role: Role) -> Option<Flow> {
        self.stage = match role {
            Role::Attacker => Stage::ResolveCard(Role::Defender),
            Role::Defender => Stage::DamageStartWindow,
        };
        let icons = {
            let side = current(ctx.state).side(role);
            let card = side.face_down.as_ref()?;
            ctx.content.combat_card(card).icons
        };
        let side = current_mut(ctx.state).side_mut(role);
        let card = side.face_down.take()?;
        side.face_down_seen = false;
        let seat = side.seat;
        side.played.push(PlayedCard {
            card: card.clone(),
            icons,
            abilities: true,
        });
        ctx.emit(EventKind::CombatCardRevealed {
            seat,
            card: card.clone(),
        });
        abilities::combat_card(ctx, seat, &card).map(Flow::Push)
    }

    fn assess_damage(&mut self, ctx: &mut Ctx<'_>) {
        for role in [Role::Attacker, Role::Defender] {
            let combat = current(ctx.state);
            let seat = combat.seat(role);
            let offence = combat.side(role.opponent()).total(Face::Offence);
            let defence = combat.side(role).total(Face::Defence);
            let damage = if modifiers::can_suffer_damage(ctx.state, seat) {
                offence.saturating_sub(defence)
            } else {
                0
            };
            current_mut(ctx.state).side_mut(role).pending_damage = damage;
            ctx.emit(EventKind::DamageAssessed {
                seat,
                offence,
                defence,
                damage,
            });
        }
        self.stage = Stage::AssignDamage(Role::Attacker);
    }

    fn assign_damage(&mut self, ctx: &mut Ctx<'_>, role: Role) -> Option<Flow> {
        self.stage = match role {
            Role::Attacker => Stage::AssignDamage(Role::Defender),
            Role::Defender => Stage::DamageEndWindow,
        };
        let combat = current_mut(ctx.state);
        let area = combat.area;
        let side = combat.side_mut(role);
        let damage = std::mem::take(&mut side.pending_damage);
        let seat = side.seat;
        (damage > 0).then(|| Flow::Push(Frame::Damage(DamageFrame::combat(seat, area, damage))))
    }

    fn end_round(&mut self, ctx: &mut Ctx<'_>) {
        let combat = current_mut(ctx.state);
        combat.attacker.tokens = Default::default();
        combat.defender.tokens = Default::default();
        combat.attacker.borrowed = Default::default();
        combat.defender.borrowed = Default::default();
        let round = combat.round;
        ctx.state.modifiers.expire(Duration::ExecutionRound);
        ctx.state.triggers.expire(Duration::ExecutionRound);
        ctx.emit(EventKind::ExecutionRoundEnded { round });
        let combat = current(ctx.state);
        let attacker = forces::has_forces(ctx.state, combat, Role::Attacker);
        let defender = forces::has_forces(ctx.state, combat, Role::Defender);
        match (attacker, defender) {
            (true, false) => self.decide(ctx, Role::Attacker, Victory::Elimination),
            (false, true) => self.decide(ctx, Role::Defender, Victory::Elimination),
            (true, true) if round < EXECUTION_ROUNDS => self.stage = Stage::RoundStart,
            // Три раунда сыграны или не осталось никого: решает боевой дух.
            _ => self.stage = Stage::DetermineWinner,
        }
    }

    fn determine_winner(&mut self, ctx: &mut Ctx<'_>) {
        let combat = current(ctx.state);
        let attacker = forces::morale(ctx.content, ctx.state, combat, Role::Attacker);
        let defender = forces::morale(ctx.content, ctx.state, combat, Role::Defender);
        ctx.emit(EventKind::MoraleCompared { attacker, defender });
        // При равенстве побеждает защитник.
        let winner = if attacker > defender {
            Role::Attacker
        } else {
            Role::Defender
        };
        self.decide(ctx, winner, Victory::Morale);
    }

    /// Проигравший отступает всеми отрядами.
    fn retreat(&mut self, ctx: &mut Ctx<'_>) -> Option<Flow> {
        self.stage = Stage::Capture;
        let combat = current(ctx.state);
        let (winner, _) = combat.outcome.expect("decided before retreat");
        let loser = combat.role_of(winner).expect("winner fights").opponent();
        let seat = combat.seat(loser);
        let units: Vec<_> = forces::units(ctx.state, combat.area, seat)
            .map(|unit| unit.id)
            .collect();
        if units.is_empty() {
            return None;
        }
        let frame = RetreatFrame::new(seat, loser, combat.area, units, combat.origin_areas());
        Some(Flow::Push(Frame::Retreat(frame)))
    }

    /// Победивший атакующий забирает все постройки на мире. Если маркеров контроля
    /// не хватает, постройка уничтожается.
    fn capture(&mut self, ctx: &mut Ctx<'_>) {
        self.stage = Stage::EndWindow;
        let combat = current(ctx.state);
        let (winner, _) = combat.outcome.expect("decided before capture");
        if winner != combat.attacker.seat || !combat.on_world {
            return;
        }
        let area = combat.area;
        let markers = usize::from(ctx.faction(winner).control_markers);
        let captured: Vec<_> = ctx
            .state
            .pieces()
            .structures_in(area)
            .filter(|s| s.owner != winner)
            .map(|s| s.id)
            .collect();
        for structure in captured {
            if ctx.state.pieces().structures_of(winner).count() >= markers {
                effects::destroy_structure(ctx, structure, DestroyCause::NoControlMarker);
                continue;
            }
            let piece = ctx
                .state
                .pieces
                .structure_mut(structure)
                .expect("listed above");
            let from = piece.owner;
            piece.owner = winner;
            let kind = piece.kind;
            ctx.emit(EventKind::StructureCaptured {
                structure,
                kind,
                area,
                from,
                to: winner,
            });
        }
    }

    fn clean_up(&mut self, ctx: &mut Ctx<'_>) {
        // Введённые подкрепления уходят в общий запас вместе с состоянием боя. Сыгранные
        // и оставшиеся на руке карты замешиваются в колоды, сначала у атакующего.
        let combat = ctx.state.combat.take().expect("combat is under way");
        for role in [Role::Attacker, Role::Defender] {
            let seat = combat.seat(role);
            let mut deck = std::mem::take(&mut ctx.state.player_mut(seat).combat_deck);
            deck.extend(combat.cards_of(seat));
            ctx.state.rng.shuffle(&mut deck);
            ctx.state.player_mut(seat).combat_deck = deck;
            ctx.emit(EventKind::CombatDeckShuffled { seat });
        }
        let (winner, _) = combat.outcome.expect("decided before clean-up");
        ctx.state.modifiers.expire(Duration::ExecutionRound);
        ctx.state.modifiers.expire(Duration::Combat);
        ctx.state.triggers.expire(Duration::ExecutionRound);
        ctx.state.triggers.expire(Duration::Combat);
        ctx.emit(EventKind::CombatEnded {
            area: combat.area,
            winner,
        });
        self.outcome = Some(CombatOutcome {
            area: combat.area,
            winner,
        });
        self.stage = Stage::Deferred;
    }
}

impl Step for CombatFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            let flow = match self.stage {
                Stage::Begin => {
                    self.begin(ctx);
                    None
                }
                Stage::Roll => {
                    self.roll(ctx);
                    None
                }
                Stage::StartWindow => self.window(ctx, CombatWindow::Start, Stage::Draw),
                Stage::Draw => {
                    self.draw(ctx);
                    None
                }
                Stage::Reinforce(role) => {
                    if reinforcement_max(ctx.state, role) > 0 {
                        return Flow::Await;
                    }
                    self.commit_reinforcements(ctx, role, 0);
                    None
                }
                Stage::ReinforcementsWindow => {
                    self.window(ctx, CombatWindow::Reinforcements, Stage::RoundStart)
                }
                Stage::RoundStart => {
                    let combat = current_mut(ctx.state);
                    combat.round += 1;
                    let round = combat.round;
                    ctx.emit(EventKind::ExecutionRoundStarted { round });
                    self.stage = Stage::ChooseCards;
                    None
                }
                Stage::ChooseCards => {
                    if self.choose_cards(ctx) {
                        return Flow::Await;
                    }
                    None
                }
                Stage::CardsChosenWindow => self.window(
                    ctx,
                    CombatWindow::CardsChosen,
                    Stage::ResolveCard(Role::Attacker),
                ),
                Stage::ResolveCard(role) => self.resolve_card(ctx, role),
                Stage::DamageStartWindow => {
                    self.window(ctx, CombatWindow::DamageStart, Stage::AssessDamage)
                }
                Stage::AssessDamage => {
                    self.assess_damage(ctx);
                    None
                }
                Stage::AssignDamage(role) => self.assign_damage(ctx, role),
                Stage::DamageEndWindow => {
                    self.window(ctx, CombatWindow::DamageEnd, Stage::RoundEnd)
                }
                Stage::RoundEnd => {
                    let combat = current_mut(ctx.state);
                    if std::mem::take(&mut combat.repeat_damage) {
                        // Повтор шага урона: окна и подсчёт идут заново, это отдельный урон.
                        let round = combat.round;
                        ctx.emit(EventKind::DamageStepRepeated { round });
                        self.stage = Stage::DamageStartWindow;
                    } else {
                        self.end_round(ctx);
                    }
                    None
                }
                Stage::DetermineWinner => {
                    self.determine_winner(ctx);
                    None
                }
                Stage::Retreat => self.retreat(ctx),
                Stage::Capture => {
                    self.capture(ctx);
                    None
                }
                Stage::EndWindow => self.window(ctx, CombatWindow::End, Stage::CleanUp),
                Stage::CleanUp => {
                    self.clean_up(ctx);
                    None
                }
                Stage::Deferred => match super::next_deferred(ctx.state) {
                    // Отложенный бой идёт поверх этого; когда он кончится, очередь
                    // проверяется снова.
                    Some(next) => Some(Flow::Push(Frame::Combat(next))),
                    None => {
                        self.stage = Stage::Finished;
                        None
                    }
                },
                Stage::Finished => {
                    let outcome = self.outcome.clone().expect("set at clean-up");
                    return Flow::Done(FrameResult::Combat(outcome));
                }
            };
            if let Some(flow) = flow {
                return flow;
            }
        }
    }

    fn requests(&self, _content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let Some(combat) = state.combat.as_ref() else {
            return Vec::new();
        };
        match self.stage {
            Stage::Reinforce(role) => {
                let max = reinforcement_max(state, role);
                vec![DecisionRequest {
                    seat: combat.seat(role),
                    kind: DecisionKind::CommitReinforcements {
                        area: combat.area,
                        max,
                    },
                    options: (0..=max)
                        .map(|count| Command::Reinforce { count })
                        .collect(),
                }]
            }
            Stage::ChooseCards => {
                let Some(choice) = &combat.card_choice else {
                    return Vec::new();
                };
                choice
                    .awaiting()
                    .into_iter()
                    .filter_map(|seat| {
                        let role = combat.role_of(seat)?;
                        Some(DecisionRequest {
                            seat,
                            kind: DecisionKind::ChooseCombatCard {
                                area: combat.area,
                                round: combat.round,
                            },
                            options: hand_options(combat.side(role)),
                        })
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match (self.stage, command) {
            (Stage::Reinforce(role), Command::Reinforce { count }) => {
                self.commit_reinforcements(ctx, role, count);
            }
            (Stage::ChooseCards, Command::PlayCombatCard { card }) => {
                let combat = current_mut(ctx.state);
                let role = combat.role_of(seat).expect("only fighters choose");
                let hand = &mut combat.side_mut(role).hand;
                let index = hand.iter().position(|c| *c == card).expect("listed option");
                hand.remove(index);
                let accepted = combat
                    .card_choice
                    .as_mut()
                    .expect("choice is open")
                    .submit(seat, card.clone());
                debug_assert!(accepted);
                ctx.emit(EventKind::CombatCardChosen { seat });
                ctx.emit_private(seat, EventKind::OwnCombatCardChosen { card });
            }
            (stage, command) => unreachable!("combat at {stage:?} got {command:?}"),
        }
    }
}
