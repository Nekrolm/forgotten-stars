//! Партия глазами одного игрока: всё открытое и ничего скрытого.
//!
//! Скрыты порядок и состав колод событий (виден размер) и взятые карты событий, пока игрок
//! не показал оставленную. Скрыты лица чужих приказов и лица своих приказов, лежащих не сверху стопки (по правилам
//! их нельзя смотреть), состав чужого запаса приказов и ответы на тайные одновременные
//! выборы. Запросы решений игрок видит только свои; про остальных видно лишь, от кого
//! и какого решения ждут.
//!
//! Идущий бой открыт всем, включая не участвующих в нём игроков: кубики, жетоны,
//! подкрепления, карты на столе, суммы значков и боевой дух. Скрыты состав чужой руки
//! (виден только размер), карта, выбранная лицом вниз (видно лишь, что она выбрана; её
//! видит и соперник, если подсмотрел способностью), порядок и состав боевых колод (виден
//! размер).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, Board, Border, SystemId};
use crate::combat::{
    Combat, CombatCardId, CombatTokens, Icons, PlayedCard, ReinforcementToken, RetreatBlocked,
    Role, TotalSources, Victory,
};
use crate::content::{Content, EventCardId, OrderUpgradeId};
use crate::decision::{DecisionKind, DecisionRequest, Pending, UpgradeOffer};
use crate::dice::Face;
use crate::economy::Assets;
use crate::modifiers::Modifier;
use crate::ops::strategize::{self, Pricing};
use crate::orbital::OrbitalStrike;
use crate::orders::OrderKind;
use crate::pieces::{Structure, Unit, UnitClass};
use crate::player::Seat;
use crate::round::Phase;
use crate::state::{GameState, ObjectiveToken};
use crate::triggers::Trigger;
use crate::victory::GameResult;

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
    /// Сколько карт в колоде событий. Порядок и состав колоды скрыты.
    pub event_deck_size: u8,
    /// Сколько карт в боевой колоде. Порядок скрыт; состав колоды известен по данным
    /// фракции, но какие карты сейчас на руке в бою, видит только владелец.
    pub combat_deck_size: u8,
    /// Состав боевой колоды: все карты игрока, где бы они сейчас ни были (в колоде, на руке,
    /// на столе). Он открыт: выводится из данных фракции и покупок. Что на руке и в каком
    /// порядке лежит колода, отсюда не узнать.
    pub combat_cards: Vec<CardCount>,
    /// Своих миров сейчас.
    pub friendly_worlds: u8,
    pub eliminated: bool,
    /// Виды карт в боевой колоде: базовые и купленные улучшения, по порядку покупки.
    pub deck_cards: Vec<CombatCardId>,
    /// Купленные улучшения приказов и применены ли они в этом раунде.
    pub order_upgrades: Vec<OrderUpgradeView>,
    /// Замысел в игре у игрока.
    pub scheme: Option<EventCardId>,
    /// Лавка боевых карт фракции: цена, уровень и причина, если купить сейчас нельзя
    /// (по общим правилам стратегии, без учёта того, где лежит приказ).
    pub combat_market: Vec<UpgradeOffer>,
    /// Лавка улучшений приказов фракции.
    pub order_market: Vec<UpgradeOffer>,
}

/// Купленное улучшение приказа.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderUpgradeView {
    pub upgrade: OrderUpgradeId,
    /// Уже применено в этом раунде.
    pub used: bool,
}

/// Сколько копий карты в составе колоды.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardCount {
    pub card: CombatCardId,
    pub count: u8,
}

/// Состав боевой колоды игрока по картам, по возрастанию идентификатора.
fn combat_cards(state: &GameState, seat: Seat) -> Vec<CardCount> {
    let mut counts: BTreeMap<CombatCardId, u8> = BTreeMap::new();
    let player = state.player(seat);
    let in_combat = state
        .combat()
        .map(|combat| combat.cards_of(seat))
        .unwrap_or_default();
    for card in player.combat_deck.iter().chain(in_combat.iter()) {
        let count = counts.entry(card.clone()).or_default();
        *count = count.saturating_add(1);
    }
    counts
        .into_iter()
        .map(|(card, count)| CardCount { card, count })
        .collect()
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

/// Область глазами игрока: кто в ней присутствует и сколько отрядов смотрящего в неё
/// помещается. Клиенту не нужно самому выводить владельца или вместимость из фигур
/// и модификаторов.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaView {
    pub area: AreaId,
    /// Чьи отряды или постройки есть в области, по возрастанию места. Один владелец —
    /// область под его контролем, два — спорная, ни одного — ничья.
    pub owners: Vec<Seat>,
    /// Вместимость области для отрядов смотрящего с поправками способностей.
    pub capacity: u8,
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

/// Сторона боя глазами игрока.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatSideView {
    pub seat: Seat,
    pub dice: Vec<Face>,
    pub tokens: CombatTokens,
    pub reinforcements: Vec<ReinforcementToken>,
    pub hand_size: u8,
    /// Карты на руке: только у самого игрока.
    pub hand: Option<Vec<CombatCardId>>,
    /// Карта этого раунда выбрана и лежит лицом вниз.
    pub card_chosen: bool,
    /// Какая карта выбрана: только у самого игрока.
    pub own_chosen_card: Option<CombatCardId>,
    /// Карта этой стороны, лежащая лицом вниз, если смотрящий её подсмотрел способностью.
    pub seen_card: Option<CombatCardId>,
    pub played: Vec<PlayedCard>,
    /// Значки чужой карты, взятые способностью до конца раунда исполнения; уже входят
    /// в суммы и в `*_sources.cards`.
    pub borrowed: Icons,
    pub offence: u8,
    pub defence: u8,
    pub morale: u8,
    /// Из чего сложены атака, защита и боевой дух: для расшифровки по наведению.
    pub offence_sources: TotalSources,
    pub defence_sources: TotalSources,
    pub morale_sources: TotalSources,
    /// Куда отступили бы отряды стороны, если бы отступали сейчас. Пусто, если у стороны
    /// нет фигур в области боя.
    pub retreat: Option<RetreatView>,
}

/// Куда сторона могла бы отступить сейчас: области или причина, почему некуда.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetreatView {
    /// Области, куда можно отступить, по возрастанию.
    pub to: Vec<AreaId>,
    /// Почему отступить нельзя, когда `to` пуст.
    pub blocked: Option<RetreatBlocked>,
}

impl RetreatView {
    fn new(state: &GameState, combat: &Combat, role: Role) -> Option<Self> {
        let seat = combat.seat(role);
        let class = if combat.on_world {
            UnitClass::Ground
        } else {
            UnitClass::Ship
        };
        let present = state
            .pieces()
            .units_in(combat.area)
            .any(|unit| unit.owner == seat && unit.class == class);
        if !present {
            return None;
        }
        let origins = combat.origin_areas();
        let to =
            crate::combat::retreat_destinations(state, seat, role, combat.area, class, &origins);
        let blocked = to
            .is_empty()
            .then(|| crate::combat::blocked_reason(role, &origins));
        Some(Self { to, blocked })
    }
}

/// Идущий бой глазами игрока.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatView {
    pub area: AreaId,
    pub on_world: bool,
    /// Номер раунда исполнения; ноль во время подготовки.
    pub round: u8,
    pub attacker: CombatSideView,
    pub defender: CombatSideView,
    /// Победитель и как он определён, когда бой решён.
    pub outcome: Option<(Seat, Victory)>,
}

impl CombatView {
    fn new(content: &Content, state: &GameState, combat: &Combat, viewer: Seat) -> Self {
        let side = |role: Role| {
            let side = combat.side(role);
            let own = side.seat == viewer;
            let chosen = combat
                .card_choice
                .as_ref()
                .and_then(|choice| choice.answer_of(side.seat));
            CombatSideView {
                seat: side.seat,
                dice: side.dice.dice().to_vec(),
                tokens: side.tokens,
                reinforcements: side.reinforcements.clone(),
                hand_size: u8::try_from(side.hand.len()).unwrap_or(u8::MAX),
                hand: own.then(|| side.hand.clone()),
                card_chosen: chosen.is_some() || side.face_down.is_some(),
                own_chosen_card: own
                    .then(|| chosen.or(side.face_down.as_ref()).cloned())
                    .flatten(),
                // Подсмотреть может только соперник этой стороны в бою.
                seen_card: (side.face_down_seen && combat.role_of(viewer) == Some(role.opponent()))
                    .then(|| side.face_down.clone())
                    .flatten(),
                played: side.played.clone(),
                borrowed: side.borrowed,
                offence: side.total(Face::Offence),
                defence: side.total(Face::Defence),
                morale: crate::combat::morale(content, state, combat, role),
                offence_sources: crate::combat::sources(
                    content,
                    state,
                    combat,
                    role,
                    Face::Offence,
                ),
                defence_sources: crate::combat::sources(
                    content,
                    state,
                    combat,
                    role,
                    Face::Defence,
                ),
                morale_sources: crate::combat::sources(content, state, combat, role, Face::Morale),
                retreat: RetreatView::new(state, combat, role),
            }
        };
        Self {
            area: combat.area,
            on_world: combat.on_world,
            round: combat.round,
            attacker: side(Role::Attacker),
            defender: side(Role::Defender),
            outcome: combat.outcome,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameView {
    pub viewer: Seat,
    pub round: u8,
    pub phase: Phase,
    pub first_player: Seat,
    /// Порядок хода в этом раунде: от первого игрока по часовой стрелке, без выбывших.
    pub turn_order: Vec<Seat>,
    pub finished: bool,
    /// Итог партии, когда она окончена.
    pub result: Option<GameResult>,
    pub board: Board,
    /// Все области поля по порядку номеров.
    pub areas: Vec<AreaView>,
    /// Штормы, уже передвинутые в этой фазе обновления.
    pub moved_storms: Vec<Border>,
    pub units: Vec<Unit>,
    pub structures: Vec<Structure>,
    pub objectives: Vec<ObjectiveToken>,
    pub players: Vec<PlayerView>,
    pub order_stacks: Vec<StackView>,
    pub active_order: Option<ActiveOrderView>,
    pub modifiers: Vec<Modifier>,
    /// Действующие триггеры. Их ставят открытые карты, поэтому они видны всем.
    pub triggers: Vec<Trigger>,
    pub waiting_for: Vec<WaitingView>,
    /// Идущий бой, если он есть.
    pub combat: Option<CombatView>,
    /// Идущий орбитальный удар. Он целиком открыт.
    pub orbital_strike: Option<OrbitalStrike>,
    /// Запрос решения к этому игроку, если он есть.
    pub decision: Option<DecisionRequest>,
    /// Идущая подготовка партии по полной процедуре: руки игроков, предел поля, чей ход.
    pub setup: Option<crate::flow::SetupView>,
}

impl GameView {
    pub(crate) fn new(
        content: &Content,
        state: &GameState,
        pending: &Pending,
        viewer: Seat,
    ) -> Self {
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
                event_deck_size: u8::try_from(player.event_deck_size()).unwrap_or(u8::MAX),
                combat_deck_size: u8::try_from(player.combat_deck_size()).unwrap_or(u8::MAX),
                combat_cards: combat_cards(state, player.seat),
                friendly_worlds: crate::victory::friendly_worlds(state, player.seat),
                eliminated: !state.round().is_active(player.seat),
                deck_cards: player.deck_cards.clone(),
                order_upgrades: player
                    .order_upgrades
                    .iter()
                    .map(|upgrade| OrderUpgradeView {
                        upgrade: upgrade.clone(),
                        used: player.used_upgrades.contains(upgrade),
                    })
                    .collect(),
                scheme: player.scheme.clone(),
                combat_market: strategize::combat_market(
                    content,
                    state,
                    player.seat,
                    Pricing::default(),
                )
                .into_iter()
                .map(|(offer, _)| offer)
                .collect(),
                order_market: strategize::order_market(
                    content,
                    state,
                    player.seat,
                    Pricing::default(),
                )
                .into_iter()
                .map(|(offer, _)| offer)
                .collect(),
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
            turn_order: state.turn_order(),
            finished: state.is_finished(),
            result: state.result().cloned(),
            board: state.board().clone(),
            areas: state
                .board()
                .areas()
                .iter()
                .map(|area| AreaView {
                    area: area.id,
                    owners: state.pieces().owners(area.id).into_iter().collect(),
                    capacity: crate::modifiers::unit_capacity(state, viewer, area.id),
                })
                .collect(),
            moved_storms: state.moved_storms().iter().copied().collect(),
            units: state.pieces().units().cloned().collect(),
            structures: state.pieces().structures().cloned().collect(),
            objectives: state.objectives().to_vec(),
            players,
            order_stacks,
            active_order: state
                .active_order()
                .map(|(seat, system, kind)| ActiveOrderView { seat, system, kind }),
            modifiers: state.modifiers().iter().cloned().collect(),
            triggers: state.triggers.iter().cloned().collect(),
            waiting_for: pending
                .requests()
                .iter()
                .map(|request| WaitingView {
                    seat: request.seat,
                    kind: request.kind.clone(),
                })
                .collect(),
            combat: state
                .combat()
                .map(|combat| CombatView::new(content, state, combat, viewer)),
            orbital_strike: state.orbital_strike().cloned(),
            decision: pending.for_seat(viewer).cloned(),
            setup: state.stack.iter().find_map(|frame| match frame {
                crate::engine::frame::Frame::Setup(setup) => Some(setup.view(state, content)),
                _ => None,
            }),
        }
    }
}
