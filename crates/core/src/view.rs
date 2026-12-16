//! Партия глазами одного игрока: всё открытое и ничего скрытого.
//!
//! Скрыты лица чужих приказов и лица своих приказов, лежащих не сверху стопки (по правилам
//! их нельзя смотреть), состав чужого запаса приказов и ответы на тайные одновременные
//! выборы. Запросы решений игрок видит только свои; про остальных видно лишь, от кого
//! и какого решения ждут.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::{Board, SystemId};
use crate::decision::{DecisionKind, DecisionRequest, Pending};
use crate::economy::Assets;
use crate::modifiers::Modifier;
use crate::orders::OrderKind;
use crate::pieces::{Structure, Unit};
use crate::player::Seat;
use crate::round::Phase;
use crate::state::{GameState, ObjectiveToken};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerView {
    pub seat: Seat,
    pub faction: String,
    pub materiel: u8,
    pub assets: Assets,
    /// Сколько жетонов приказов в запасе.
    pub orders_in_hand: u8,
    /// Запас приказов по видам: только у самого игрока.
    pub own_orders_in_hand: Option<BTreeMap<OrderKind, u8>>,
    pub event_deck_orders: Vec<OrderKind>,
    pub objectives_collected: u8,
    pub command_level: u8,
}

/// Жетон приказа в стопке. Вид известен, только если это свой верхний приказ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderTokenView {
    pub owner: Seat,
    pub kind: Option<OrderKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackView {
    pub system: SystemId,
    /// Снизу вверх.
    pub tokens: Vec<OrderTokenView>,
}

/// От кого и какого решения ждут.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingView {
    pub seat: Seat,
    #[serde(flatten)]
    pub kind: DecisionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveOrderView {
    pub seat: Seat,
    pub system: SystemId,
    pub kind: OrderKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameView {
    pub viewer: Seat,
    pub round: u8,
    pub phase: Phase,
    pub first_player: Seat,
    pub finished: bool,
    pub board: Board,
    pub units: Vec<Unit>,
    pub structures: Vec<Structure>,
    pub objectives: Vec<ObjectiveToken>,
    pub players: Vec<PlayerView>,
    pub order_stacks: Vec<StackView>,
    pub active_order: Option<ActiveOrderView>,
    pub modifiers: Vec<Modifier>,
    pub waiting_for: Vec<WaitingView>,
    /// Запрос решения к этому игроку, если он есть.
    pub decision: Option<DecisionRequest>,
}

impl GameView {
    pub(crate) fn new(state: &GameState, pending: &Pending, viewer: Seat) -> Self {
        let players = state
            .players()
            .iter()
            .map(|player| PlayerView {
                seat: player.seat,
                faction: player.faction.clone(),
                materiel: player.materiel.amount(),
                assets: player.assets,
                orders_in_hand: player.orders_in_hand.values().sum(),
                own_orders_in_hand: (player.seat == viewer).then(|| player.orders_in_hand.clone()),
                event_deck_orders: player.event_deck_orders.clone(),
                objectives_collected: player.objectives_collected,
                command_level: state.pieces().command_level(player.seat),
            })
            .collect();
        let order_stacks = state
            .orders()
            .iter()
            .map(|(system, stack)| StackView {
                system,
                tokens: stack
                    .iter()
                    .enumerate()
                    .map(|(index, token)| {
                        let on_top = index + 1 == stack.len();
                        OrderTokenView {
                            owner: token.owner,
                            kind: (on_top && token.owner == viewer).then_some(token.kind),
                        }
                    })
                    .collect(),
            })
            .collect();
        Self {
            viewer,
            round: state.round().round(),
            phase: state.phase(),
            first_player: state.round().first_player(),
            finished: state.is_finished(),
            board: state.board().clone(),
            units: state.pieces().units().cloned().collect(),
            structures: state.pieces().structures().cloned().collect(),
            objectives: state.objectives().to_vec(),
            players,
            order_stacks,
            active_order: state
                .active_order()
                .map(|(seat, system, kind)| ActiveOrderView { seat, system, kind }),
            modifiers: state.modifiers().iter().cloned().collect(),
            waiting_for: pending
                .requests()
                .iter()
                .map(|request| WaitingView {
                    seat: request.seat,
                    kind: request.kind.clone(),
                })
                .collect(),
            decision: pending.for_seat(viewer).cloned(),
        }
    }
}
