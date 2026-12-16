//! Шаги розыгрыша и их общий интерфейс.
//!
//! Вся незавершённая работа партии лежит в стеке шагов `GameState::stack`, а не в стеке
//! вызовов Rust. Шаг, которому нужно решение, возвращает [`Flow::Await`] и остаётся в стеке;
//! после ответа автомат продолжает его с того же места. Шаг может положить поверх себя
//! дочерний шаг ([`Flow::Push`]): например, наступление кладёт бой, а способность может
//! положить запрос к другому игроку. Когда дочерний шаг завершается, его результат
//! передаётся родителю через [`Step::resume`]. Стек сериализуется вместе с партией,
//! поэтому сохранение посреди боя или посреди чужого эффекта ничем не отличается от
//! сохранения в начале хода.

use serde::{Deserialize, Serialize};

use crate::abilities::{CardFrame, FactionAbilityFrame, UpgradeFrame, WindowFrame};
use crate::combat::{CombatFrame, CombatOutcome, DamageFrame, RetreatFrame};
use crate::content::{Content, FactionDef};
use crate::decision::{Command, DecisionRequest};
use crate::event::{Event, EventKind, Visibility};
use crate::flow::capacity::CapacityFrame;
use crate::flow::events::EventStepFrame;
use crate::flow::operations::OperationsFrame;
use crate::flow::planning::PlanningFrame;
use crate::flow::refresh::RefreshFrame;
use crate::flow::round::RoundFrame;
use crate::flow::setup::SetupFrame;
use crate::ops::advance::AdvanceFrame;
use crate::ops::deploy::DeployFrame;
use crate::ops::dominate::DominateFrame;
use crate::ops::order::OrderFrame;
use crate::ops::strategize::ShopFrame;
use crate::orbital::OrbitalFrame;
use crate::player::Seat;
use crate::state::GameState;

/// Что делать автомату после того, как шаг поработал.
#[derive(Debug)]
pub(crate) enum Flow {
    /// Шагу нужно решение игрока; запросы отдаёт [`Step::requests`].
    Await,
    /// Положить дочерний шаг поверх текущего.
    Push(Frame),
    /// Шаг завершён; результат уходит родителю.
    Done(FrameResult),
    /// Шаг не закончен и решения не ждёт, но сначала нужно разыграть сработавшие триггеры:
    /// автомат разыграет очередь реакций и снова продолжит этот шаг.
    Yield,
}

/// Результат завершённого шага для родителя.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FrameResult {
    Finished,
    Combat(CombatOutcome),
    /// Завершилась реакция на триггер. Родителю её результат не передаётся.
    Reaction,
}

/// Доступ шага к партии во время розыгрыша.
pub(crate) struct Ctx<'a> {
    pub content: &'a Content,
    pub state: &'a mut GameState,
    events: &'a mut Vec<Event>,
}

impl<'a> Ctx<'a> {
    pub fn new(content: &'a Content, state: &'a mut GameState, events: &'a mut Vec<Event>) -> Self {
        Self {
            content,
            state,
            events,
        }
    }

    /// Объявить общее событие. Оно же проходит через шину триггеров.
    pub fn emit(&mut self, kind: EventKind) {
        self.emit_as(Visibility::Public, kind);
    }

    /// Объявить событие, которое видит только один игрок.
    pub fn emit_private(&mut self, seat: Seat, kind: EventKind) {
        self.emit_as(Visibility::Private(seat), kind);
    }

    fn emit_as(&mut self, visibility: Visibility, kind: EventKind) {
        let event = Event { visibility, kind };
        let reactions = self.state.triggers.matching(&event);
        self.state.reactions.extend(reactions);
        let schemes = crate::abilities::scheme_reactions(self.content, self.state, &event);
        self.state.reactions.extend(schemes);
        self.events.push(event);
    }

    pub fn faction(&self, seat: Seat) -> &'a FactionDef {
        faction_of(self.content, self.state, seat)
    }
}

/// Данные фракции игрока.
pub(crate) fn faction_of<'c>(
    content: &'c Content,
    state: &GameState,
    seat: Seat,
) -> &'c FactionDef {
    content
        .faction(&state.player(seat).faction)
        .expect("factions are checked at setup")
}

/// Общий интерфейс шагов. Методы по умолчанию подходят шагам без решений.
pub(crate) trait Step {
    /// Продвинуться как можно дальше. Вызывается, когда шаг лежит сверху стека. Если шаг
    /// ждёт решения, повторный вызов ничего не меняет и снова возвращает [`Flow::Await`].
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow;

    /// Запросы решений, которых шаг ждёт сейчас. Пусто, если шаг решений не ждёт.
    fn requests(&self, _content: &Content, _state: &GameState) -> Vec<DecisionRequest> {
        Vec::new()
    }

    /// Принять ответ. Команда уже проверена: она есть среди вариантов запроса этого игрока.
    fn answer(&mut self, _ctx: &mut Ctx<'_>, _seat: Seat, command: Command) {
        unreachable!("step asks no decisions, got {command:?}")
    }

    /// Дочерний шаг завершился.
    fn resume(&mut self, _ctx: &mut Ctx<'_>, _result: FrameResult) {}
}

/// Все виды шагов. Новый вид шага добавляется сюда и в макрос ниже.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub(crate) enum Frame {
    Round(RoundFrame),
    Setup(SetupFrame),
    Planning(PlanningFrame),
    Operations(OperationsFrame),
    Order(OrderFrame),
    Deploy(DeployFrame),
    Dominate(DominateFrame),
    Advance(AdvanceFrame),
    Combat(CombatFrame),
    Damage(DamageFrame),
    Retreat(RetreatFrame),
    Orbital(OrbitalFrame),
    Capacity(CapacityFrame),
    Refresh(RefreshFrame),
    EventStep(EventStepFrame),
    FactionAbility(FactionAbilityFrame),
    Card(CardFrame),
    Shop(ShopFrame),
    Window(WindowFrame),
    Upgrade(UpgradeFrame),
}

macro_rules! dispatch {
    ($self:ident, $frame:ident => $body:expr) => {
        match $self {
            Frame::Round($frame) => $body,
            Frame::Setup($frame) => $body,
            Frame::Planning($frame) => $body,
            Frame::Operations($frame) => $body,
            Frame::Order($frame) => $body,
            Frame::Deploy($frame) => $body,
            Frame::Dominate($frame) => $body,
            Frame::Advance($frame) => $body,
            Frame::Combat($frame) => $body,
            Frame::Damage($frame) => $body,
            Frame::Retreat($frame) => $body,
            Frame::Orbital($frame) => $body,
            Frame::Capacity($frame) => $body,
            Frame::Refresh($frame) => $body,
            Frame::EventStep($frame) => $body,
            Frame::FactionAbility($frame) => $body,
            Frame::Card($frame) => $body,
            Frame::Shop($frame) => $body,
            Frame::Window($frame) => $body,
            Frame::Upgrade($frame) => $body,
        }
    };
}

impl Step for Frame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        dispatch!(self, frame => frame.run(ctx))
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        dispatch!(self, frame => frame.requests(content, state))
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        dispatch!(self, frame => frame.answer(ctx, seat, command))
    }

    fn resume(&mut self, ctx: &mut Ctx<'_>, result: FrameResult) {
        dispatch!(self, frame => frame.resume(ctx, result))
    }
}
