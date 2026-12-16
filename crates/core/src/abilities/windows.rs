//! Окна способностей вне розыгрыша карт: замыслы игроков.
//!
//! Шаг окна [`WindowFrame`] держит очередь предложений: каждому игроку, у которого
//! в игре подходящий замысел и есть что с ним сделать, задаётся вопрос
//! `DecisionKind::UseScheme`. Ответ — цель замысла или `Execute`; `Done` отказывается.
//! Использованный замысел сбрасывается в колоду событий владельца, колода тасуется.
//!
//! Где открываются окна: начало и конец шага урона в своём бою (`combat`), после броска
//! своего орбитального удара (`strike`), в начале своего наступления (`advance`), в свой
//! ход вместо раскрытия приказа (`instead_of_reveal`) и когда другой игрок двигает шторм
//! (`storm`).

use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::board::{Border, SystemId};
use crate::combat::{Combat, CombatWindow, Combatant, fighters};
use crate::content::{Content, EventCardId, EventEffect, SchemeWindow};
use crate::decision::{Command, DecisionKind, DecisionRequest, StormMove};
use crate::dice::Face;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step};
use crate::event::EventKind;
use crate::modifiers::{self, Duration, Modifier, Rule, Source};
use crate::orbital::StrikeWindow;
use crate::pieces::UnitId;
use crate::player::Seat;
use crate::state::GameState;
use crate::storm::{self, Direction};

/// Где открыто окно.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub(crate) enum Place {
    Combat,
    Strike,
    Advance,
    Operations,
    /// Игрок `mover` двигает шторм `storm` в направлении `direction`; ход ещё не сделан.
    Storm {
        mover: Seat,
        storm: Border,
        direction: Direction,
    },
}

/// Предложение одному игроку.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "offer", rename_all = "snake_case")]
pub(crate) enum Offer {
    Scheme { seat: Seat, card: EventCardId },
}

impl Offer {
    fn seat(&self) -> Seat {
        match self {
            Offer::Scheme { seat, .. } => *seat,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    Offers,
    /// Замысел отменил движение шторма; его владелец сам двигает этот шторм.
    TurnStorm {
        seat: Seat,
        card: EventCardId,
    },
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WindowFrame {
    place: Place,
    offers: VecDeque<Offer>,
    /// Отказаться нельзя: замысел выбран вместо раскрытия приказа.
    forced: bool,
    /// Чужое движение шторма отменено.
    cancelled: bool,
    stage: Stage,
}

impl WindowFrame {
    fn open(place: Place, offers: Vec<Offer>) -> Option<Frame> {
        (!offers.is_empty()).then(|| {
            Frame::Window(WindowFrame {
                place,
                offers: offers.into(),
                forced: false,
                cancelled: false,
                stage: Stage::Offers,
            })
        })
    }

    /// Замысел, выбранный вместо раскрытия приказа.
    pub fn instead_of_reveal(seat: Seat, card: EventCardId) -> Frame {
        Frame::Window(WindowFrame {
            place: Place::Operations,
            offers: VecDeque::from([Offer::Scheme { seat, card }]),
            forced: true,
            cancelled: false,
            stage: Stage::Offers,
        })
    }
}

/// Замысел игрока с этим окном, если он в игре.
fn scheme_in(
    content: &Content,
    state: &GameState,
    seat: Seat,
    window: SchemeWindow,
) -> Option<EventCardId> {
    let card = state.player(seat).scheme.as_ref()?;
    (content.event(card).scheme_window() == Some(window)).then(|| card.clone())
}

fn scheme_offers(
    content: &Content,
    state: &GameState,
    seats: &[Seat],
    window: SchemeWindow,
    place: Place,
) -> Vec<Offer> {
    seats
        .iter()
        .filter_map(|&seat| {
            let card = scheme_in(content, state, seat, window)?;
            (!scheme_options(content, state, seat, &card, place).is_empty())
                .then_some(Offer::Scheme { seat, card })
        })
        .collect()
}

/// Окно боя: замыслы участников, сначала атакующего.
pub(crate) fn combat(ctx: &mut Ctx<'_>, window: CombatWindow) -> Option<Frame> {
    let scheme = match window {
        CombatWindow::DamageStart => SchemeWindow::DamageStart,
        CombatWindow::DamageEnd => SchemeWindow::DamageEnd,
        _ => return None,
    };
    let combat = ctx.state.combat()?;
    let seats = [combat.attacker.seat, combat.defender.seat];
    let offers = scheme_offers(ctx.content, ctx.state, &seats, scheme, Place::Combat);
    WindowFrame::open(Place::Combat, offers)
}

/// Окно орбитального удара: замысел бьющего.
pub(crate) fn strike(ctx: &mut Ctx<'_>, window: StrikeWindow) -> Option<Frame> {
    if window != StrikeWindow::AfterRoll {
        return None;
    }
    let seat = ctx.state.orbital.as_ref()?.seat;
    let offers = scheme_offers(
        ctx.content,
        ctx.state,
        &[seat],
        SchemeWindow::StrikeAfterRoll,
        Place::Strike,
    );
    WindowFrame::open(Place::Strike, offers)
}

/// Начало наступления.
pub(crate) fn advance_window(ctx: &mut Ctx<'_>, seat: Seat, _system: SystemId) -> Option<Frame> {
    let offers = scheme_offers(
        ctx.content,
        ctx.state,
        &[seat],
        SchemeWindow::AdvanceStart,
        Place::Advance,
    );
    WindowFrame::open(Place::Advance, offers)
}

/// Игрок собирается сдвинуть шторм: другие игроки могут отменить ход замыслом. `None`,
/// если отменять некому; тогда ход делает вызывающий.
pub(crate) fn storm_window(
    ctx: &mut Ctx<'_>,
    mover: Seat,
    storm: Border,
    direction: Direction,
) -> Option<Frame> {
    let place = Place::Storm {
        mover,
        storm,
        direction,
    };
    let seats: Vec<Seat> = ctx
        .state
        .players
        .iter()
        .map(|player| player.seat)
        .filter(|&seat| seat != mover && ctx.state.round().is_active(seat))
        .collect();
    let offers = scheme_offers(
        ctx.content,
        ctx.state,
        &seats,
        SchemeWindow::StormMove,
        place,
    );
    WindowFrame::open(place, offers)
}

/// Замыслы, которые можно применить вместо раскрытия приказа.
pub(crate) fn instead_of_reveal_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
) -> Vec<Command> {
    scheme_in(content, state, seat, SchemeWindow::InsteadOfReveal)
        .filter(|card| !scheme_options(content, state, seat, card, Place::Operations).is_empty())
        .map(|card| Command::UseScheme { card })
        .into_iter()
        .collect()
}

/// Участники боя одной стороны, по одному варианту на вид и состояние.
fn fighter_commands(
    content: &Content,
    state: &GameState,
    combat: &Combat,
    seat: Seat,
    keep: impl Fn(&crate::combat::Fighter) -> bool,
    command: impl Fn(Combatant) -> Command,
) -> Vec<Command> {
    let mut seen = BTreeSet::new();
    fighters(content, state, combat, seat)
        .iter()
        .filter(|fighter| keep(fighter))
        .filter(|fighter| {
            let (token, kind, routed) = fighter.group();
            seen.insert((token, kind.to_owned(), routed))
        })
        .map(|fighter| command(fighter.combatant))
        .collect()
}

/// Системы, где у игрока есть свои отряды, с дрогнувшими или без.
fn systems_with_units(state: &GameState, seat: Seat, routed_only: bool) -> BTreeSet<SystemId> {
    state
        .pieces()
        .units()
        .filter(|unit| unit.owner == seat && (!routed_only || unit.routed))
        .map(|unit| state.board().area(unit.area).system)
        .collect()
}

/// Варианты применения замысла (без отказа). Пусто — применить нечего.
pub(crate) fn scheme_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    card: &EventCardId,
    place: Place,
) -> Vec<Command> {
    let Some(effect) = &content.event(card).effect else {
        return Vec::new();
    };
    let opponent = |combat: &Combat| {
        let role = combat.role_of(seat)?;
        Some(combat.side(role.opponent()).seat)
    };
    match (effect, place) {
        (EventEffect::RallyUnit, Place::Combat) => {
            let Some(combat) = state.combat() else {
                return Vec::new();
            };
            fighter_commands(
                content,
                state,
                combat,
                seat,
                |f| f.routed,
                |target| Command::RallyUnit { target },
            )
        }
        (EventEffect::AegisTokens { .. }, Place::Combat) => {
            if modifiers::can_gain_combat_tokens(state, seat) {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (EventEffect::RoutUnit, Place::Combat) => {
            let Some(combat) = state.combat() else {
                return Vec::new();
            };
            let Some(enemy) = opponent(combat) else {
                return Vec::new();
            };
            fighter_commands(
                content,
                state,
                combat,
                enemy,
                |f| effects::can_rout(state, enemy, f.combatant),
                |target| Command::RoutUnit { target },
            )
        }
        (EventEffect::StrikeAllOffence, Place::Strike) => {
            let any = state.orbital.as_ref().is_some_and(|strike| {
                strike.dice.count(Face::Defence) + strike.dice.count(Face::Morale) > 0
            });
            if any {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        (EventEffect::CrossStormsAndMorale, Place::Advance) => vec![Command::Execute],
        (EventEffect::RallySystem, Place::Operations) => systems_with_units(state, seat, true)
            .into_iter()
            .map(|system| Command::ChooseSystem { system })
            .collect(),
        (EventEffect::RoutInSystem, Place::Operations) => {
            let systems = systems_with_units(state, seat, false);
            let mut seen = BTreeSet::new();
            state
                .pieces()
                .units()
                .filter(|unit| unit.owner != seat && !unit.routed)
                .filter(|unit| systems.contains(&state.board().area(unit.area).system))
                .filter(|unit| {
                    effects::can_rout(state, unit.owner, Combatant::Unit { unit: unit.id })
                })
                .filter(|unit| seen.insert((unit.area, unit.kind.clone())))
                .map(|unit| Command::RoutUnit {
                    target: Combatant::Unit { unit: unit.id },
                })
                .collect()
        }
        (EventEffect::TurnStorm, Place::Storm { storm, .. }) => {
            if turn_moves(state, storm).is_empty() {
                Vec::new()
            } else {
                vec![Command::Execute]
            }
        }
        _ => Vec::new(),
    }
}

/// Ходы шторма в любом из восьми направлений.
fn turn_moves(state: &GameState, storm: Border) -> Vec<(Border, Direction)> {
    storm::legal_moves(state, &Direction::ALL)
        .into_iter()
        .filter(|&(from, _)| from == storm)
        .collect()
}

/// Сбросить замысел игрока в его колоду событий и перетасовать её.
fn discard_scheme(ctx: &mut Ctx<'_>, seat: Seat) {
    let player = ctx.state.player_mut(seat);
    let Some(card) = player.scheme.take() else {
        return;
    };
    player.event_deck.push(card.clone());
    let mut deck = std::mem::take(&mut ctx.state.player_mut(seat).event_deck);
    ctx.state.rng.shuffle(&mut deck);
    ctx.state.player_mut(seat).event_deck = deck;
    ctx.emit(EventKind::SchemeUsed { seat, card });
    ctx.emit(EventKind::EventDeckShuffled { seat });
}

fn rally_unit(ctx: &mut Ctx<'_>, unit: UnitId) -> bool {
    let Some(piece) = ctx.state.pieces.unit_mut(unit) else {
        return false;
    };
    let was = piece.routed;
    piece.routed = false;
    was
}

fn apply(ctx: &mut Ctx<'_>, seat: Seat, card: &EventCardId, command: Command, place: Place) {
    let effect = ctx
        .content
        .event(card)
        .effect
        .clone()
        .expect("schemes have abilities");
    discard_scheme(ctx, seat);
    match (effect, command) {
        (EventEffect::RallyUnit, Command::RallyUnit { target }) => {
            let area = ctx.state.combat().expect("combat window").area;
            effects::rally(ctx, seat, area, target);
        }
        (EventEffect::AegisTokens { base }, Command::Execute) => {
            let forges = ctx
                .state
                .player(seat)
                .assets
                .count(crate::economy::AssetKind::Forge);
            for _ in 0..base.saturating_add(forges) {
                effects::gain_combat_token(ctx, seat, Face::Defence);
            }
        }
        (EventEffect::RoutUnit, Command::RoutUnit { target }) => {
            let combat = ctx.state.combat().expect("combat window");
            let area = combat.area;
            let role = combat.role_of(seat).expect("own combat");
            let enemy = combat.side(role.opponent()).seat;
            effects::rout(ctx, enemy, area, target);
        }
        (EventEffect::StrikeAllOffence, Command::Execute) => {
            for from in [Face::Defence, Face::Morale] {
                loop {
                    let strike = ctx.state.orbital.as_mut().expect("strike window");
                    if !strike.dice.convert(from, Face::Offence) {
                        break;
                    }
                    ctx.emit(EventKind::DieConverted {
                        seat,
                        from,
                        to: Face::Offence,
                    });
                }
            }
        }
        (EventEffect::CrossStormsAndMorale, Command::Execute) => {
            let source = Source::Card(card.0.clone());
            for effect in [
                modifiers::Effect::Allow(Rule::CrossStorm { class: None }),
                modifiers::Effect::StartingDie { face: Face::Morale },
            ] {
                ctx.state.modifiers.add(Modifier {
                    owner: seat,
                    source: source.clone(),
                    duration: Duration::Order,
                    effect,
                });
            }
        }
        (EventEffect::RallySystem, Command::ChooseSystem { system }) => {
            let units: Vec<UnitId> = ctx
                .state
                .pieces()
                .units()
                .filter(|u| u.owner == seat && u.routed)
                .filter(|u| ctx.state.board().area(u.area).system == system)
                .map(|u| u.id)
                .collect();
            let rallied: Vec<UnitId> = units
                .into_iter()
                .filter(|&unit| rally_unit(ctx, unit))
                .collect();
            ctx.emit(EventKind::UnitsRallied {
                seat,
                units: rallied,
            });
        }
        (EventEffect::RoutInSystem, Command::RoutUnit { target }) => {
            let Combatant::Unit { unit } = target else {
                unreachable!("only units are offered");
            };
            let piece = ctx.state.pieces().unit(unit).expect("offered unit");
            let (owner, area) = (piece.owner, piece.area);
            effects::rout(ctx, owner, area, target);
        }
        (EventEffect::TurnStorm, Command::Execute) => {
            let Place::Storm { storm, mover, .. } = place else {
                unreachable!("storm window");
            };
            ctx.emit(EventKind::StormMoveCancelled { seat: mover, storm });
        }
        (effect, command) => unreachable!("scheme {effect:?} got {command:?}"),
    }
}

impl Step for WindowFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match &self.stage {
                Stage::TurnStorm { .. } => return Flow::Await,
                Stage::Finished => return Flow::Done(FrameResult::Finished),
                Stage::Offers => {
                    let Some(Offer::Scheme { seat, card }) = self.offers.front() else {
                        if let Place::Storm {
                            mover,
                            storm,
                            direction,
                        } = self.place
                            && !self.cancelled
                        {
                            effects::move_storm(ctx, mover, storm, direction);
                        }
                        self.stage = Stage::Finished;
                        continue;
                    };
                    let usable = ctx.state.player(*seat).scheme.as_ref() == Some(card)
                        && !scheme_options(ctx.content, ctx.state, *seat, card, self.place)
                            .is_empty();
                    if usable && !self.cancelled {
                        return Flow::Await;
                    }
                    self.offers.pop_front();
                }
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        match &self.stage {
            Stage::Offers => {
                let Some(Offer::Scheme { seat, card }) = self.offers.front() else {
                    return Vec::new();
                };
                let mut options = scheme_options(content, state, *seat, card, self.place);
                if !self.forced {
                    options.push(Command::Done);
                }
                vec![DecisionRequest {
                    seat: *seat,
                    kind: DecisionKind::UseScheme { card: card.clone() },
                    options,
                }]
            }
            Stage::TurnStorm { seat, card } => {
                let Place::Storm { storm, .. } = self.place else {
                    return Vec::new();
                };
                let legal = turn_moves(state, storm);
                let moves = legal
                    .iter()
                    .map(|&(storm, direction)| StormMove {
                        storm,
                        direction,
                        to: storm::shifted(storm, direction)
                            .expect("legal moves stay on the board"),
                    })
                    .collect();
                vec![DecisionRequest {
                    seat: *seat,
                    kind: DecisionKind::MoveStorm {
                        card: card.clone(),
                        moves,
                    },
                    options: legal
                        .into_iter()
                        .map(|(storm, direction)| Command::MoveStorm { storm, direction })
                        .collect(),
                }]
            }
            Stage::Finished => Vec::new(),
        }
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match (&self.stage, command) {
            (Stage::Offers, Command::Done) => {
                self.offers.pop_front();
            }
            (Stage::Offers, command) => {
                let offer = self.offers.pop_front().expect("an offer was asked");
                debug_assert_eq!(offer.seat(), seat);
                let Offer::Scheme { card, .. } = offer;
                let turn = matches!(
                    ctx.content.event(&card).effect,
                    Some(EventEffect::TurnStorm)
                );
                apply(ctx, seat, &card, command, self.place);
                if turn {
                    self.cancelled = true;
                    self.stage = Stage::TurnStorm { seat, card };
                }
            }
            (Stage::TurnStorm { .. }, Command::MoveStorm { storm, direction }) => {
                effects::move_storm(ctx, seat, storm, direction);
                self.offers.clear();
                self.stage = Stage::Offers;
            }
            (_, command) => unreachable!("ability window got {command:?}"),
        }
    }
}
