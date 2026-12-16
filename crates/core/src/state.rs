//! Полное состояние партии. Клиенту оно не отдаётся: для него есть [`crate::view`].

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, Board, Border, SystemId};
use crate::combat::{Combat, CombatCardId, CombatSetup};
use crate::content::{EventCardId, OrderUpgradeId};
#[cfg(test)]
use crate::dice::Face;
use crate::economy::{Assets, Materiel};
use crate::engine::frame::Frame;
use crate::modifiers::Modifiers;
use crate::orbital::OrbitalStrike;
use crate::orders::{OrderKind, OrderStacks};
use crate::pieces::Pieces;
use crate::player::Seat;
use crate::rng::Rng;
use crate::round::{Phase, RoundTrack};
use crate::triggers::{Reaction, Triggers};
use crate::victory::GameResult;

/// Запасы и жетоны одного игрока.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerState {
    pub seat: Seat,
    pub faction: String,
    pub materiel: Materiel,
    pub assets: Assets,
    /// Жетоны приказов в запасе игрока по видам.
    pub orders_in_hand: BTreeMap<OrderKind, u8>,
    /// Жетоны приказов на колоде событий игрока, в порядке укладки. Они уже раскрыты.
    pub event_deck_orders: Vec<OrderKind>,
    /// Сколько своих целей игрок собрал.
    pub objectives_collected: u8,
    /// Колода карт событий: последняя карта сверху. Порядок скрыт от всех, в вид партии
    /// попадает только размер. Карты, взятые в фазе обновления, лежат в шаге розыгрыша.
    pub(crate) event_deck: Vec<EventCardId>,
    /// Боевая колода: последняя карта сверху. Порядок и состав скрыты от всех, в вид партии
    /// попадает только размер. Карты, взятые в бой, лежат в `GameState::combat`.
    pub(crate) combat_deck: Vec<CombatCardId>,
    /// Состав боевой колоды по видам: базовые карты и купленные улучшения, по одному на вид
    /// в порядке покупки. Состав открыт всем; каждой карты в колоде по две копии.
    #[serde(default)]
    pub deck_cards: Vec<CombatCardId>,
    /// Купленные улучшения приказов в порядке покупки. Открыты всем.
    #[serde(default)]
    pub order_upgrades: Vec<OrderUpgradeId>,
    /// Улучшения приказов, уже применённые в этом раунде. Снова доступны после фазы
    /// обновления.
    #[serde(default)]
    pub used_upgrades: Vec<OrderUpgradeId>,
    /// Замысел в игре у игрока: открытая карта события. Не больше одного.
    #[serde(default)]
    pub scheme: Option<EventCardId>,
}

impl PlayerState {
    /// Сколько карт в боевой колоде.
    pub fn combat_deck_size(&self) -> usize {
        self.combat_deck.len()
    }

    /// Есть ли у игрока улучшение приказа и не применено ли оно в этом раунде.
    pub fn upgrade_ready(&self, upgrade: &OrderUpgradeId) -> bool {
        self.order_upgrades.contains(upgrade) && !self.used_upgrades.contains(upgrade)
    }

    /// Сколько карт в колоде событий.
    pub fn event_deck_size(&self) -> usize {
        self.event_deck.len()
    }
}

/// Жетон цели на поле. Собрать его может только фракция-владелец.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveToken {
    pub owner: Seat,
    pub area: AreaId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    pub(crate) players: Vec<PlayerState>,
    pub(crate) round: RoundTrack,
    pub(crate) phase: Phase,
    pub(crate) board: Board,
    pub(crate) pieces: Pieces,
    pub(crate) orders: OrderStacks,
    pub(crate) objectives: Vec<ObjectiveToken>,
    pub(crate) modifiers: Modifiers,
    pub(crate) triggers: Triggers,
    /// Реакции на события, которые ещё не разыграны. Разыгрываются раньше текущего шага.
    pub(crate) reactions: VecDeque<Reaction>,
    /// Стек шагов розыгрыша. Верхний шаг либо ждёт решения, либо продолжается сам.
    pub(crate) stack: Vec<Frame>,
    /// Раскрытый приказ, который исполняется сейчас, и его система.
    pub(crate) active_order: Option<(Seat, SystemId, OrderKind)>,
    /// Идущий бой. Бой всегда один: бой, возникший во время другого, ждёт в очереди.
    pub(crate) combat: Option<Combat>,
    /// Бои в областях, ставших спорными не из-за наступления. Начинаются по очереди, когда
    /// закончится текущее действие.
    pub(crate) deferred_combats: VecDeque<CombatSetup>,
    /// Идущий орбитальный удар.
    pub(crate) orbital: Option<OrbitalStrike>,
    /// Штормы, уже передвинутые в этой фазе обновления (по их новому месту).
    pub(crate) moved_storms: BTreeSet<Border>,
    pub(crate) rng: Rng,
    /// Заранее заданные грани кубиков для тестов ядра, см. `effects::roll_dice`.
    /// В обычной сборке поля нет.
    #[cfg(test)]
    #[serde(skip)]
    pub(crate) dice_script: VecDeque<Face>,
    pub(crate) finished: bool,
    /// Итог партии, когда она окончена.
    pub(crate) result: Option<GameResult>,
}

impl GameState {
    pub fn players(&self) -> &[PlayerState] {
        &self.players
    }

    pub fn player(&self, seat: Seat) -> &PlayerState {
        &self.players[seat.index()]
    }

    pub(crate) fn player_mut(&mut self, seat: Seat) -> &mut PlayerState {
        &mut self.players[seat.index()]
    }

    pub fn round(&self) -> &RoundTrack {
        &self.round
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn pieces(&self) -> &Pieces {
        &self.pieces
    }

    pub fn orders(&self) -> &OrderStacks {
        &self.orders
    }

    pub fn objectives(&self) -> &[ObjectiveToken] {
        &self.objectives
    }

    pub fn modifiers(&self) -> &Modifiers {
        &self.modifiers
    }

    pub fn active_order(&self) -> Option<(Seat, SystemId, OrderKind)> {
        self.active_order
    }

    pub fn combat(&self) -> Option<&Combat> {
        self.combat.as_ref()
    }

    pub fn orbital_strike(&self) -> Option<&OrbitalStrike> {
        self.orbital.as_ref()
    }

    pub fn deferred_combats(&self) -> impl Iterator<Item = &CombatSetup> {
        self.deferred_combats.iter()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn result(&self) -> Option<&GameResult> {
        self.result.as_ref()
    }

    pub fn moved_storms(&self) -> &BTreeSet<Border> {
        &self.moved_storms
    }

    /// Места игроков, которые ещё в партии, в порядке хода текущего раунда.
    pub fn turn_order(&self) -> Vec<Seat> {
        self.round.turn_order()
    }

    /// Есть ли у игрока отряд или постройка в системе.
    pub fn is_present_in_system(&self, seat: Seat, system: SystemId) -> bool {
        self.board
            .areas_of(system)
            .any(|area| self.pieces.is_present(seat, area.id))
    }
}
