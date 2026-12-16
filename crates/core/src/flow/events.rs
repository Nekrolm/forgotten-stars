//! Шаг события фазы обновления для одного игрока: карты событий и движение шторма.
//!
//! 1. Жетоны приказов с колоды событий возвращаются в запас. Игрок берёт столько карт,
//!    сколько жетонов там лежало (не больше, чем есть в колоде), и оставляет одну. Взятые
//!    карты видит только он; показывает он лишь оставленную.
//! 2. Он обязан передвинуть один шторм в одном из двух направлений с оставленной карты,
//!    если такой ход возможен.
//! 3. Он может применить способность карты. Тактика разыгрывается сразу.
//! 4. Все взятые карты возвращаются в колоду, колода тасуется.
//!
//! Если жетонов на колоде не было, игрок открывает верхнюю карту, двигает шторм по её
//! указателю и замешивает карту обратно, не применяя способность.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, SystemId};
use crate::content::{Content, EventCardId, EventEffect, FreeUnitsChoice, PlacementWorld};
use crate::decision::{Bounty, Command, DecisionKind, DecisionRequest, StormMove};
use crate::economy::MAX_ASSETS_PER_KIND;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step, faction_of};
use crate::event::{EventKind, PlacementSource};
use crate::pieces::AreaStatus;
use crate::player::Seat;
use crate::state::GameState;
use crate::storm;
use crate::system::AssetIcon;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    Draw,
    /// Игрок выбирает одну из взятых карт.
    Choose,
    /// Двинуть шторм по указателю карты.
    Storm {
        card: EventCardId,
        /// Карта открыта только ради шторма: способность не применяется.
        storm_only: bool,
    },
    /// Применить способность карты или отказаться.
    Ability {
        card: EventCardId,
    },
    /// Вернуть карты в колоду и перетасовать её.
    Shuffle,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct EventStepFrame {
    seat: Seat,
    stage: Stage,
    /// Взятые карты. Скрыты от соперников: в вид партии шаги не попадают.
    drawn: Vec<EventCardId>,
}

impl EventStepFrame {
    pub fn new(seat: Seat) -> Self {
        Self {
            seat,
            stage: Stage::Draw,
            drawn: Vec::new(),
        }
    }

    /// Чей это шаг и какие карты сейчас у него в руках. Нужно проверке инвариантов.
    pub(crate) fn held_cards(&self) -> (Seat, &[EventCardId]) {
        (self.seat, &self.drawn)
    }

    fn draw(&mut self, ctx: &mut Ctx<'_>) {
        let seat = self.seat;
        let player = ctx.state.player_mut(seat);
        let tokens: Vec<_> = std::mem::take(&mut player.event_deck_orders);
        for &kind in &tokens {
            *player.orders_in_hand.entry(kind).or_default() += 1;
        }
        let count = tokens.len().min(player.event_deck.len());
        let at = player.event_deck.len() - count;
        self.drawn = player.event_deck.split_off(at);
        if !tokens.is_empty() {
            ctx.emit(EventKind::OrdersReturned {
                seat,
                count: u8::try_from(tokens.len()).expect("eight order tokens"),
            });
        }
        if self.drawn.is_empty() {
            // Приказов на колоде не было: верхняя карта открывается только ради шторма.
            let player = ctx.state.player_mut(seat);
            let card = player
                .event_deck
                .pop()
                .expect("event decks are never empty");
            self.drawn.push(card.clone());
            ctx.emit(EventKind::EventCardRevealed {
                seat,
                card: card.clone(),
            });
            self.stage = Stage::Storm {
                card,
                storm_only: true,
            };
            return;
        }
        ctx.emit(EventKind::EventCardsDrawn {
            seat,
            count: u8::try_from(self.drawn.len()).expect("eight cards"),
        });
        ctx.emit_private(
            seat,
            EventKind::OwnEventCardsDrawn {
                cards: self.drawn.clone(),
            },
        );
        if let [card] = self.drawn.as_slice() {
            let card = card.clone();
            self.choose(ctx, card);
        } else {
            self.stage = Stage::Choose;
        }
    }

    fn choose(&mut self, ctx: &mut Ctx<'_>, card: EventCardId) {
        ctx.emit(EventKind::EventCardChosen {
            seat: self.seat,
            card: card.clone(),
        });
        self.stage = Stage::Storm {
            card,
            storm_only: false,
        };
    }

    fn after_storm(&mut self, card: EventCardId, storm_only: bool) {
        self.stage = if storm_only {
            Stage::Shuffle
        } else {
            Stage::Ability { card }
        };
    }
}

fn friendly_worlds(state: &GameState, seat: Seat) -> impl Iterator<Item = AreaId> + '_ {
    state
        .board()
        .areas()
        .iter()
        .filter(|area| area.is_world())
        .map(|area| area.id)
        .filter(move |&area| state.pieces().status(area, seat) == AreaStatus::Friendly)
}

fn has_own_kind_in_system(state: &GameState, seat: Seat, system: SystemId, kind: &str) -> bool {
    state.board().areas_of(system).any(|area| {
        state
            .pieces()
            .units_in(area.id)
            .any(|unit| unit.owner == seat && unit.kind == kind)
    })
}

/// Варианты постановки бесплатных отрядов по одному варианту карты.
fn placement_options(state: &GameState, seat: Seat, choice: &FreeUnitsChoice) -> Vec<(AreaId, u8)> {
    friendly_worlds(state, seat)
        .filter(|&area| match choice.world {
            PlacementWorld::Any => true,
            PlacementWorld::WithOwnStructure => state
                .pieces()
                .structures_in(area)
                .any(|structure| structure.owner == seat),
            PlacementWorld::SystemWithoutKind => {
                let system = state.board().area(area).system;
                !has_own_kind_in_system(state, seat, system, &choice.unit)
            }
        })
        .map(|area| (area, choice.count))
        .collect()
}

/// Сколько фигурок вида ещё в запасе.
fn figures_left(content: &Content, state: &GameState, seat: Seat, kind: &str) -> u8 {
    let faction = faction_of(content, state, seat);
    let total = faction.unit(kind).map_or(0, |unit| unit.figures);
    let on_board = u8::try_from(state.pieces().figures_on_board(seat, kind)).unwrap_or(u8::MAX);
    total.saturating_sub(on_board)
}

/// Варианты применения способности карты, без отказа. Пусто, если применить её нельзя.
pub(crate) fn ability_options(
    content: &Content,
    state: &GameState,
    seat: Seat,
    card: &EventCardId,
) -> Vec<Command> {
    let Some(effect) = &content.event(card).effect else {
        return Vec::new();
    };
    match effect {
        EventEffect::PlaceFreeUnits { choices } => {
            let mut seen = BTreeSet::new();
            let mut options = Vec::new();
            for choice in choices {
                // Ставится столько, сколько фигурок осталось, но не больше числа на карте.
                let count = choice
                    .count
                    .min(figures_left(content, state, seat, &choice.unit));
                if count == 0 {
                    continue;
                }
                for (area, _) in placement_options(state, seat, choice) {
                    let command = Command::PlaceUnits {
                        unit: choice.unit.clone(),
                        area,
                        count,
                    };
                    if seen.insert((choice.unit.clone(), area, count)) {
                        options.push(command);
                    }
                }
            }
            options
        }
        EventEffect::WorldBounty => {
            let assets = state.player(seat).assets;
            let mut options = Vec::new();
            for area in friendly_worlds(state, seat) {
                let world = state.board().area(area).world().expect("worlds only");
                let kinds = match world.asset {
                    None => Vec::new(),
                    Some(AssetIcon::Any) => crate::economy::AssetKind::ALL.to_vec(),
                    Some(icon) => icon.fixed().into_iter().collect(),
                };
                for kind in kinds {
                    if assets.count(kind) < MAX_ASSETS_PER_KIND {
                        options.push(Command::WorldBounty {
                            world: area,
                            take: Bounty::Asset(kind),
                        });
                    }
                }
                if world.materiel > 0 {
                    options.push(Command::WorldBounty {
                        world: area,
                        take: Bounty::Materiel,
                    });
                }
            }
            options
        }
        EventEffect::GainAssets { .. } => vec![Command::Execute],
    }
}

fn resolve(ctx: &mut Ctx<'_>, seat: Seat, card: &EventCardId, command: Command) {
    ctx.emit(EventKind::EventCardResolved {
        seat,
        card: card.clone(),
    });
    match command {
        Command::PlaceUnits { unit, area, count } => {
            for _ in 0..count {
                let source = PlacementSource::EventCard(card.clone());
                effects::place_free_unit(ctx, seat, &unit, area, source)
                    .expect("option counts available figures");
            }
        }
        Command::WorldBounty { world, take } => match take {
            Bounty::Asset(kind) => effects::gain_asset(ctx, seat, kind),
            Bounty::Materiel => {
                let income = ctx
                    .state
                    .board
                    .area(world)
                    .world()
                    .map_or(0, |w| w.materiel);
                effects::gain_materiel(ctx, seat, income);
            }
        },
        Command::Execute => {
            let Some(EventEffect::GainAssets { assets }) = &ctx.content.event(card).effect else {
                unreachable!("plain resolution is offered only for asset gains");
            };
            for &kind in assets {
                effects::gain_asset(ctx, seat, kind);
            }
        }
        other => unreachable!("event ability got {other:?}"),
    }
}

impl Step for EventStepFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match &self.stage {
                Stage::Draw => self.draw(ctx),
                Stage::Choose => return Flow::Await,
                Stage::Storm { card, storm_only } => {
                    let (card, storm_only) = (card.clone(), *storm_only);
                    let directions = ctx.content.event(&card).storm;
                    if !storm::legal_moves(ctx.state, &directions).is_empty() {
                        return Flow::Await;
                    }
                    ctx.emit(EventKind::StormStayed {
                        seat: self.seat,
                        card: card.clone(),
                    });
                    self.after_storm(card, storm_only);
                }
                Stage::Ability { card } => {
                    if !ability_options(ctx.content, ctx.state, self.seat, card).is_empty() {
                        return Flow::Await;
                    }
                    self.stage = Stage::Shuffle;
                }
                Stage::Shuffle => {
                    let seat = self.seat;
                    let player = ctx.state.player_mut(seat);
                    player.event_deck.append(&mut self.drawn);
                    let mut deck = std::mem::take(&mut ctx.state.player_mut(seat).event_deck);
                    ctx.state.rng.shuffle(&mut deck);
                    ctx.state.player_mut(seat).event_deck = deck;
                    ctx.emit(EventKind::EventDeckShuffled { seat });
                    self.stage = Stage::Finished;
                }
                Stage::Finished => return Flow::Done(FrameResult::Finished),
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let (kind, options) = match &self.stage {
            Stage::Choose => (
                DecisionKind::ChooseEventCard {
                    drawn: u8::try_from(self.drawn.len()).expect("eight cards"),
                },
                // Одинаковых карт в колоде нет, но повторы на всякий случай не предлагаются.
                self.drawn
                    .iter()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(|card| Command::ChooseEventCard { card: card.clone() })
                    .collect(),
            ),
            Stage::Storm { card, .. } => {
                let legal = storm::legal_moves(state, &content.event(card).storm);
                let moves = legal
                    .iter()
                    .map(|&(storm, direction)| StormMove {
                        storm,
                        direction,
                        to: storm::shifted(storm, direction)
                            .expect("legal moves stay on the board"),
                    })
                    .collect();
                (
                    DecisionKind::MoveStorm {
                        card: card.clone(),
                        moves,
                    },
                    legal
                        .into_iter()
                        .map(|(storm, direction)| Command::MoveStorm { storm, direction })
                        .collect(),
                )
            }
            Stage::Ability { card } => {
                let mut options = ability_options(content, state, self.seat, card);
                options.push(Command::Done);
                (DecisionKind::ResolveEvent { card: card.clone() }, options)
            }
            Stage::Draw | Stage::Shuffle | Stage::Finished => return Vec::new(),
        };
        vec![DecisionRequest {
            seat: self.seat,
            kind,
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match (&self.stage, command) {
            (Stage::Choose, Command::ChooseEventCard { card }) => self.choose(ctx, card),
            (Stage::Storm { card, storm_only }, Command::MoveStorm { storm, direction }) => {
                let (card, storm_only) = (card.clone(), *storm_only);
                let to = storm::shifted(storm, direction).expect("option is a legal move");
                let board = &mut ctx.state.board;
                let removed = board.remove_storm(storm);
                let placed = board.place_storm(to);
                debug_assert!(removed && placed, "storm move was checked");
                ctx.state.moved_storms.insert(to);
                ctx.emit(EventKind::StormMoved {
                    seat,
                    from: storm,
                    to,
                    direction,
                });
                self.after_storm(card, storm_only);
            }
            (Stage::Ability { card }, command) => {
                let card = card.clone();
                if command != Command::Done {
                    resolve(ctx, seat, &card, command);
                }
                self.stage = Stage::Shuffle;
            }
            (_, command) => unreachable!("event step got {command:?}"),
        }
    }
}
