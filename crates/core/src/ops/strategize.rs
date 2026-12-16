//! Приказ стратегии и лавка улучшений.
//!
//! По правилам игрок с отрядом или постройкой в активной системе может купить до одного
//! боевого улучшения и до одного улучшения приказа, после чего жетон уходит на колоду
//! событий (это делает `ops::order`). Тайник и кузня здесь не действуют.
//!
//! Боевое улучшение приходит двумя копиями и заменяет обе копии любой одной карты боевой
//! колоды; колода остаётся из десяти карт и тасуется. Вынутая карта возвращается в лавку;
//! вынутую базовую карту можно вернуть за ноль. Покупка открыта всем.
//!
//! Та же лавка служит картам событий: одна покупает улучшение приказа со скидкой, другая
//! даёт любое улучшение бесплатно с пределом уровня ([`Pricing`]).

use serde::{Deserialize, Serialize};

use crate::board::SystemId;
use crate::combat::CombatCardId;
use crate::content::{Content, EventCardId, OrderUpgradeId};
use crate::decision::{Command, DecisionKind, DecisionRequest, Unavailable, UpgradeOffer};
use crate::effects;
use crate::engine::frame::{Ctx, Flow, FrameResult, Step, faction_of};
use crate::event::EventKind;
use crate::player::Seat;
use crate::state::GameState;

/// Может ли игрок покупать улучшения этим приказом.
pub(crate) fn may_purchase_upgrades(state: &GameState, seat: Seat, system: SystemId) -> bool {
    state.is_present_in_system(seat, system)
        || crate::modifiers::allows(state, seat, crate::modifiers::Rule::StrategizeAbsent)
}

/// Лавка одного рода: предложение и команды покупки (пусто, если купить нельзя).
pub(crate) type Market = Vec<(UpgradeOffer, Vec<Command>)>;

/// Как лавка считает цену и доступность.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pricing {
    /// Скидка к цене улучшений приказов.
    pub order_discount: u8,
    /// Скидка к цене боевых улучшений.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub combat_discount: u8,
    /// Улучшение даётся бесплатно, а его уровень ограничен этим числом вместо уровня
    /// командования.
    pub free_up_to: Option<u8>,
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

impl Pricing {
    fn cost(self, price: u8, discount: u8) -> u8 {
        if self.free_up_to.is_some() {
            0
        } else {
            price.saturating_sub(discount)
        }
    }

    fn level_ok(self, state: &GameState, seat: Seat, level: u8) -> bool {
        match self.free_up_to {
            Some(limit) => level <= limit,
            None => level <= state.pieces().command_level(seat),
        }
    }
}

fn unavailable(
    state: &GameState,
    seat: Seat,
    pricing: Pricing,
    owned: bool,
    level: u8,
    cost: u8,
) -> Option<Unavailable> {
    if owned {
        Some(Unavailable::Owned)
    } else if !pricing.level_ok(state, seat, level) {
        Some(Unavailable::CommandLevel)
    } else if cost > state.player(seat).materiel.amount() {
        Some(Unavailable::Materiel)
    } else {
        None
    }
}

/// Боевые карты фракции в лавке: каждая с ценой и покупками (какую карту колоды она
/// заменит). Карты, уже лежащие в колоде, отмечены как имеющиеся.
pub(crate) fn combat_market(
    content: &Content,
    state: &GameState,
    seat: Seat,
    pricing: Pricing,
) -> Market {
    let faction = faction_of(content, state, seat);
    let player = state.player(seat);
    content
        .combat_cards()
        .of_faction(&faction.id)
        .map(|card| {
            let cost = pricing.cost(card.price(), pricing.combat_discount);
            let level = card.command_level();
            let owned = player.deck_cards.contains(&card.id);
            let reason = unavailable(state, seat, pricing, owned, level, cost);
            let options = if reason.is_none() {
                player
                    .deck_cards
                    .iter()
                    .map(|replace| Command::BuyCombatUpgrade {
                        card: card.id.clone(),
                        replace: replace.clone(),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            (
                UpgradeOffer {
                    id: card.id.0.clone(),
                    level,
                    cost,
                    unavailable: reason,
                },
                options,
            )
        })
        .collect()
}

/// Улучшения приказов фракции в лавке.
pub(crate) fn order_market(
    content: &Content,
    state: &GameState,
    seat: Seat,
    pricing: Pricing,
) -> Market {
    let faction = faction_of(content, state, seat);
    let player = state.player(seat);
    content
        .order_upgrades()
        .of_faction(&faction.id)
        .map(|upgrade| {
            let cost = pricing.cost(upgrade.cost, pricing.order_discount);
            let owned = player.order_upgrades.contains(&upgrade.id);
            let reason = unavailable(state, seat, pricing, owned, upgrade.level, cost);
            let options = if reason.is_none() {
                vec![Command::BuyOrderUpgrade {
                    upgrade: upgrade.id.clone(),
                }]
            } else {
                Vec::new()
            };
            (
                UpgradeOffer {
                    id: upgrade.id.0.clone(),
                    level: upgrade.level,
                    cost,
                    unavailable: reason,
                },
                options,
            )
        })
        .collect()
}

/// Заменить в боевой колоде обе копии `replace` обеими копиями `card` и перетасовать
/// колоду. Вне боя все карты лежат в колоде.
pub(crate) fn buy_combat(
    ctx: &mut Ctx<'_>,
    seat: Seat,
    card: &CombatCardId,
    replace: &CombatCardId,
    cost: u8,
) {
    if cost > 0 {
        effects::spend_materiel(ctx, seat, cost);
    }
    let copies = ctx
        .content
        .combat_cards()
        .expand(std::slice::from_ref(card));
    let player = ctx.state.player_mut(seat);
    let slot = player
        .deck_cards
        .iter()
        .position(|c| c == replace)
        .expect("option names a card in the deck");
    player.deck_cards[slot] = card.clone();
    player.combat_deck.retain(|c| c != replace);
    player.combat_deck.extend(copies);
    let mut deck = std::mem::take(&mut player.combat_deck);
    ctx.state.rng.shuffle(&mut deck);
    ctx.state.player_mut(seat).combat_deck = deck;
    ctx.emit(EventKind::CombatUpgradePurchased {
        seat,
        card: card.clone(),
        replaced: replace.clone(),
        materiel: cost,
    });
    ctx.emit(EventKind::CombatDeckShuffled { seat });
}

/// Купить улучшение приказа. Его можно применить уже в этом раунде.
pub(crate) fn buy_order(ctx: &mut Ctx<'_>, seat: Seat, upgrade: &OrderUpgradeId, cost: u8) {
    if cost > 0 {
        effects::spend_materiel(ctx, seat, cost);
    }
    ctx.state
        .player_mut(seat)
        .order_upgrades
        .push(upgrade.clone());
    ctx.emit(EventKind::OrderUpgradePurchased {
        seat,
        upgrade: upgrade.clone(),
        materiel: cost,
    });
}

/// Шаг лавки улучшений.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ShopFrame {
    seat: Seat,
    /// Система приказа стратегии.
    system: Option<SystemId>,
    /// Карта события, которая открыла лавку.
    card: Option<EventCardId>,
    pricing: Pricing,
    /// Можно ли ещё купить боевое улучшение и улучшение приказа.
    combat_open: bool,
    orders_open: bool,
    /// Покупка одного улучшения любого рода закрывает лавку (карты событий).
    single: bool,
    done: bool,
}

impl ShopFrame {
    /// Лавка приказа стратегии: до одного улучшения каждого рода.
    pub fn strategize(seat: Seat, system: SystemId) -> Self {
        Self {
            seat,
            system: Some(system),
            card: None,
            pricing: Pricing::default(),
            combat_open: true,
            orders_open: true,
            single: false,
            done: false,
        }
    }

    /// Лавка карты события: одно улучшение из открытых родов.
    pub fn event(
        seat: Seat,
        card: EventCardId,
        pricing: Pricing,
        combat_open: bool,
        orders_open: bool,
    ) -> Self {
        Self {
            seat,
            system: None,
            card: Some(card),
            pricing,
            combat_open,
            orders_open,
            single: true,
            done: false,
        }
    }

    fn markets(&self, content: &Content, state: &GameState) -> (Market, Market) {
        let close = |open: bool, mut market: Market| {
            if !open {
                for (offer, options) in &mut market {
                    if offer.unavailable.is_none() {
                        offer.unavailable = Some(Unavailable::Purchased);
                    }
                    options.clear();
                }
            }
            market
        };
        (
            close(
                self.combat_open,
                combat_market(content, state, self.seat, self.pricing),
            ),
            close(
                self.orders_open,
                order_market(content, state, self.seat, self.pricing),
            ),
        )
    }

    /// Есть ли что купить.
    pub fn has_options(&self, content: &Content, state: &GameState) -> bool {
        let (combat, orders) = self.markets(content, state);
        combat
            .iter()
            .chain(orders.iter())
            .any(|(_, options)| !options.is_empty())
    }
}

impl Step for ShopFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        if self.done || !self.has_options(ctx.content, ctx.state) {
            return Flow::Done(FrameResult::Finished);
        }
        Flow::Await
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        let (combat, orders) = self.markets(content, state);
        let mut options: Vec<Command> = combat
            .iter()
            .chain(orders.iter())
            .flat_map(|(_, options)| options.iter().cloned())
            .collect();
        options.push(Command::Done);
        vec![DecisionRequest {
            seat: self.seat,
            kind: DecisionKind::BuyUpgrades {
                system: self.system,
                card: self.card.clone(),
                combat: combat.into_iter().map(|(offer, _)| offer).collect(),
                orders: orders.into_iter().map(|(offer, _)| offer).collect(),
            },
            options,
        }]
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match command {
            Command::BuyCombatUpgrade { card, replace } => {
                let price = ctx.content.combat_card(&card).price();
                let cost = self.pricing.cost(price, self.pricing.combat_discount);
                buy_combat(ctx, seat, &card, &replace, cost);
                self.combat_open = false;
            }
            Command::BuyOrderUpgrade { upgrade } => {
                let price = ctx.content.order_upgrade(&upgrade).cost;
                let cost = self.pricing.cost(price, self.pricing.order_discount);
                buy_order(ctx, seat, &upgrade, cost);
                self.orders_open = false;
            }
            Command::Done => self.done = true,
            other => unreachable!("upgrade shop got {other:?}"),
        }
        if self.single {
            self.done = true;
        }
    }
}
