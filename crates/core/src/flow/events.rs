//! Шаг события фазы обновления для одного игрока: карты событий и движение шторма.
//!
//! 1. Жетоны приказов с колоды событий возвращаются в запас. Игрок берёт столько карт,
//!    сколько жетонов там лежало (не больше, чем есть в колоде), и оставляет одну. Взятые
//!    карты видит только он; показывает он лишь оставленную.
//! 2. Он обязан передвинуть один шторм в одном из двух направлений с оставленной карты,
//!    если такой ход возможен.
//! 3. Он может применить способность карты. Тактика разыгрывается сразу; замысел
//!    остаётся у игрока в игре (прежний замысел возвращается в колоду).
//! 4. Все взятые карты, кроме вошедшего в игру замысла, возвращаются в колоду, колода
//!    тасуется.
//!
//! Перед движением шторма другие игроки могут отменить его замыслом (окно
//! `abilities::storm_window`). Тактики с покупкой улучшения открывают лавку
//! (`ops::strategize::ShopFrame`), тактика-эхо берёт ещё карты и разыгрывает одну из них.
//!
//! Если жетонов на колоде не было, игрок открывает верхнюю карту, двигает шторм по её
//! указателю и замешивает карту обратно, не применяя способность.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::abilities;
use crate::board::Border;
use crate::board::{AreaId, SystemId};
use crate::content::{
    Content, EventCardId, EventCardKind, EventEffect, FreeUnitsChoice, PlacementWorld,
};
use crate::decision::{Bounty, Command, DecisionKind, DecisionRequest, StormMove};
use crate::economy::MAX_ASSETS_PER_KIND;
use crate::effects;
use crate::engine::frame::{Ctx, Flow, Frame, FrameResult, Step, faction_of};
use crate::event::{DestroyCause, EventKind, PlacementSource};
use crate::ops::strategize::{Pricing, ShopFrame};
use crate::pieces::{AreaStatus, StructureKind};
use crate::player::Seat;
use crate::state::GameState;
use crate::storm::{self, Direction};
use crate::system::{AssetIcon, Edge};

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
    /// Шторм сейчас сдвинется; другие игроки могут отменить ход замыслом.
    StormReaction {
        card: EventCardId,
        storm_only: bool,
        storm: Border,
        direction: Direction,
    },
    /// Применить способность карты или отказаться.
    Ability {
        card: EventCardId,
    },
    /// Открыть лавку улучшений по способности карты.
    Shop {
        card: EventCardId,
        pricing: Pricing,
        combat: bool,
        orders: bool,
    },
    /// Взять ещё `count` карт и разыграть одну из них (тактика-эхо).
    Echo {
        count: u8,
    },
    /// Выбрать одну из взятых эхом тактик.
    EchoChoose {
        cards: Vec<EventCardId>,
    },
    /// Замысел входит в игру.
    Scheme {
        card: EventCardId,
    },
    /// Выбрать соперника, который потеряет жетон ресурса.
    ShakedownPick,
    /// Соперник `victim` выбирает, какой жетон ресурса потерять.
    Shakedown {
        victim: Seat,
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

    /// Эхо: взять ещё карты сверху колоды. Их видит только игрок; разыграть можно одну
    /// тактику, способность которой сейчас применима.
    fn echo(&mut self, ctx: &mut Ctx<'_>, count: usize) {
        let seat = self.seat;
        let player = ctx.state.player_mut(seat);
        let at = player.event_deck.len().saturating_sub(count);
        let cards = player.event_deck.split_off(at);
        self.drawn.extend(cards.iter().cloned());
        ctx.emit(EventKind::EventCardsDrawn {
            seat,
            count: u8::try_from(cards.len()).expect("few cards"),
        });
        ctx.emit_private(
            seat,
            EventKind::OwnEventCardsDrawn {
                cards: cards.clone(),
            },
        );
        let usable: Vec<EventCardId> = cards
            .into_iter()
            .filter(|card| ctx.content.event(card).kind == EventCardKind::Tactic)
            .filter(|card| !ability_options(ctx.content, ctx.state, seat, card).is_empty())
            .collect();
        self.stage = if usable.is_empty() {
            Stage::Shuffle
        } else {
            Stage::EchoChoose { cards: usable }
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
            PlacementWorld::WithOwnUnit => state
                .pieces()
                .units_in(area)
                .any(|unit| unit.owner == seat && Some(&unit.kind) == choice.beside.as_ref()),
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
        EventEffect::PlaceBastion { cost } => bastion_options(content, state, seat, *cost),
        EventEffect::OrderUpgradeDiscount => {
            let shop = ShopFrame::event(
                seat,
                card.clone(),
                bastion_discount(state, seat),
                false,
                true,
            );
            if shop.has_options(content, state) {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        EventEffect::SacrificeForUpgrade { unit } => {
            let mut seen = BTreeSet::new();
            state
                .pieces()
                .units()
                .filter(|u| u.owner == seat && &u.kind == unit)
                .filter(|u| seen.insert(u.area))
                .filter(|u| {
                    let system = state.board().area(u.area).system;
                    ShopFrame::event(seat, card.clone(), free_up_to(state, system), true, true)
                        .has_options(content, state)
                })
                .map(|u| Command::DestroyUnit { unit: u.id })
                .collect()
        }
        EventEffect::EchoDraw { .. } => {
            if state.player(seat).event_deck.is_empty() {
                Vec::new()
            } else {
                vec![Command::Execute]
            }
        }
        EventEffect::DriftShip { unit } => drift_options(content, state, seat, unit),
        EventEffect::CombatUpgradeDiscount => {
            let shop =
                ShopFrame::event(seat, card.clone(), city_discount(state, seat), true, false);
            if shop.has_options(content, state) {
                vec![Command::Execute]
            } else {
                Vec::new()
            }
        }
        EventEffect::PlaceCity { cost } => city_options(content, state, seat, *cost),
        EventEffect::DropUnit => {
            let targets: Vec<AreaId> = worlds_with(state, seat, AreaStatus::Uncontrolled).collect();
            let mut seen = BTreeSet::new();
            let mut options = Vec::new();
            for unit in state.pieces().units() {
                let on_world = state.board().area(unit.area).is_world();
                if unit.owner != seat || !on_world {
                    continue;
                }
                if !seen.insert((unit.area, unit.kind.clone(), unit.routed)) {
                    continue;
                }
                for &to in &targets {
                    options.push(Command::MoveUnit { unit: unit.id, to });
                }
            }
            options
        }
        EventEffect::Shakedown { .. } => vec![Command::Execute],
        // Замысел входит в игру у игрока.
        _ if content.event(card).kind == EventCardKind::Scheme => vec![Command::Execute],
        _ => Vec::new(),
    }
}

/// Свои или ничьи миры в нужном состоянии.
fn worlds_with(
    state: &GameState,
    seat: Seat,
    status: AreaStatus,
) -> impl Iterator<Item = AreaId> + '_ {
    state
        .board()
        .areas()
        .iter()
        .filter(|area| area.is_world())
        .map(|area| area.id)
        .filter(move |&area| state.pieces().status(area, seat) == status)
}

/// Корабль в ничью пустоту: новый из запаса или свой из другой пустоты.
fn drift_options(content: &Content, state: &GameState, seat: Seat, kind: &str) -> Vec<Command> {
    let voids: Vec<AreaId> = state
        .board()
        .areas()
        .iter()
        .filter(|area| area.is_void())
        .map(|area| area.id)
        .filter(|&area| state.pieces().status(area, seat) == AreaStatus::Uncontrolled)
        .collect();
    let mut options = Vec::new();
    if effects::figure_available(state, faction_of(content, state, seat), seat, kind) {
        options.extend(voids.iter().map(|&area| Command::PlaceUnits {
            unit: kind.to_owned(),
            area,
            count: 1,
        }));
    }
    let mut seen = BTreeSet::new();
    for unit in state.pieces().units() {
        if unit.owner != seat || unit.kind != kind || !state.board().area(unit.area).is_void() {
            continue;
        }
        if !seen.insert((unit.area, unit.routed)) {
            continue;
        }
        for &to in voids.iter().filter(|&&to| to != unit.area) {
            options.push(Command::MoveUnit { unit: unit.id, to });
        }
    }
    options
}

/// Скидка на боевое улучшение: 1 за каждый свой мир со своим городом.
fn city_discount(state: &GameState, seat: Seat) -> Pricing {
    let worlds = friendly_worlds(state, seat)
        .filter(|&area| {
            state
                .pieces()
                .structures_in(area)
                .any(|s| s.owner == seat && s.kind == StructureKind::City)
        })
        .count();
    Pricing {
        combat_discount: u8::try_from(worlds).unwrap_or(u8::MAX),
        ..Pricing::default()
    }
}

/// Город за `cost` на свой или ничей мир без построек и без своих жетонов целей.
fn city_options(content: &Content, state: &GameState, seat: Seat, cost: u8) -> Vec<Command> {
    let faction = faction_of(content, state, seat);
    let pieces = state.pieces();
    let markers_left = pieces.structures_of(seat).count() < usize::from(faction.control_markers);
    let supply_left =
        pieces.structures_on_board(StructureKind::City) < usize::from(StructureKind::City.supply());
    if !markers_left || !supply_left || state.player(seat).materiel.amount() < cost {
        return Vec::new();
    }
    let mut worlds: Vec<AreaId> = worlds_with(state, seat, AreaStatus::Friendly)
        .chain(worlds_with(state, seat, AreaStatus::Uncontrolled))
        .collect();
    worlds.sort();
    worlds
        .into_iter()
        .filter(|&area| pieces.structures_in(area).next().is_none())
        .filter(|&area| {
            !state
                .objectives
                .iter()
                .any(|objective| objective.owner == seat && objective.area == area)
        })
        .map(|area| Command::BuyStructure {
            structure: StructureKind::City,
            area,
            cache: false,
        })
        .collect()
}

/// Соперники в партии, у которых есть что отнять: хотя бы один жетон ресурса. Выбывший
/// жетоны держит, но в партии больше не участвует.
fn shakedown_victims(state: &GameState, seat: Seat) -> Vec<Seat> {
    state
        .players
        .iter()
        .filter(|player| player.seat != seat && state.round().is_active(player.seat))
        .filter(|player| {
            crate::economy::AssetKind::ALL
                .into_iter()
                .any(|kind| player.assets.count(kind) > 0)
        })
        .map(|player| player.seat)
        .collect()
}

fn asset_options(state: &GameState, seat: Seat) -> Vec<Command> {
    crate::economy::AssetKind::ALL
        .into_iter()
        .filter(|&kind| state.player(seat).assets.count(kind) > 0)
        .map(|kind| Command::ChooseAsset { kind })
        .collect()
}

/// Варианты бастиона: даром на свой мир без построек или за `cost` на свой мир без
/// бастиона сверх предела построек. Нужны свободные жетон бастиона и маркер контроля.
fn bastion_options(content: &Content, state: &GameState, seat: Seat, cost: u8) -> Vec<Command> {
    let faction = faction_of(content, state, seat);
    let pieces = state.pieces();
    let markers_left = pieces.structures_of(seat).count() < usize::from(faction.control_markers);
    let supply_left = pieces.structures_on_board(StructureKind::Bastion)
        < usize::from(StructureKind::Bastion.supply());
    if !markers_left || !supply_left {
        return Vec::new();
    }
    let materiel = state.player(seat).materiel.amount();
    friendly_worlds(state, seat)
        .filter(|&area| {
            let here: Vec<_> = pieces.structures_in(area).collect();
            here.is_empty()
                || (materiel >= cost && here.iter().all(|s| s.kind != StructureKind::Bastion))
        })
        .map(|area| Command::BuyStructure {
            structure: StructureKind::Bastion,
            area,
            cache: false,
        })
        .collect()
}

/// Скидка на улучшение приказа: 1 за каждый свой мир со своим бастионом.
fn bastion_discount(state: &GameState, seat: Seat) -> Pricing {
    let worlds = friendly_worlds(state, seat)
        .filter(|&area| {
            state
                .pieces()
                .structures_in(area)
                .any(|s| s.owner == seat && s.kind == StructureKind::Bastion)
        })
        .count();
    Pricing {
        order_discount: u8::try_from(worlds).unwrap_or(u8::MAX),
        ..Pricing::default()
    }
}

/// Бесплатное улучшение уровнем не выше числа штормов на границах системы.
fn free_up_to(state: &GameState, system: SystemId) -> Pricing {
    let pos = state.board().system(system).pos;
    let storms = Edge::ALL
        .into_iter()
        .filter(|&edge| state.board().has_storm(pos.border(edge)))
        .count();
    Pricing {
        free_up_to: Some(u8::try_from(storms).unwrap_or(u8::MAX)),
        ..Pricing::default()
    }
}

/// Разыграть способность. Возвращает следующую стадию шага, если способность на этом
/// не кончилась.
fn resolve(ctx: &mut Ctx<'_>, seat: Seat, card: &EventCardId, command: Command) -> Option<Stage> {
    ctx.emit(EventKind::EventCardResolved {
        seat,
        card: card.clone(),
    });
    let effect = ctx.content.event(card).effect.clone();
    match (effect, command) {
        (Some(EventEffect::OrderUpgradeDiscount), Command::Execute) => {
            return Some(Stage::Shop {
                card: card.clone(),
                pricing: bastion_discount(ctx.state, seat),
                combat: false,
                orders: true,
            });
        }
        (Some(EventEffect::SacrificeForUpgrade { .. }), Command::DestroyUnit { unit }) => {
            let area = ctx.state.pieces().unit(unit).expect("offered unit").area;
            let system = ctx.state.board().area(area).system;
            let pricing = free_up_to(ctx.state, system);
            effects::destroy_unit(ctx, unit, DestroyCause::EventCard);
            return Some(Stage::Shop {
                card: card.clone(),
                pricing,
                combat: true,
                orders: true,
            });
        }
        (Some(EventEffect::EchoDraw { count }), Command::Execute) => {
            return Some(Stage::Echo { count });
        }
        (Some(EventEffect::CombatUpgradeDiscount), Command::Execute) => {
            return Some(Stage::Shop {
                card: card.clone(),
                pricing: city_discount(ctx.state, seat),
                combat: true,
                orders: false,
            });
        }
        (
            Some(EventEffect::PlaceCity { cost }),
            Command::BuyStructure {
                structure, area, ..
            },
        ) => {
            effects::spend_materiel(ctx, seat, cost);
            let id = ctx.state.pieces.add_structure(seat, structure, area);
            ctx.emit(EventKind::StructurePurchased {
                seat,
                structure: id,
                kind: structure,
                area,
                materiel: cost,
                cache: false,
            });
            return None;
        }
        (Some(EventEffect::Shakedown { materiel }), Command::Execute) => {
            effects::gain_materiel(ctx, seat, materiel);
            let victims = shakedown_victims(ctx.state, seat);
            return match victims.as_slice() {
                [] => None,
                [victim] => Some(Stage::Shakedown { victim: *victim }),
                _ => Some(Stage::ShakedownPick),
            };
        }
        (_, Command::MoveUnit { unit, to }) => {
            effects::move_unit(ctx, unit, to);
            return None;
        }
        (
            Some(EventEffect::PlaceBastion { cost }),
            Command::BuyStructure {
                structure, area, ..
            },
        ) => {
            let occupied = ctx.state.pieces().structures_in(area).next().is_some();
            let materiel = if occupied { cost } else { 0 };
            if materiel > 0 {
                effects::spend_materiel(ctx, seat, materiel);
            }
            let id = ctx.state.pieces.add_structure(seat, structure, area);
            ctx.emit(EventKind::StructurePurchased {
                seat,
                structure: id,
                kind: structure,
                area,
                materiel,
                cache: false,
            });
            return None;
        }
        (Some(effect), Command::Execute) if effect.scheme_window().is_some() => {
            return Some(Stage::Scheme { card: card.clone() });
        }
        (_, command) => resolve_basic(ctx, seat, card, command),
    }
    None
}

fn resolve_basic(ctx: &mut Ctx<'_>, seat: Seat, card: &EventCardId, command: Command) {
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

/// Замысел входит в игру у игрока; прежний возвращается в колоду событий.
fn enter_scheme(ctx: &mut Ctx<'_>, seat: Seat, card: EventCardId) {
    let player = ctx.state.player_mut(seat);
    if let Some(old) = player.scheme.take() {
        player.event_deck.push(old.clone());
        ctx.emit(EventKind::SchemeDiscarded { seat, card: old });
    }
    ctx.state.player_mut(seat).scheme = Some(card.clone());
    ctx.emit(EventKind::SchemeEntered { seat, card });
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
                Stage::StormReaction {
                    card,
                    storm_only,
                    storm,
                    direction,
                } => {
                    let (card, storm_only, storm, direction) =
                        (card.clone(), *storm_only, *storm, *direction);
                    self.after_storm(card, storm_only);
                    match abilities::storm_window(ctx, self.seat, storm, direction) {
                        Some(frame) => return Flow::Push(frame),
                        None => effects::move_storm(ctx, self.seat, storm, direction),
                    }
                }
                Stage::Ability { card } => {
                    if !ability_options(ctx.content, ctx.state, self.seat, card).is_empty() {
                        return Flow::Await;
                    }
                    self.stage = Stage::Shuffle;
                }
                Stage::Shop {
                    card,
                    pricing,
                    combat,
                    orders,
                } => {
                    let shop =
                        ShopFrame::event(self.seat, card.clone(), *pricing, *combat, *orders);
                    self.stage = Stage::Shuffle;
                    return Flow::Push(Frame::Shop(shop));
                }
                Stage::Echo { count } => {
                    let count = usize::from(*count);
                    self.echo(ctx, count);
                }
                Stage::EchoChoose { .. } | Stage::ShakedownPick => return Flow::Await,
                Stage::Shakedown { victim } => {
                    if asset_options(ctx.state, *victim).is_empty() {
                        self.stage = Stage::Shuffle;
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::Scheme { card } => {
                    let card = card.clone();
                    self.drawn.retain(|c| c != &card);
                    enter_scheme(ctx, self.seat, card);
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
            Stage::EchoChoose { cards } => (
                DecisionKind::ChooseEventCard {
                    drawn: u8::try_from(cards.len()).expect("few cards"),
                },
                cards
                    .iter()
                    .map(|card| Command::ChooseEventCard { card: card.clone() })
                    .collect(),
            ),
            Stage::ShakedownPick => (
                DecisionKind::ChoosePlayer,
                shakedown_victims(state, self.seat)
                    .into_iter()
                    .map(|seat| Command::ChoosePlayer { seat })
                    .collect(),
            ),
            Stage::Shakedown { victim } => {
                return vec![DecisionRequest {
                    seat: *victim,
                    kind: DecisionKind::LoseAsset { by: self.seat },
                    options: asset_options(state, *victim),
                }];
            }
            Stage::Draw
            | Stage::StormReaction { .. }
            | Stage::Shop { .. }
            | Stage::Echo { .. }
            | Stage::Scheme { .. }
            | Stage::Shuffle
            | Stage::Finished => return Vec::new(),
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
                self.stage = Stage::StormReaction {
                    card: card.clone(),
                    storm_only: *storm_only,
                    storm,
                    direction,
                };
            }
            (Stage::Ability { card }, command) => {
                let card = card.clone();
                self.stage = Stage::Shuffle;
                if command != Command::Done
                    && let Some(next) = resolve(ctx, seat, &card, command)
                {
                    self.stage = next;
                }
            }
            (Stage::EchoChoose { .. }, Command::ChooseEventCard { card }) => {
                ctx.emit(EventKind::EventCardChosen {
                    seat,
                    card: card.clone(),
                });
                self.stage = Stage::Ability { card };
            }
            (Stage::ShakedownPick, Command::ChoosePlayer { seat: victim }) => {
                self.stage = Stage::Shakedown { victim };
            }
            (Stage::Shakedown { victim }, Command::ChooseAsset { kind }) => {
                let victim = *victim;
                effects::lose_asset(ctx, victim, kind);
                self.stage = Stage::Shuffle;
            }
            (_, command) => unreachable!("event step got {command:?}"),
        }
    }
}
