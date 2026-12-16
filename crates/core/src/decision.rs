//! Команды игроков и запросы решений.
//!
//! Ядро само перечисляет все допустимые команды в запросе решения. Клиент подсвечивает
//! только их, бот выбирает из них, а проверка команды сводится к поиску в этом списке.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, Border, SystemId};
use crate::combat::{CombatCardId, Combatant};
use crate::content::{CardEffect, EventCardId, OrderUpgradeId};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::orders::OrderKind;
use crate::pieces::{StructureId, StructureKind, UnitId};
use crate::player::Seat;
use crate::storm::Direction;
use crate::system::Side;

/// Почему покупку из витрины развёртывания сейчас сделать нельзя. Клиент показывает это
/// коротко в подсказке к недоступному товару.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unavailable {
    /// Все фигурки этого вида уже на поле (у построек — все жетоны этого вида).
    NoFigures,
    /// Кончились маркеры контроля: новую постройку нечем отметить.
    NoMarkers,
    /// Требование уровня командования выше, чем можно покрыть кузней.
    CommandLevel,
    /// Не хватает жетонов кузни.
    Forge,
    /// Не хватает снабжения даже с тайником.
    Materiel,
    /// В активной системе нет подходящей области: для отряда — своей или ничьей области
    /// его вида, для постройки — своего мира со свободным местом.
    NoArea,
    /// Улучшение уже у игрока: карта в боевой колоде или улучшение приказа куплено.
    Owned,
    /// Улучшение этого рода уже куплено в этот раз (стратегия покупает одно каждого рода).
    Purchased,
}

/// Улучшение в лавке: требование уровня, цена с поправками и причина, если взять нельзя.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpgradeOffer {
    /// Боевая карта или улучшение приказа.
    pub id: String,
    pub level: u8,
    /// Цена снабжением сейчас.
    pub cost: u8,
    pub unavailable: Option<Unavailable>,
}

/// Отряд в витрине развёртывания: цена и требования с поправками способностей.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitOffer {
    pub unit: String,
    /// Цена снабжением без тайника.
    pub cost: u8,
    /// Цена с тайником, если тайник здесь можно потратить.
    pub cache_cost: Option<u8>,
    /// Цена со скидкой замысла покупки, если замысел в игре и скидка не нулевая.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme_cost: Option<u8>,
    /// Цена со скидкой замысла и с тайником, если можно потратить и то и другое.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme_cache_cost: Option<u8>,
    /// Требование уровня командования.
    pub command: u8,
    /// Отряд требует жетон кузни.
    pub forge: bool,
    /// Почему купить нельзя; `None`, если среди вариантов есть его покупка.
    pub unavailable: Option<Unavailable>,
}

/// Постройка в витрине развёртывания.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructureOffer {
    pub structure: StructureKind,
    /// Цена снабжением без тайника.
    pub cost: u8,
    /// Цена с тайником, если тайник здесь можно потратить.
    pub cache_cost: Option<u8>,
    pub unavailable: Option<Unavailable>,
}

/// Ход шторма из запроса: какой шторм, куда по указателю и где он окажется.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StormMove {
    pub storm: Border,
    pub direction: Direction,
    pub to: Border,
}

/// Ответ игрока на запрос решения.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    /// Положить приказ лицом вниз на систему.
    PlaceOrder { system: SystemId, kind: OrderKind },
    /// Раскрыть свой приказ сверху стопки на системе.
    RevealOrder { system: SystemId },
    /// Исполнить раскрытый приказ.
    Execute,
    /// Не исполнять раскрытый приказ, а положить жетон на колоду событий.
    Defer,
    /// Купить отряд и поставить его в область.
    BuyUnit {
        unit: String,
        area: AreaId,
        /// Потратить тайник: цена ниже на 2.
        cache: bool,
        /// Потратить кузню, чтобы снизить требование уровня командования на 1.
        forge_for_level: bool,
        /// Сбросить замысел покупки: цена ниже на число своих жетонов подкрепления.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        scheme: bool,
    },
    BuyStructure {
        structure: StructureKind,
        area: AreaId,
        cache: bool,
    },
    /// Выбрать вид жетона за значок «на выбор».
    ChooseAsset { kind: AssetKind },
    /// Переместить отряд в область.
    MoveUnit { unit: UnitId, to: AreaId },
    /// Уничтожить свой отряд, например сверх вместимости.
    DestroyUnit { unit: UnitId },
    /// Ввести в бой столько жетонов подкрепления.
    Reinforce { count: u8 },
    /// Положить боевую карту с руки лицом вниз.
    PlayCombatCard { card: CombatCardId },
    /// Направить урон на свой отряд, жетон подкрепления или бастион.
    AssignDamage { target: Combatant },
    /// Отступить всеми отступающими отрядами в область.
    Retreat { to: AreaId },
    /// Ударить кораблями из пустоты по соседнему вражескому миру.
    OrbitalStrike { from: AreaId, target: AreaId },
    /// Заплатить и заменить свой отряд отрядом другого вида из запаса (способность фракции).
    ReplaceUnit { unit: UnitId, with: String },
    /// Оставить одну из взятых карт событий.
    ChooseEventCard { card: EventCardId },
    /// Передвинуть шторм в направлении с карты события.
    MoveStorm { storm: Border, direction: Direction },
    /// Поставить бесплатные отряды на мир (способность карты).
    PlaceUnits {
        unit: String,
        area: AreaId,
        count: u8,
    },
    /// Взять с мира ресурс или снабжение (способность карты).
    WorldBounty { world: AreaId, take: Bounty },
    /// Выбрать вариант способности боевой карты по его номеру в `choose`.
    ChooseAlternative { index: u8 },
    /// Перевернуть свой кубик с этой грани (способность боевой карты).
    ConvertDie { from: Face },
    /// Потратить свой кубик с гранью, чтобы предотвратить эффект карты соперника.
    SpendDie { face: Face },
    /// Вернуть в строй свой дрогнувший отряд или жетон подкрепления.
    RallyUnit { target: Combatant },
    /// Привести в дрожь свой отряд или жетон подкрепления: плата или требование карты.
    RoutUnit { target: Combatant },
    /// Отступить из боя одним своим отрядом (способность боевой карты).
    RetreatUnit { unit: UnitId },
    /// Уничтожить свой отряд или жетон подкрепления в бою: плата или требование карты.
    DestroyOwn { target: Combatant },
    /// Выбрать отряд или жетон подкрепления противника в бою целью способности карты.
    TargetEnemy { target: Combatant },
    /// Сбросить открытую карту со стола боя; в способности выложить карту ради значков —
    /// выложить эту карту с руки.
    DiscardCard { card: CombatCardId },
    /// Позволить сопернику сбросить свою открытую карту: плата за отказ от его эффекта.
    AllowDiscard,
    /// Потерять свой кубик с этой гранью: требование карты соперника.
    LoseDie { face: Face },
    /// Выбрать грань кубика, который перебросит соперник.
    RerollDie { face: Face },
    /// Потратить свои кубики этих граней: плата за отряд по способности соперника.
    PayDice { dice: Vec<Face> },
    /// Выбрать игрока целью способности. В JSON поле называется `player`: в журнале
    /// сохранения у команды уже есть поле `seat` — место, которое ответило.
    ChoosePlayer {
        #[serde(rename = "player")]
        seat: Seat,
    },
    /// Выбрать область целью способности.
    ChooseArea { area: AreaId },
    /// Получить кубик с этой гранью.
    GainDie { face: Face },
    /// Исполнить раскрытый приказ как приказ этого вида.
    ExecuteAs { kind: OrderKind },
    /// Переложить свой жетон приказа в стопке системы: `index` считается снизу стопки,
    /// `top` — наверх, иначе вниз.
    ShiftOrder {
        system: SystemId,
        index: u8,
        top: bool,
    },
    /// Купить боевое улучшение (или вернуть вынутую базовую карту) вместо двух копий карты
    /// `replace` в боевой колоде.
    BuyCombatUpgrade {
        card: CombatCardId,
        replace: CombatCardId,
    },
    /// Купить улучшение приказа.
    BuyOrderUpgrade { upgrade: OrderUpgradeId },
    /// Сбросить свой замысел ради эффекта вместо раскрытия приказа.
    UseScheme { card: EventCardId },
    /// Выбрать систему целью способности.
    ChooseSystem { system: SystemId },
    /// Заменить свою постройку вида `from` на мире `area` постройкой вида `to`
    /// (улучшение приказа).
    SwapStructure {
        area: AreaId,
        from: StructureKind,
        to: StructureKind,
    },
    /// Положить жетон приказа из запаса на свою колоду событий (улучшение приказа).
    AddEventToken { kind: OrderKind },
    /// Уничтожить свою постройку: требование чужого улучшения приказа.
    DestroyStructure { structure: StructureId },
    /// Подготовка: выложить эту систему из своих.
    SetupTile { tile: String },
    /// Подготовка: клетка поля для выбранной системы.
    SetupCell { x: u8, y: u8 },
    /// Подготовка: сторона и поворот (четверти оборота по часовой стрелке) системы.
    SetupOrientation { side: Side, rotation: u8 },
    /// Подготовка: поставить отряд из стартовых сил в область только что выложенной системы.
    SetupUnit { unit: String, area: AreaId },
    /// Подготовка: поставить постройку из стартовых сил на мир только что выложенной системы.
    SetupStructure {
        structure: StructureKind,
        area: AreaId,
    },
    /// Подготовка: положить жетон цели фракции `owner` на место для цели мира.
    SetupObjective { owner: Seat, area: AreaId },
    /// Подготовка: положить шторм на сторону системы.
    SetupStorm { border: Border },
    /// Закончить текущий шаг: больше ничего не покупать, не двигать и т. п.
    /// В выборе орбитального удара означает отказ от удара, в способности — отказ от неё.
    Done,
}

/// Что взять с мира по способности карты.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "take", content = "kind", rename_all = "snake_case")]
pub enum Bounty {
    /// Жетон ресурса по значку мира.
    Asset(AssetKind),
    /// Снабжение по доходу мира.
    Materiel,
}

/// О чём спрашивает запрос решения. Нужен клиенту, чтобы показать подходящий интерфейс.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum DecisionKind {
    PlaceOrder {
        /// Сколько приказов игроку осталось положить в этой фазе, включая этот.
        remaining: u8,
    },
    RevealOrder,
    ExecuteOrDefer {
        system: SystemId,
        kind: OrderKind,
    },
    DeployUnits {
        system: SystemId,
        /// Сколько отрядов ещё можно купить по этому приказу.
        remaining: u8,
        /// Витрина: все отряды фракции с ценами и причиной, если купить нельзя.
        offers: Vec<UnitOffer>,
    },
    DeployStructure {
        system: SystemId,
        /// Витрина: все виды построек с ценами и причиной, если купить нельзя.
        offers: Vec<StructureOffer>,
    },
    ChooseAsset {
        world: AreaId,
    },
    MoveShips {
        system: SystemId,
    },
    MoveGroundUnits {
        system: SystemId,
    },
    DestroyExcess {
        area: AreaId,
        excess: u8,
    },
    /// Сколько жетонов подкрепления ввести в бой, от нуля до `max`.
    CommitReinforcements {
        area: AreaId,
        max: u8,
    },
    /// Тайный одновременный выбор боевой карты.
    ChooseCombatCard {
        area: AreaId,
        round: u8,
    },
    /// Кому из своих достанется урон. `damage` — сколько урона ещё не распределено.
    AssignDamage {
        area: AreaId,
        damage: u8,
    },
    /// Куда отступить из области.
    Retreat {
        from: AreaId,
    },
    /// Проводить ли орбитальный удар после наступления и чем.
    OrbitalStrike {
        system: SystemId,
    },
    /// Применять ли способность фракции при господстве и как.
    FactionAbility {
        system: SystemId,
    },
    /// Какую из взятых карт событий оставить. Сами карты видны только в вариантах ответа.
    ChooseEventCard {
        drawn: u8,
    },
    /// Какой шторм и куда двинуть по указателю карты.
    MoveStorm {
        card: EventCardId,
        /// Те же ходы, что в вариантах, по порядку, с границей, куда встанет шторм.
        moves: Vec<StormMove>,
    },
    /// Применять ли способность карты события и как. `Execute` применяет способность
    /// без дальнейшего выбора, `Done` отказывается от неё.
    ResolveEvent {
        card: EventCardId,
    },
    /// Какие улучшения купить: до одного боевого и до одного улучшения приказа при
    /// стратегии или одно по способности карты события `card`. Лавка показывает все
    /// улучшения фракции с ценами и причинами, если взять нельзя.
    BuyUpgrades {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<SystemId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        card: Option<EventCardId>,
        combat: Vec<UpgradeOffer>,
        orders: Vec<UpgradeOffer>,
    },
    /// Применить ли свой замысел `card` сейчас и как: цель, `Execute` без выбора цели
    /// или `Done` — оставить замысел.
    UseScheme {
        card: EventCardId,
    },
    /// Применить ли своё улучшение приказа сейчас и как: `Execute`, выбор (постройка,
    /// отряд, жетон, кубик) или `Done` — не применять. Улучшение, которым уже
    /// воспользовались, может спрашивать продолжение (ещё один жетон).
    UseOrderUpgrade {
        upgrade: OrderUpgradeId,
    },
    /// Чужое улучшение приказа `upgrade` требует уничтожить на мире `area` свой отряд
    /// или постройку по своему выбору.
    DestroyForUpgrade {
        upgrade: OrderUpgradeId,
        area: AreaId,
    },
    /// Решение внутри способности боевой карты игрока `owner`. `effect` — разыгрываемая
    /// часть способности в том виде, как она описана в данных; варианты ответа зависят
    /// от неё. Спрошен может быть и соперник владельца: так он выбирает, платить ли.
    /// `Execute` соглашается на необязательную часть без дальнейшего выбора, `Done`
    /// отказывается от неё или от платы.
    CardAbility {
        card: CombatCardId,
        owner: Seat,
        effect: CardEffect,
    },
    /// Выбрать соперника целью способности.
    ChoosePlayer,
    /// Подготовка: какую из своих систем выложить. `number` — какая это по счёту система
    /// игрока, от 1 до 3.
    SetupTile {
        number: u8,
    },
    /// Подготовка: в какую клетку поля положить систему `tile`.
    SetupCell {
        tile: String,
    },
    /// Подготовка: какой стороной вверх и в каком повороте положить систему `tile`
    /// в клетку `x`, `y`.
    SetupOrientation {
        tile: String,
        x: u8,
        y: u8,
        /// Как ляжет система при каждом варианте: области по четвертям поля после
        /// переворота и поворота, в том же порядке, что варианты. Для предпросмотра.
        layouts: Vec<crate::system::SideDef>,
    },
    /// Подготовка: какие стартовые силы выставить на только что выложенную систему.
    /// На последней системе игрока (`last`) выставляется всё, что помещается, и `Done`
    /// не предлагается.
    SetupForces {
        system: SystemId,
        last: bool,
    },
    /// Подготовка: чей жетон цели положить на место для цели в системе.
    SetupObjective {
        system: SystemId,
    },
    /// Подготовка: на какую сторону системы положить свой шторм.
    SetupStorm,
    /// Потерять жетон ресурса по выбору: способность игрока `by`.
    LoseAsset {
        by: Seat,
    },
}

/// Запрос решения к одному игроку.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionRequest {
    pub seat: Seat,
    #[serde(flatten)]
    pub kind: DecisionKind,
    /// Все допустимые ответы. Список не бывает пустым.
    pub options: Vec<Command>,
}

/// Чего ядро ждёт сейчас.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "requests", rename_all = "snake_case")]
pub enum Pending {
    /// Решения нужны от одного или нескольких игроков. Если запросов несколько,
    /// игроки отвечают независимо и в любом порядке.
    Decisions(Vec<DecisionRequest>),
    GameOver,
}

impl Pending {
    pub fn requests(&self) -> &[DecisionRequest] {
        match self {
            Pending::Decisions(requests) => requests,
            Pending::GameOver => &[],
        }
    }

    pub fn for_seat(&self, seat: Seat) -> Option<&DecisionRequest> {
        self.requests().iter().find(|request| request.seat == seat)
    }
}

/// Тайный одновременный выбор нескольких игроков, например боевой карты.
///
/// Ответы копятся здесь и не попадают в вид партии, пока не ответят все. Шаг розыгрыша,
/// который владеет таким выбором, выдаёт запрос каждому из [`SecretChoices::awaiting`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretChoices<T> {
    expected: Vec<Seat>,
    answers: BTreeMap<Seat, T>,
}

impl<T> SecretChoices<T> {
    pub fn new(expected: Vec<Seat>) -> Self {
        Self {
            expected,
            answers: BTreeMap::new(),
        }
    }

    /// Кто ещё не ответил.
    pub fn awaiting(&self) -> Vec<Seat> {
        self.expected
            .iter()
            .copied()
            .filter(|seat| !self.answers.contains_key(seat))
            .collect()
    }

    /// Принять ответ. `false`, если от этого игрока ответа не ждали или он уже ответил.
    pub fn submit(&mut self, seat: Seat, answer: T) -> bool {
        if !self.awaiting().contains(&seat) {
            return false;
        }
        self.answers.insert(seat, answer);
        true
    }

    /// Кто уже ответил. Сами ответы скрыты до раскрытия.
    pub fn answered(&self) -> Vec<Seat> {
        self.answers.keys().copied().collect()
    }

    /// Ответ игрока, если он уже ответил. Только для вида этого же игрока.
    pub fn answer_of(&self, seat: Seat) -> Option<&T> {
        self.answers.get(&seat)
    }

    pub fn is_complete(&self) -> bool {
        self.awaiting().is_empty()
    }

    /// Забрать все ответы, когда ответили все. До этого `None`.
    pub fn reveal(&mut self) -> Option<BTreeMap<Seat, T>> {
        self.is_complete()
            .then(|| std::mem::take(&mut self.answers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_choices_reveal_only_when_everyone_answered() {
        let mut choices = SecretChoices::new(vec![Seat(0), Seat(1)]);
        assert_eq!(choices.awaiting(), [Seat(0), Seat(1)]);
        // Порядок ответов не важен.
        assert!(choices.submit(Seat(1), "b"));
        assert!(!choices.submit(Seat(1), "again"));
        assert!(!choices.submit(Seat(2), "stranger"));
        assert_eq!(choices.reveal(), None);
        assert!(choices.submit(Seat(0), "a"));
        let answers = choices.reveal().unwrap();
        assert_eq!(answers[&Seat(0)], "a");
        assert_eq!(answers[&Seat(1)], "b");
    }

    #[test]
    fn commands_serialize_with_a_tag() {
        let json = serde_json::to_string(&Command::RevealOrder {
            system: SystemId(3),
        })
        .unwrap();
        assert_eq!(json, r#"{"command":"reveal_order","system":3}"#);
        let back: Command = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back,
            Command::RevealOrder {
                system: SystemId(3)
            }
        );
    }
}
