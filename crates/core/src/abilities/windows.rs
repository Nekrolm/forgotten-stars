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

use crate::board::{AreaId, Border, SystemId};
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
    /// Конец фазы планирования.
    Planning,
    /// Участник боя игрока `owner` только что дрогнул.
    Routed {
        owner: Seat,
        target: Combatant,
        area: AreaId,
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
    /// Перенос отрядов одной области: первый отряд выбрал откуда и куда.
    Relocate {
        seat: Seat,
        card: EventCardId,
        from: AreaId,
        to: AreaId,
    },
    /// Переброс кубиков удара: сколько ещё не переброшенных кубиков каждой грани.
    LensReroll {
        seat: Seat,
        card: EventCardId,
        left: [u8; 3],
    },
    /// Кубик удара на выбор после переброса.
    LensGain {
        seat: Seat,
        card: EventCardId,
    },
    /// Наступление вместо раскрытия приказа: начать его в системе.
    Raid {
        seat: Seat,
        system: SystemId,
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

    /// После переброса кубиков удара: выбрать кубик.
    fn after_lens(&self) -> Stage {
        match &self.stage {
            Stage::LensReroll { seat, card, .. } => Stage::LensGain {
                seat: *seat,
                card: card.clone(),
            },
            _ => Stage::Offers,
        }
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
    // Одновременные эффекты вне боя разыгрываются от первого игрока по часовой стрелке.
    let seats: Vec<Seat> = ctx
        .state
        .turn_order()
        .into_iter()
        .filter(|&seat| seat != mover)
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

/// Конец фазы планирования: замыслы игроков в порядке хода.
pub(crate) fn planning_window(ctx: &mut Ctx<'_>) -> Option<Frame> {
    let seats = ctx.state.turn_order();
    let offers = scheme_offers(
        ctx.content,
        ctx.state,
        &seats,
        SchemeWindow::PlanningEnd,
        Place::Planning,
    );
    WindowFrame::open(Place::Planning, offers)
}

/// Отряд в бою дрогнул: соперники с подходящим замыслом получают реакцию. Реакция
/// разыгрывается окном замысла, см. [`routed_window`].
pub(crate) fn scheme_reactions(
    content: &Content,
    state: &GameState,
    event: &crate::event::Event,
) -> Vec<crate::triggers::Reaction> {
    if event.visibility != crate::event::Visibility::Public {
        return Vec::new();
    }
    let EventKind::UnitRouted { owner, area, .. } = &event.kind else {
        return Vec::new();
    };
    let Some(combat) = state.combat() else {
        return Vec::new();
    };
    if combat.area != *area || combat.role_of(*owner).is_none() {
        return Vec::new();
    }
    [combat.attacker.seat, combat.defender.seat]
        .into_iter()
        .filter(|&seat| seat != *owner)
        .filter_map(|seat| {
            let card = scheme_in(content, state, seat, SchemeWindow::EnemyRouted)?;
            Some(crate::triggers::Reaction {
                owner: seat,
                source: Source::Event(card.0),
                event: event.kind.clone(),
            })
        })
        .collect()
}

/// Окно замысла на дрогнувший отряд противника.
pub(crate) fn routed_window(ctx: &mut Ctx<'_>, seat: Seat, event: &EventKind) -> Option<Frame> {
    let EventKind::UnitRouted {
        owner,
        target,
        area,
    } = *event
    else {
        return None;
    };
    let place = Place::Routed {
        owner,
        target,
        area,
    };
    let offers = scheme_offers(
        ctx.content,
        ctx.state,
        &[seat],
        SchemeWindow::EnemyRouted,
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
        (EventEffect::WithdrawAll, Place::Combat) => withdraw_targets(state, seat)
            .into_iter()
            .map(|area| Command::ChooseArea { area })
            .collect(),
        (EventEffect::RazeStructure, Place::Combat) => {
            let Some(combat) = state.combat().filter(|combat| combat.on_world) else {
                return Vec::new();
            };
            state
                .pieces()
                .structures_in(combat.area)
                .map(|structure| Command::DestroyStructure {
                    structure: structure.id,
                })
                .collect()
        }
        (EventEffect::StrikeRerollAndDie, Place::Strike) => vec![Command::Execute],
        (EventEffect::RelocateGroup, Place::Operations) => relocate_options(state, seat, None),
        (EventEffect::RaidAdvance { min_units }, Place::Operations) => state
            .board()
            .systems()
            .iter()
            .map(|system| system.id)
            .filter(|&system| {
                let count = state
                    .pieces()
                    .units()
                    .filter(|u| u.owner == seat && state.board().area(u.area).system == system)
                    .count();
                count >= usize::from(*min_units)
            })
            .map(|system| Command::ChooseSystem { system })
            .collect(),
        (EventEffect::ShiftOrder, Place::Planning) => shift_options(state, seat),
        (
            EventEffect::FinishRouted,
            Place::Routed {
                owner,
                target,
                area,
            },
        ) => {
            let present = state.combat().is_some_and(|combat| {
                combat.area == area
                    && fighters(content, state, combat, owner)
                        .iter()
                        .any(|f| f.combatant == target && f.routed)
            });
            if present && !matches!(target, Combatant::Bastion { .. }) {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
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

/// Соседние свои области, куда можно увести все свои отряды из боя: того же вида, что
/// область боя, шторм на границе мешает.
fn withdraw_targets(state: &GameState, seat: Seat) -> Vec<AreaId> {
    let Some(combat) = state.combat() else {
        return Vec::new();
    };
    let any_unit = state
        .pieces()
        .units_in(combat.area)
        .any(|unit| unit.owner == seat);
    if !any_unit {
        return Vec::new();
    }
    let board = state.board();
    let class = if combat.on_world {
        crate::pieces::UnitClass::Ground
    } else {
        crate::pieces::UnitClass::Ship
    };
    let can_cross = modifiers::can_cross_storm(state, seat, class);
    board
        .links(combat.area)
        .iter()
        .filter(|link| board.area(link.to).is_world() == combat.on_world)
        .filter(|link| {
            link.border
                .is_none_or(|border| !board.has_storm(border) || can_cross)
        })
        .map(|link| link.to)
        .filter(|&area| state.pieces().status(area, seat) == crate::pieces::AreaStatus::Friendly)
        .collect()
}

/// Перенос отрядов: свой отряд одной области в свою или ничью область того же вида.
/// `fixed` — уже выбранные область отправления и назначения.
fn relocate_options(
    state: &GameState,
    seat: Seat,
    fixed: Option<(AreaId, AreaId)>,
) -> Vec<Command> {
    use crate::pieces::AreaStatus;
    let board = state.board();
    let mut seen = BTreeSet::new();
    let mut options = Vec::new();
    for unit in state.pieces().units() {
        if unit.owner != seat || fixed.is_some_and(|(from, _)| from != unit.area) {
            continue;
        }
        if !seen.insert((unit.area, unit.kind.clone(), unit.routed)) {
            continue;
        }
        let ship = unit.class == crate::pieces::UnitClass::Ship;
        for area in board.areas() {
            if area.id == unit.area || area.is_void() != ship {
                continue;
            }
            if fixed.is_some_and(|(_, to)| to != area.id) {
                continue;
            }
            let status = state.pieces().status(area.id, seat);
            if matches!(status, AreaStatus::Friendly | AreaStatus::Uncontrolled) {
                options.push(Command::MoveUnit {
                    unit: unit.id,
                    to: area.id,
                });
            }
        }
    }
    options
}

/// Свои жетоны приказов в стопках, которые можно переложить наверх или вниз.
fn shift_options(state: &GameState, seat: Seat) -> Vec<Command> {
    let mut options = Vec::new();
    for (system, stack) in state.orders.iter() {
        for (index, token) in stack.iter().enumerate() {
            if token.owner != seat {
                continue;
            }
            let index_u8 = u8::try_from(index).expect("short stacks");
            if index + 1 < stack.len() {
                options.push(Command::ShiftOrder {
                    system,
                    index: index_u8,
                    top: true,
                });
            }
            if index > 0 {
                options.push(Command::ShiftOrder {
                    system,
                    index: index_u8,
                    top: false,
                });
            }
        }
    }
    options
}

const FACES: [Face; 3] = [Face::Offence, Face::Defence, Face::Morale];

fn face_index(face: Face) -> usize {
    FACES.iter().position(|&f| f == face).expect("three faces")
}

/// Переброс кубиков удара: грани, у которых остались не переброшенные кубики.
fn lens_options(state: &GameState, left: [u8; 3]) -> Vec<Command> {
    let Some(strike) = state.orbital.as_ref() else {
        return Vec::new();
    };
    FACES
        .into_iter()
        .filter(|&face| left[face_index(face)] > 0 && strike.dice.count(face) > 0)
        .map(|face| Command::RerollDie { face })
        .collect()
}

fn lens_gain_options(state: &GameState) -> Vec<Command> {
    if state
        .orbital
        .as_ref()
        .is_none_or(|strike| strike.dice.is_full())
    {
        return Vec::new();
    }
    FACES
        .into_iter()
        .map(|face| Command::GainDie { face })
        .collect()
}

/// Ходы шторма в любом из восьми направлений.
fn turn_moves(state: &GameState, storm: Border) -> Vec<(Border, Direction)> {
    storm::legal_moves(state, &Direction::ALL)
        .into_iter()
        .filter(|&(from, _)| from == storm)
        .collect()
}

/// Сбросить замысел игрока в его колоду событий и перетасовать её.
pub(crate) fn discard_scheme(ctx: &mut Ctx<'_>, seat: Seat) {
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

/// Применить замысел. Возвращает следующую стадию окна, если у замысла есть продолжение.
fn apply(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    card: &EventCardId,
    command: Command,
    place: Place,
) -> Option<Stage> {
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
            return Some(Stage::TurnStorm {
                seat,
                card: card.clone(),
            });
        }
        (EventEffect::WithdrawAll, Command::ChooseArea { area: to }) => {
            let combat = ctx.state.combat().expect("combat window");
            let from = combat.area;
            let units: Vec<UnitId> = ctx
                .state
                .pieces()
                .units_in(from)
                .filter(|u| u.owner == seat)
                .map(|u| u.id)
                .collect();
            for &unit in &units {
                effects::move_unit(ctx, unit, to);
            }
            ctx.state.modifiers.add(Modifier {
                owner: seat,
                source: Source::Event(card.0.clone()),
                duration: Duration::ExecutionRound,
                effect: modifiers::Effect::Forbid(Rule::SufferDamage),
            });
            ctx.emit(EventKind::UnitsWithdrawn {
                seat,
                units,
                from,
                to,
            });
        }
        (EventEffect::RazeStructure, Command::DestroyStructure { structure }) => {
            effects::destroy_structure(ctx, structure, crate::event::DestroyCause::EventCard);
        }
        (EventEffect::StrikeRerollAndDie, Command::Execute) => {
            let dice = &ctx.state.orbital.as_ref().expect("strike window").dice;
            let left = FACES.map(|face| u8::try_from(dice.count(face)).unwrap_or(u8::MAX));
            return Some(Stage::LensReroll {
                seat,
                card: card.clone(),
                left,
            });
        }
        (EventEffect::RelocateGroup, Command::MoveUnit { unit, to }) => {
            let from = ctx.state.pieces().unit(unit).expect("offered unit").area;
            effects::move_unit(ctx, unit, to);
            return Some(Stage::Relocate {
                seat,
                card: card.clone(),
                from,
                to,
            });
        }
        (EventEffect::RaidAdvance { .. }, Command::ChooseSystem { system }) => {
            return Some(Stage::Raid { seat, system });
        }
        (EventEffect::ShiftOrder, Command::ShiftOrder { system, index, top }) => {
            ctx.state.orders.shift(system, usize::from(index), top);
            ctx.emit(EventKind::OrderShifted { seat, system, top });
        }
        (EventEffect::FinishRouted, Command::Execute) => {
            let Place::Routed {
                owner,
                target,
                area,
            } = place
            else {
                unreachable!("rout window");
            };
            effects::destroy_combatant(ctx, owner, area, target);
        }
        (effect, command) => unreachable!("scheme {effect:?} got {command:?}"),
    }
    None
}

impl Step for WindowFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match &self.stage {
                Stage::TurnStorm { .. } => return Flow::Await,
                Stage::Relocate { seat, from, to, .. } => {
                    if relocate_options(ctx.state, *seat, Some((*from, *to))).is_empty() {
                        self.stage = Stage::Offers;
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::LensReroll { left, .. } => {
                    if lens_options(ctx.state, *left).is_empty() {
                        self.stage = self.after_lens();
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::LensGain { .. } => {
                    if lens_gain_options(ctx.state).is_empty() {
                        self.stage = Stage::Offers;
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::Raid { seat, system } => {
                    let frame = crate::ops::advance::AdvanceFrame::new(*seat, *system);
                    self.stage = Stage::Offers;
                    return Flow::Push(Frame::Advance(frame));
                }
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
            Stage::Relocate {
                seat,
                card,
                from,
                to,
            } => {
                let mut options = relocate_options(state, *seat, Some((*from, *to)));
                options.push(Command::Done);
                vec![DecisionRequest {
                    seat: *seat,
                    kind: DecisionKind::UseScheme { card: card.clone() },
                    options,
                }]
            }
            Stage::LensReroll { seat, card, left } => {
                let mut options = lens_options(state, *left);
                options.push(Command::Done);
                vec![DecisionRequest {
                    seat: *seat,
                    kind: DecisionKind::UseScheme { card: card.clone() },
                    options,
                }]
            }
            Stage::LensGain { seat, card } => vec![DecisionRequest {
                seat: *seat,
                kind: DecisionKind::UseScheme { card: card.clone() },
                options: lens_gain_options(state),
            }],
            Stage::Raid { .. } | Stage::Finished => Vec::new(),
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
                if let Some(stage) = apply(ctx, seat, &card, command, self.place) {
                    if matches!(stage, Stage::TurnStorm { .. }) {
                        self.cancelled = true;
                    }
                    self.stage = stage;
                }
            }
            (Stage::Relocate { .. }, Command::MoveUnit { unit, to }) => {
                effects::move_unit(ctx, unit, to);
            }
            (Stage::Relocate { .. }, Command::Done) => self.stage = Stage::Offers,
            (Stage::LensReroll { left, .. }, Command::RerollDie { face }) => {
                let mut left = *left;
                left[face_index(face)] -= 1;
                let to = effects::roll_face(ctx.state);
                let strike = ctx.state.orbital.as_mut().expect("strike window");
                let index = strike
                    .dice
                    .dice()
                    .iter()
                    .position(|&f| f == face)
                    .expect("offered face");
                strike.dice.set(index, to);
                ctx.emit(EventKind::DieRerolled {
                    seat,
                    from: face,
                    to,
                });
                if let Stage::LensReroll { left: stored, .. } = &mut self.stage {
                    *stored = left;
                }
            }
            (Stage::LensReroll { .. }, Command::Done) => self.stage = self.after_lens(),
            (Stage::LensGain { .. }, Command::GainDie { face }) => {
                let strike = ctx.state.orbital.as_mut().expect("strike window");
                if strike.dice.gain(face) {
                    ctx.emit(EventKind::DieGained {
                        seat,
                        face,
                        rolled: false,
                    });
                }
                self.stage = Stage::Offers;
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
