//! События ядра. Клиент строит по ним анимации, триггеры способностей подписываются на них.
//!
//! Событие либо общее, либо личное для одного игрока. Сессия раздаёт каждому только то,
//! что ему положено видеть, см. [`Event::is_visible_to`].

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, Border, SystemId};
use crate::combat::{CombatCardId, Combatant, DamageResult, RetreatBlocked, Victory};
use crate::content::{EventCardId, OrderUpgradeId};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::orders::OrderKind;
use crate::pieces::{StructureId, StructureKind, UnitId};
use crate::player::Seat;
use crate::round::Phase;
use crate::storm::Direction;
use crate::system::Side;
use crate::victory::GameResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "to", content = "seat", rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Private(Seat),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub visibility: Visibility,
    #[serde(flatten)]
    pub kind: EventKind,
}

impl Event {
    pub fn is_visible_to(&self, seat: Seat) -> bool {
        match self.visibility {
            Visibility::Public => true,
            Visibility::Private(owner) => owner == seat,
        }
    }
}

/// Отобрать события, которые видит игрок.
pub fn visible_to(events: &[Event], seat: Seat) -> Vec<Event> {
    events
        .iter()
        .filter(|event| event.is_visible_to(seat))
        .cloned()
        .collect()
}

/// Почему отряд или постройка уничтожены.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DestroyCause {
    /// Сверх вместимости области после приказа или отступления.
    Capacity,
    /// Урон в бою.
    Combat,
    /// Проигравшим в бою отрядам некуда отступить.
    NoRetreat,
    /// Урон от орбитального удара.
    OrbitalStrike,
    /// Захваченную постройку нечем отметить: у победителя кончились маркеры контроля.
    NoControlMarker,
    /// Способность боевой карты.
    CombatCard,
    /// Способность карты события.
    EventCard,
    /// Улучшение приказа.
    OrderUpgrade,
}

/// Откуда взялся бесплатный отряд.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", content = "id", rename_all = "snake_case")]
pub enum PlacementSource {
    /// Способность карты события.
    EventCard(EventCardId),
    /// Способность фракции.
    Faction(String),
    /// Способность боевой карты.
    CombatCard(CombatCardId),
    /// Улучшение приказа.
    OrderUpgrade(OrderUpgradeId),
    /// Стартовые силы при подготовке партии.
    Setup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EventKind {
    GameStarted {
        first_player: Seat,
    },
    /// Подготовка: игрок получил системы для выкладки — домашнюю и две случайные нейтральные.
    SystemsDealt {
        seat: Seat,
        tiles: Vec<String>,
    },
    /// Подготовка: игрок выложил систему стороной `side` вверх с поворотом `rotation`
    /// (четверти оборота по часовой стрелке) в клетку `x`, `y`.
    SystemPlaced {
        seat: Seat,
        system: SystemId,
        tile: String,
        side: Side,
        rotation: u8,
        x: u8,
        y: u8,
    },
    /// Подготовка: постройка из стартовых сил поставлена на мир. Отряды стартовых сил
    /// приходят событием `UnitPlaced` с источником `setup`.
    StructurePlaced {
        seat: Seat,
        structure: StructureId,
        kind: StructureKind,
        area: AreaId,
    },
    /// Подготовка: игрок `seat` положил жетон цели фракции `owner` на мир.
    ObjectivePlaced {
        seat: Seat,
        owner: Seat,
        area: AreaId,
    },
    /// Подготовка: стартовые силы, которым на последней системе игрока не нашлось места,
    /// вернулись в запас.
    ForcesReturned {
        seat: Seat,
        units: Vec<String>,
        structures: Vec<StructureKind>,
    },
    /// Подготовка: чужие жетоны целей, которые некуда было положить, ушли из партии.
    ObjectivesReturned {
        seat: Seat,
        owner: Seat,
        count: u8,
    },
    /// Подготовка: игрок положил шторм на сторону системы.
    StormPlaced {
        seat: Seat,
        border: Border,
    },
    /// Подготовка закончена, начинается первый раунд.
    SetupFinished,
    RoundStarted {
        round: u8,
    },
    PhaseStarted {
        phase: Phase,
    },
    /// Игрок положил приказ лицом вниз. Вид приказа скрыт.
    OrderPlaced {
        seat: Seat,
        system: SystemId,
    },
    /// Личное событие для того, кто положил приказ: какой это приказ.
    OwnOrderPlaced {
        system: SystemId,
        kind: OrderKind,
    },
    /// У игрока нет приказа сверху ни одной стопки, его ход пропущен.
    TurnSkipped {
        seat: Seat,
    },
    OrderRevealed {
        seat: Seat,
        system: SystemId,
        kind: OrderKind,
    },
    /// Приказ не исполнен, жетон лёг на колоду событий.
    OrderDeferred {
        seat: Seat,
        system: SystemId,
        kind: OrderKind,
    },
    /// Игрок начал исполнение приказа заново: перемещения и покупки этого приказа
    /// отменены. Событие сессии, а не правил (см. [`crate::session::Session::restart_order`]).
    OrderRestarted {
        seat: Seat,
        system: SystemId,
    },
    OrderResolved {
        seat: Seat,
        system: SystemId,
        kind: OrderKind,
        /// Жетон лёг на колоду событий, а не вернулся в запас.
        to_event_deck: bool,
    },
    UnitPurchased {
        seat: Seat,
        unit: UnitId,
        kind: String,
        area: AreaId,
        materiel: u8,
        cache: bool,
        forge: u8,
    },
    StructurePurchased {
        seat: Seat,
        structure: StructureId,
        kind: StructureKind,
        area: AreaId,
        materiel: u8,
        cache: bool,
    },
    /// Куплено боевое улучшение: две копии `card` заменили две копии `replaced` в боевой
    /// колоде, колода перетасована.
    CombatUpgradePurchased {
        seat: Seat,
        card: CombatCardId,
        replaced: CombatCardId,
        materiel: u8,
    },
    /// Куплено улучшение приказа.
    OrderUpgradePurchased {
        seat: Seat,
        upgrade: OrderUpgradeId,
        materiel: u8,
    },
    /// Игрок применил улучшение приказа; до конца раунда оно больше не действует.
    OrderUpgradeUsed {
        seat: Seat,
        upgrade: OrderUpgradeId,
    },
    /// Постройка заменена постройкой другого вида (улучшение приказа).
    StructureSwapped {
        seat: Seat,
        area: AreaId,
        from: StructureKind,
        to: StructureKind,
    },
    /// Жетон приказа из запаса лёг на колоду событий (улучшение приказа).
    EventTokenAdded {
        seat: Seat,
        kind: OrderKind,
    },
    /// Замысел вошёл в игру у игрока.
    SchemeEntered {
        seat: Seat,
        card: EventCardId,
    },
    /// Прежний замысел вернулся в колоду событий: его вытеснил новый.
    SchemeDiscarded {
        seat: Seat,
        card: EventCardId,
    },
    /// Игрок сбросил замысел ради эффекта.
    SchemeUsed {
        seat: Seat,
        card: EventCardId,
    },
    /// Движение шторма игроком `seat` отменено замыслом другого игрока.
    StormMoveCancelled {
        seat: Seat,
        storm: Border,
    },
    AssetGained {
        seat: Seat,
        kind: AssetKind,
    },
    /// Игрок потерял жетон ресурса по чужой способности.
    AssetLost {
        seat: Seat,
        kind: AssetKind,
    },
    /// Игрок потерял снабжение по чужой способности.
    MaterielLost {
        seat: Seat,
        amount: u8,
    },
    /// Жетон не выдан: у игрока уже три жетона этого вида.
    AssetAtLimit {
        seat: Seat,
        kind: AssetKind,
    },
    UnitMoved {
        unit: UnitId,
        from: AreaId,
        to: AreaId,
    },
    /// В области оказались фигуры двух фракций.
    AreaContested {
        area: AreaId,
        /// Спор возник из-за наступления, а не из-за способности.
        by_advance: bool,
    },
    CombatStarted {
        area: AreaId,
        attacker: Seat,
        defender: Seat,
    },
    /// Бросок кубиков в бою или при орбитальном ударе: выпавшие грани по порядку.
    DiceRolled {
        seat: Seat,
        faces: Vec<Face>,
    },
    /// Игрок ввёл в бой жетоны подкрепления.
    ReinforcementsCommitted {
        seat: Seat,
        count: u8,
    },
    /// Игрок взял боевые карты в руку. Какие, видит только он.
    CombatCardsDrawn {
        seat: Seat,
        count: u8,
    },
    /// Личное событие: взятые боевые карты.
    OwnCombatCardsDrawn {
        cards: Vec<CombatCardId>,
    },
    ExecutionRoundStarted {
        round: u8,
    },
    /// Игрок положил боевую карту лицом вниз. Какую, видит только он.
    CombatCardChosen {
        seat: Seat,
    },
    /// Личное событие для того, кто выбрал карту.
    OwnCombatCardChosen {
        card: CombatCardId,
    },
    CombatCardRevealed {
        seat: Seat,
        card: CombatCardId,
    },
    CombatTokenGained {
        seat: Seat,
        face: Face,
        /// Жетон получен повтором чужого получения: такие триггеров не вызывают.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        mirrored: bool,
    },
    /// Игрок выложил карту с руки на стол ради значков: её способности не действуют.
    CombatCardPlayedForIcons {
        seat: Seat,
        card: CombatCardId,
    },
    /// Игрок сбросил верхнюю карту своей боевой колоды; её значки до конца раунда
    /// исполнения получил `to`.
    CombatIconsBorrowed {
        seat: Seat,
        card: CombatCardId,
        to: Seat,
    },
    /// В бой поставлен бесплатный жетон подкрепления из общего запаса.
    ReinforcementPlaced {
        seat: Seat,
        area: AreaId,
    },
    /// Личное событие для того, кто подсмотрел: карта соперника, лежащая лицом вниз.
    FaceDownCardSeen {
        seat: Seat,
        card: CombatCardId,
    },
    /// Розыгрыш карты дошёл до способности отряда: `active`, если нужный отряд в бою есть.
    CardUnitAbility {
        seat: Seat,
        card: CombatCardId,
        active: bool,
    },
    /// Открытая карта сброшена со стола и замешана в боевую колоду владельца.
    CombatCardDiscarded {
        seat: Seat,
        card: CombatCardId,
    },
    /// Шаг урона этого раунда исполнения повторяется (способность карты).
    DamageStepRepeated {
        round: u8,
    },
    /// Игрок отказался от необязательной способности карты.
    CardAbilityDeclined {
        seat: Seat,
        card: CombatCardId,
    },
    /// Игрок получил кубик: с заданной гранью или брошенный (`rolled`).
    DieGained {
        seat: Seat,
        face: Face,
        rolled: bool,
    },
    /// Игрок потратил (`spent`) или потерял кубики с гранью.
    DiceLost {
        seat: Seat,
        face: Face,
        count: u8,
        spent: bool,
    },
    /// Кубик переброшен.
    DieRerolled {
        seat: Seat,
        from: Face,
        to: Face,
    },
    /// Кубик перевёрнут на другую грань.
    DieConverted {
        seat: Seat,
        from: Face,
        to: Face,
    },
    /// Игрок потерял боевые жетоны.
    CombatTokensLost {
        seat: Seat,
        face: Face,
        count: u8,
    },
    /// Дрогнувший участник боя снова в строю.
    CombatantRallied {
        owner: Seat,
        target: Combatant,
        area: AreaId,
    },
    /// Жетон подкрепления уничтожен способностью и ушёл в общий запас.
    ReinforcementDestroyed {
        owner: Seat,
        token: u8,
        area: AreaId,
    },
    /// Подсчёт урона: атака соперника, своя защита и урон, который игрок получит.
    DamageAssessed {
        seat: Seat,
        offence: u8,
        defence: u8,
        damage: u8,
    },
    /// Участник боя или удара получил урон.
    DamageSuffered {
        owner: Seat,
        target: Combatant,
        damage: u8,
        result: DamageResult,
    },
    /// Отряд или жетон подкрепления в бою стал дрогнувшим.
    UnitRouted {
        owner: Seat,
        target: Combatant,
        area: AreaId,
    },
    ExecutionRoundEnded {
        round: u8,
    },
    /// Сравнение боевого духа в конце боя.
    MoraleCompared {
        attacker: u8,
        defender: u8,
    },
    /// Победитель боя определён; дальше отступление, захват и уборка.
    CombatDecided {
        area: AreaId,
        winner: Seat,
        by: Victory,
    },
    /// Отряды отступили и стали дрогнувшими.
    UnitsRetreated {
        seat: Seat,
        units: Vec<UnitId>,
        from: AreaId,
        to: AreaId,
    },
    /// Отступать некуда: отряды будут уничтожены.
    RetreatImpossible {
        seat: Seat,
        area: AreaId,
        /// Почему отступать некуда.
        reason: RetreatBlocked,
    },
    StructureCaptured {
        structure: StructureId,
        kind: StructureKind,
        area: AreaId,
        from: Seat,
        to: Seat,
    },
    StructureDestroyed {
        structure: StructureId,
        owner: Seat,
        kind: StructureKind,
        area: AreaId,
        cause: DestroyCause,
    },
    /// Карты боя вернулись в боевую колоду игрока, колода перетасована.
    CombatDeckShuffled {
        seat: Seat,
    },
    CombatEnded {
        area: AreaId,
        winner: Seat,
    },
    /// Корабли из пустоты бьют по соседнему вражескому миру.
    /// Игрок увёл все свои отряды из боя по замыслу.
    UnitsWithdrawn {
        seat: Seat,
        units: Vec<UnitId>,
        from: AreaId,
        to: AreaId,
    },
    /// Игрок переложил свой жетон приказа в стопке системы наверх или вниз.
    OrderShifted {
        seat: Seat,
        system: SystemId,
        top: bool,
    },
    /// Способность выбрала вражеский отряд, который получит урон удара первым.
    StrikeAimed {
        seat: Seat,
        unit: UnitId,
    },
    OrbitalStrikeStarted {
        seat: Seat,
        from: AreaId,
        target: AreaId,
        ships: Vec<UnitId>,
    },
    OrbitalStrikeEnded {
        seat: Seat,
        target: AreaId,
        damage: u8,
    },
    UnitDestroyed {
        unit: UnitId,
        owner: Seat,
        kind: String,
        area: AreaId,
        cause: DestroyCause,
    },
    /// Игрок применил способность фракции при господстве.
    FactionAbilityUsed {
        seat: Seat,
        faction: String,
    },
    /// Отряд заменён отрядом другого вида; новый отряд в строю.
    UnitReplaced {
        seat: Seat,
        old: UnitId,
        old_kind: String,
        unit: UnitId,
        kind: String,
        area: AreaId,
    },
    /// Бесплатный отряд поставлен способностью.
    UnitPlaced {
        seat: Seat,
        unit: UnitId,
        kind: String,
        area: AreaId,
        source: PlacementSource,
    },
    MaterielSpent {
        seat: Seat,
        amount: u8,
    },
    /// Игрок получил снабжение. `gained` меньше `amount`, если излишек сверх 14 сгорел.
    MaterielGained {
        seat: Seat,
        amount: u8,
        gained: u8,
    },
    /// Игрок забрал жетон своей цели со своего мира.
    ObjectiveCollected {
        seat: Seat,
        area: AreaId,
        total: u8,
    },
    /// Дрогнувшие отряды игрока снова в строю.
    UnitsRallied {
        seat: Seat,
        units: Vec<UnitId>,
    },
    /// Жетоны приказов вернулись с колоды событий в запас.
    OrdersReturned {
        seat: Seat,
        count: u8,
    },
    /// Игрок взял карты событий. Какие, видит только он.
    EventCardsDrawn {
        seat: Seat,
        count: u8,
    },
    /// Личное событие: взятые карты.
    OwnEventCardsDrawn {
        cards: Vec<EventCardId>,
    },
    /// Игрок оставил и показал карту события.
    EventCardChosen {
        seat: Seat,
        card: EventCardId,
    },
    /// Приказов на колоде не было: открыта верхняя карта, только ради шторма.
    EventCardRevealed {
        seat: Seat,
        card: EventCardId,
    },
    StormMoved {
        seat: Seat,
        from: Border,
        to: Border,
        direction: Direction,
    },
    /// Ни один шторм нельзя сдвинуть по указателю карты.
    StormStayed {
        seat: Seat,
        card: EventCardId,
    },
    /// Способность карты события применена; дальше идут её события.
    EventCardResolved {
        seat: Seat,
        card: EventCardId,
    },
    /// Взятые карты вернулись в колоду, колода перетасована.
    EventDeckShuffled {
        seat: Seat,
    },
    FirstPlayerPassed {
        seat: Seat,
    },
    /// У игрока не осталось своих миров: его фигуры и жетоны сняты с поля.
    PlayerEliminated {
        seat: Seat,
    },
    RoundEnded {
        round: u8,
    },
    GameEnded {
        result: GameResult,
    },
}
