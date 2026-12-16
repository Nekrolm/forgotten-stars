//! Общие заготовки для тестов ядра: готовая партия и сценарии с заданной позицией.

use std::sync::Arc;

use crate::board::{AreaId, SystemId};
use crate::content::Content;
use crate::decision::{Command, DecisionRequest, Pending};
use crate::economy::{AssetKind, Materiel};
use crate::engine::frame::Frame;
use crate::engine::{Game, GameConfig, driver};
use crate::event::{Event, EventKind};
use crate::flow::operations::OperationsFrame;
use crate::flow::round::RoundFrame;
use crate::orders::{OrderKind, OrderStacks, OrderToken};
use crate::pieces::{StructureKind, UnitClass, UnitId};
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
    }
}

/// Партия на двоих по готовой раскладке: Стражи на месте 0 и ходят первыми.
pub fn duel() -> Game {
    Game::start(content(), &duel_config())
        .expect("duel starts")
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

    /// Партия на поле раскладки без единой фигуры и без целей.
    pub fn empty() -> Self {
        let mut scenario = Self::duel();
        let state = scenario.state_mut();
        state.pieces = Default::default();
        state.objectives.clear();
        scenario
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

    pub fn structure(&mut self, seat: Seat, kind: StructureKind, area: AreaId) {
        self.state_mut().pieces.add_structure(seat, kind, area);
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

/// Виды событий без обёртки видимости.
pub fn kinds(events: &[Event]) -> Vec<EventKind> {
    events.iter().map(|event| event.kind.clone()).collect()
}
