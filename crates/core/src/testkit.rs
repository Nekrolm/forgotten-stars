//! Общие заготовки для тестов ядра: готовая партия и сценарии с заданной позицией.

use std::sync::Arc;

use crate::board::{AreaId, SystemId};
use crate::combat::CombatCardId;
use crate::content::{Content, EventCardId};
use crate::decision::{Command, DecisionKind, DecisionRequest, Pending};
use crate::dice::Face;
use crate::economy::{AssetKind, Materiel};
use crate::engine::frame::Frame;
use crate::engine::{Game, GameConfig, driver};
use crate::event::{Event, EventKind};
use crate::flow::operations::OperationsFrame;
use crate::flow::refresh::RefreshFrame;
use crate::flow::round::RoundFrame;
use crate::orders::{OrderKind, OrderStacks, OrderToken};
use crate::pieces::{StructureId, StructureKind, UnitClass, UnitId};
use crate::player::Seat;
use crate::round::Phase;
use crate::state::GameState;
use crate::system::Quadrant;

pub const WARDENS: Seat = Seat(0);
pub const CHOIR: Seat = Seat(1);

pub fn content() -> Arc<Content> {
    Arc::new(Content::builtin().expect("builtin content is valid"))
}

pub fn duel_config() -> GameConfig {
    GameConfig {
        seed: 1,
        setup: "duel".into(),
        factions: vec!["wardens".into(), "choir".into()],
        first_player: Some(WARDENS),
        mode: crate::engine::SetupMode::Preset,
    }
}

/// Партия на двоих по готовой раскладке: Стражи на месте 0 и ходят первыми.
pub fn duel() -> Game {
    Game::start(content(), &duel_config())
        .expect("duel starts")
        .0
}

/// Партия на двоих по раскладке дуэли для любой пары фракций: первая на месте 0 и ходит
/// первой, её домашняя система стоит на месте Стражей, вторая — на месте Хора.
pub fn pair(first: &str, second: &str) -> Game {
    let config = GameConfig {
        factions: vec![first.into(), second.into()],
        ..duel_config()
    };
    Game::start(content(), &config).expect("pair starts").0
}

/// Партия на троих или четверых по готовой раскладке: первая фракция на месте 0 ходит первой.
pub fn preset(factions: &[&str]) -> Game {
    let config = GameConfig {
        factions: factions.iter().map(|&f| f.to_owned()).collect(),
        setup: String::new(),
        ..duel_config()
    };
    Game::start(content(), &config).expect("preset starts").0
}

/// Партия с полной процедурой подготовки: первым ходит `first`.
pub fn full_setup(factions: &[&str], first: Seat, seed: u64) -> Game {
    let config = GameConfig {
        seed,
        first_player: Some(first),
        ..GameConfig::full(seed, factions)
    };
    Game::start(content(), &config)
        .expect("full setup starts")
        .0
}

pub fn duel_state() -> GameState {
    duel().state().clone()
}

/// Партия с позицией, подготовленной прямо в состоянии, минуя ходы.
pub struct Scenario {
    pub game: Game,
}

impl Scenario {
    pub fn duel() -> Self {
        Self { game: duel() }
    }

    pub fn pair(first: &str, second: &str) -> Self {
        Self {
            game: pair(first, second),
        }
    }

    /// Партия на троих или четверых по готовой раскладке, см. [`preset`].
    pub fn preset(factions: &[&str]) -> Self {
        Self {
            game: preset(factions),
        }
    }

    /// Партия с полной подготовкой, см. [`full_setup`].
    pub fn full(factions: &[&str], first: Seat, seed: u64) -> Self {
        Self {
            game: full_setup(factions, first, seed),
        }
    }

    /// Рука игрока в идущей подготовке.
    pub fn setup_hand_mut(&mut self, seat: Seat) -> &mut crate::flow::SetupHand {
        self.state_mut()
            .stack
            .iter_mut()
            .find_map(|frame| match frame {
                Frame::Setup(setup) => Some(setup.hand_for_test(seat)),
                _ => None,
            })
            .expect("setup in progress")
    }

    /// Партия на поле раскладки без единой фигуры, без целей и без боевых карт: бой идёт
    /// по базовым правилам, пока колоду не сложат через [`Scenario::combat_deck`].
    pub fn empty() -> Self {
        Self::cleared(Self::duel())
    }

    /// То же, что [`Scenario::empty`], для любой пары фракций.
    pub fn empty_pair(first: &str, second: &str) -> Self {
        Self::cleared(Self::pair(first, second))
    }

    fn cleared(mut scenario: Self) -> Self {
        let state = scenario.state_mut();
        state.pieces = Default::default();
        state.objectives.clear();
        scenario.without_combat_cards();
        scenario
    }

    /// Убрать боевые колоды обоих игроков: бой пойдёт без карт. Нарушает инвариант
    /// сохранения карт, поэтому годится только для тестов правил боя.
    pub fn without_combat_cards(&mut self) {
        for player in &mut self.state_mut().players {
            player.combat_deck.clear();
        }
    }

    /// Сложить боевую колоду игрока: последняя карта сверху, её берут первой.
    pub fn combat_deck(&mut self, seat: Seat, top_last: &[&str]) {
        self.state_mut().player_mut(seat).combat_deck = top_last
            .iter()
            .map(|&id| CombatCardId(id.to_owned()))
            .collect();
    }

    pub fn state(&self) -> &GameState {
        &self.game.state
    }

    pub fn state_mut(&mut self) -> &mut GameState {
        &mut self.game.state
    }

    pub fn system(&self, tile: &str) -> SystemId {
        self.state()
            .board
            .system_by_tile(tile)
            .expect("tile on board")
    }

    pub fn world(&self, id: &str) -> AreaId {
        self.state().board.world_by_id(id).expect("world on board")
    }

    pub fn area(&self, tile: &str, quadrant: Quadrant) -> AreaId {
        self.state().board.area_at(self.system(tile), quadrant)
    }

    pub fn unit(&mut self, seat: Seat, kind: &str, area: AreaId) -> UnitId {
        let class = if self.state().board.area(area).is_void() {
            UnitClass::Ship
        } else {
            UnitClass::Ground
        };
        self.state_mut().pieces.add_unit(seat, kind, class, area)
    }

    pub fn units(&mut self, seat: Seat, kind: &str, area: AreaId, count: usize) -> Vec<UnitId> {
        (0..count).map(|_| self.unit(seat, kind, area)).collect()
    }

    pub fn structure(&mut self, seat: Seat, kind: StructureKind, area: AreaId) -> StructureId {
        self.state_mut().pieces.add_structure(seat, kind, area)
    }

    pub fn rout(&mut self, unit: UnitId) {
        self.state_mut()
            .pieces
            .unit_mut(unit)
            .expect("unit on board")
            .routed = true;
    }

    pub fn set_materiel(&mut self, seat: Seat, amount: u8) {
        self.state_mut().player_mut(seat).materiel = Materiel::new(amount);
    }

    pub fn give(&mut self, seat: Seat, kind: AssetKind, count: u8) {
        for _ in 0..count {
            self.state_mut().player_mut(seat).assets.gain(kind);
        }
    }

    /// Начать фазу операций и раскрыть приказ игрока. Чтобы фаза не кончилась сразу после
    /// этого приказа, у соперника в его домашней системе тоже лежит приказ.
    pub fn reveal(&mut self, seat: Seat, system: SystemId, kind: OrderKind) -> Vec<Event> {
        let other = if seat == WARDENS { CHOIR } else { WARDENS };
        let other_home = self.system(&format!("home-{}", self.state().player(other).faction));
        self.start_operations(
            seat,
            &[
                (other, other_home, OrderKind::Strategize),
                (seat, system, kind),
            ],
        );
        self.play(seat, Command::RevealOrder { system })
    }

    /// Начать фазу операций с заданными стопками (снизу вверх) и ходом игрока `first`.
    pub fn start_operations(&mut self, first: Seat, tokens: &[(Seat, SystemId, OrderKind)]) {
        let state = self.state_mut();
        state.orders = OrderStacks::default();
        for &(owner, system, kind) in tokens {
            state.orders.place(system, OrderToken { owner, kind });
        }
        state.phase = Phase::Operations;
        state.stack = vec![
            Frame::Round(RoundFrame::during(Phase::Operations)),
            Frame::Operations(OperationsFrame::starting_with(first)),
        ];
        let game = &mut self.game;
        driver::drive(&game.content, &mut game.state, &mut Vec::new());
    }

    /// Начать фазу обновления текущего раунда. Возвращает события до первого решения.
    pub fn start_refresh(&mut self) -> Vec<Event> {
        let state = self.state_mut();
        state.orders = OrderStacks::default();
        state.phase = Phase::Refresh;
        state.stack = vec![
            Frame::Round(RoundFrame::during(Phase::Refresh)),
            Frame::Refresh(RefreshFrame::new()),
        ];
        let mut events = Vec::new();
        let game = &mut self.game;
        driver::drive(&game.content, &mut game.state, &mut events);
        events
    }

    /// Разложить колоду событий игрока: последняя карта сверху. Остальные карты фракции
    /// кладутся под указанные в порядке данных.
    pub fn stack_event_deck(&mut self, seat: Seat, top_last: &[&str]) {
        let faction = self.state().player(seat).faction.clone();
        let content = self.game.content.clone();
        let mut deck: Vec<EventCardId> = content
            .events()
            .deck_of(&faction)
            .map(|card| card.id.clone())
            .filter(|id| !top_last.contains(&id.0.as_str()))
            .collect();
        deck.extend(top_last.iter().map(|&id| EventCardId(id.to_owned())));
        self.state_mut().player_mut(seat).event_deck = deck;
    }

    /// Положить жетоны приказов из запаса на колоду событий игрока.
    pub fn defer_tokens(&mut self, seat: Seat, kinds: &[OrderKind]) {
        let player = self.state_mut().player_mut(seat);
        for &kind in kinds {
            *player.orders_in_hand.get_mut(&kind).expect("token kind") -= 1;
            player.event_deck_orders.push(kind);
        }
    }

    /// Задать грани следующих брошенных кубиков: `o` атака, `d` защита, `m` боевой дух.
    /// В бою первым бросает атакующий, затем защитник.
    pub fn script_dice(&mut self, faces: &str) {
        self.state_mut().dice_script.extend(self::faces(faces));
    }

    /// Раскрыть наступление игрока на систему области `target` и ввести туда отряды:
    /// сначала корабли, затем наземные, в заданном порядке. Возвращает все события,
    /// включая бой или запрос орбитального удара после движения.
    pub fn advance(&mut self, seat: Seat, target: AreaId, units: &[UnitId]) -> Vec<Event> {
        let system = self.state().board.area(target).system;
        let mut events = self.reveal(seat, system, OrderKind::Advance);
        events.extend(self.play(seat, Command::Execute));
        for &unit in units {
            let class = self.state().pieces.unit(unit).expect("unit on board").class;
            if class == UnitClass::Ground
                && self.awaits(seat, |k| matches!(k, DecisionKind::MoveShips { .. }))
            {
                events.extend(self.play(seat, Command::Done));
            }
            events.extend(self.play(seat, Command::MoveUnit { unit, to: target }));
        }
        while self.awaits(seat, |k| {
            matches!(
                k,
                DecisionKind::MoveShips { .. } | DecisionKind::MoveGroundUnits { .. }
            )
        }) {
            events.extend(self.play(seat, Command::Done));
        }
        events
    }

    /// Доиграть фазу обновления: на каждый запрос отказ от необязательного, иначе первый
    /// вариант. Останавливается на планировании следующего раунда или в конце партии.
    pub fn finish_refresh(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        loop {
            let Some(request) = self.pending().requests().first().cloned() else {
                return events;
            };
            if matches!(request.kind, DecisionKind::PlaceOrder { .. }) {
                return events;
            }
            let command = if request.options.contains(&Command::Done) {
                Command::Done
            } else {
                request.options[0].clone()
            };
            events.extend(self.play(request.seat, command));
        }
    }

    /// Ждёт ли ядро от игрока решения такого рода.
    pub fn awaits(&self, seat: Seat, kind: impl Fn(&DecisionKind) -> bool) -> bool {
        self.pending()
            .for_seat(seat)
            .is_some_and(|request| kind(&request.kind))
    }

    pub fn pending(&self) -> Pending {
        self.game.pending()
    }

    pub fn request(&self, seat: Seat) -> DecisionRequest {
        self.pending()
            .for_seat(seat)
            .cloned()
            .unwrap_or_else(|| panic!("no request for {seat:?}: {:?}", self.pending()))
    }

    pub fn options(&self, seat: Seat) -> Vec<Command> {
        self.request(seat).options
    }

    pub fn play(&mut self, seat: Seat, command: Command) -> Vec<Event> {
        self.game
            .apply(seat, command.clone())
            .unwrap_or_else(|error| panic!("{command:?} by {seat:?} rejected: {error}"))
    }
}

/// Грани кубиков из строки: `o` атака, `d` защита, `m` боевой дух.
pub fn faces(text: &str) -> Vec<Face> {
    text.chars()
        .map(|c| match c {
            'o' => Face::Offence,
            'd' => Face::Defence,
            'm' => Face::Morale,
            other => panic!("unknown face `{other}`"),
        })
        .collect()
}

/// Виды событий без обёртки видимости.
pub fn kinds(events: &[Event]) -> Vec<EventKind> {
    events.iter().map(|event| event.kind.clone()).collect()
}
