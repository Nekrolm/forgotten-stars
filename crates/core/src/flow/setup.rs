//! Полная процедура подготовки партии, см. раздел «Подготовка партии» `docs/rules-model.md`.
//!
//! Шаг лежит над корневым шагом раунда до начала первого раунда. Решения идут мелкими
//! шагами, чтобы списки вариантов оставались короткими и клиент показывал их прямо на поле:
//!
//! 1. Начиная с первого игрока и по часовой стрелке, игроки по одной выкладывают системы,
//!    пока каждый не выложит все три: выбор системы с руки (`SetupTile`), клетки поля
//!    (`SetupCell`), стороны и поворота (`SetupOrientation`).
//! 2. Сразу после выкладки игрок выставляет на систему стартовые силы по одной фигуре
//!    (`SetupForces`); на последней своей системе — всё, что осталось и помещается.
//! 3. Затем на каждое место для цели этой системы он кладёт чужой жетон цели
//!    (`SetupObjective`) с двумя ограничениями из правил.
//! 4. Начиная с игрока, выложившего последнюю систему, и против часовой стрелки, каждый
//!    кладёт один шторм (`SetupStorm`).
//!
//! Выбор из одного варианта не задаётся: единственная система на руке, единственная клетка
//! (первая система ложится в начало координат поля) и единственный допустимый жетон цели
//! применяются сами. Неразрешимые положения решаются мягко, см. трактовки 44–46.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::{AreaId, Border, GridPos, Placement, SystemId};
use crate::content::{Content, OBJECTIVES_PER_OPPONENT, board_limits};
use crate::decision::{Command, DecisionKind, DecisionRequest};
use crate::engine::frame::{Ctx, Flow, FrameResult, Step, faction_of};
use crate::event::{EventKind, PlacementSource};
use crate::modifiers;
use crate::pieces::{StructureKind, UnitClass};
use crate::player::Seat;
use crate::round::Phase;
use crate::state::{GameState, ObjectiveToken};
use crate::system::Side;

/// Клетка первой выложенной системы. Поле растёт от неё в любую сторону, а координаты
/// не бывают отрицательными, поэтому начало отнесено от края на наибольшую длину поля.
pub const SETUP_ORIGIN: GridPos = GridPos { x: 3, y: 3 };

/// Что игрок держит на руках во время подготовки. Всё это открыто.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupHand {
    pub seat: Seat,
    /// Системы, которые игрок ещё не выложил: домашняя и две нейтральные.
    pub tiles: Vec<String>,
    /// Сколько систем игрок уже выложил.
    pub placed: u8,
    /// Стартовые отряды, ещё не выставленные на поле.
    pub units: BTreeMap<String, u8>,
    /// Стартовые постройки, ещё не выставленные на поле.
    pub structures: BTreeMap<StructureKind, u8>,
    /// Чужие жетоны целей на руках: чей жетон и сколько.
    pub objectives: BTreeMap<Seat, u8>,
}

impl SetupHand {
    fn forces_left(&self) -> bool {
        self.units.values().any(|&n| n > 0) || self.structures.values().any(|&n| n > 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    /// Розданы ли системы: в первом запуске шаг объявляет раздачу.
    Deal,
    /// Игрок выбирает систему с руки.
    Tile,
    Cell {
        tile: String,
    },
    Orientation {
        tile: String,
        pos: GridPos,
    },
    Forces {
        system: SystemId,
    },
    Objectives {
        system: SystemId,
    },
    Storms,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SetupFrame {
    hands: Vec<SetupHand>,
    /// Очередь выкладки систем: порядок хода, повторённый трижды.
    queue: Vec<Seat>,
    next: usize,
    /// Очередь штормов: от выложившего последнюю систему против часовой стрелки.
    storms: Vec<Seat>,
    next_storm: usize,
    stage: Stage,
    /// Жетоны целей по владельцам, которые ушли из партии, потому что их некуда было
    /// положить (трактовка 46).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    returned: BTreeMap<Seat, u8>,
}

/// Подготовка глазами игрока: всё открыто.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupView {
    /// Руки игроков по местам.
    pub hands: Vec<SetupHand>,
    /// Предельный размер поля: короткая и длинная сторона.
    pub limits: (u8, u8),
    /// Чей сейчас ход выкладки систем; `None`, когда выкладка закончилась.
    pub placing: Option<Seat>,
    /// Система, которую игрок уже выбрал, и клетка, если выбрана.
    pub chosen_tile: Option<String>,
    pub chosen_cell: Option<GridPos>,
    /// Кто ещё положит шторм, по очереди.
    pub storms_to_place: Vec<Seat>,
    /// Описания систем на руках, чтобы показать их до выкладки.
    pub tiles: Vec<crate::system::TileDef>,
    /// Вместимость пустоты: в описании области её нет, она одна на все пустоты.
    pub void_capacity: u8,
}

impl SetupFrame {
    /// Подготовка: у каждого игрока домашняя система, две нейтральные из `neutrals`
    /// (раздаются по одной по порядку хода), стартовые силы и по два жетона цели
    /// от каждого соперника.
    pub fn new(content: &Content, state: &GameState, neutrals: &[String]) -> Self {
        let order = state.turn_order();
        let mut hands: Vec<SetupHand> = state
            .players()
            .iter()
            .map(|player| {
                let faction = faction_of(content, state, player.seat);
                let home = content
                    .systems()
                    .home_tile(&faction.id)
                    .expect("every faction has a home system")
                    .id
                    .clone();
                SetupHand {
                    seat: player.seat,
                    tiles: vec![home],
                    placed: 0,
                    units: faction.start.units.clone(),
                    structures: faction.start.structures.clone(),
                    objectives: state
                        .players()
                        .iter()
                        .filter(|other| other.seat != player.seat)
                        .map(|other| {
                            let tokens = faction_of(content, state, other.seat).objective_tokens;
                            let given = u8::try_from(OBJECTIVES_PER_OPPONENT)
                                .expect("small")
                                .min(tokens);
                            (other.seat, given)
                        })
                        .collect(),
                }
            })
            .collect();
        let mut deck = neutrals.iter();
        for _ in 0..2 {
            for seat in &order {
                let tile = deck.next().expect("enough neutral systems are checked");
                hands[seat.index()].tiles.push(tile.clone());
            }
        }
        let queue = (0..crate::content::SYSTEMS_PER_PLAYER)
            .flat_map(|_| order.iter().copied())
            .collect();
        let storms = order.iter().rev().copied().collect();
        Self {
            hands,
            queue,
            next: 0,
            storms,
            next_storm: 0,
            stage: Stage::Deal,
            returned: BTreeMap::new(),
        }
    }

    /// Жетоны целей, которые сейчас на руках у игроков, по владельцам.
    pub fn held_objectives(&self) -> BTreeMap<Seat, usize> {
        let mut held = BTreeMap::new();
        for hand in &self.hands {
            for (&owner, &count) in &hand.objectives {
                *held.entry(owner).or_default() += usize::from(count);
            }
        }
        held
    }

    /// Жетоны целей, ушедшие из партии при подготовке, по владельцам.
    pub fn returned_objectives(&self) -> &BTreeMap<Seat, u8> {
        &self.returned
    }

    /// Выкладка систем закончена.
    pub fn systems_done(&self) -> bool {
        self.next >= self.queue.len()
    }

    /// Сколько штормов уже положено.
    pub fn storms_placed(&self) -> usize {
        self.next_storm
    }

    pub fn view(&self, state: &GameState, content: &Content) -> SetupView {
        let (chosen_tile, chosen_cell) = match &self.stage {
            Stage::Cell { tile } => (Some(tile.clone()), None),
            Stage::Orientation { tile, pos } => (Some(tile.clone()), Some(*pos)),
            _ => (None, None),
        };
        let mut tiles = Vec::new();
        for hand in &self.hands {
            for tile in &hand.tiles {
                if let Some(def) = content.systems().tile(tile) {
                    tiles.push(def.clone());
                }
            }
        }
        SetupView {
            hands: self.hands.clone(),
            limits: board_limits(state.players().len()),
            placing: self.queue.get(self.next).copied(),
            chosen_tile,
            chosen_cell,
            storms_to_place: self.storms[self.next_storm.min(self.storms.len())..].to_vec(),
            tiles,
            void_capacity: crate::system::VOID_CAPACITY,
        }
    }

    #[cfg(test)]
    pub(crate) fn hand_for_test(&mut self, seat: Seat) -> &mut SetupHand {
        self.hand_mut(seat)
    }

    fn current(&self) -> Seat {
        self.queue[self.next]
    }

    fn hand(&self, seat: Seat) -> &SetupHand {
        &self.hands[seat.index()]
    }

    fn hand_mut(&mut self, seat: Seat) -> &mut SetupHand {
        &mut self.hands[seat.index()]
    }

    /// Следующий ход выкладки.
    fn advance(&mut self) {
        self.next += 1;
        self.stage = if self.systems_done() {
            Stage::Storms
        } else {
            Stage::Tile
        };
    }

    fn requests_for(&self, content: &Content, state: &GameState) -> Option<DecisionRequest> {
        let (seat, kind, options) = match &self.stage {
            Stage::Deal | Stage::Finished => return None,
            Stage::Tile => {
                let seat = self.current();
                let hand = self.hand(seat);
                let options = hand
                    .tiles
                    .iter()
                    .map(|tile| Command::SetupTile { tile: tile.clone() })
                    .collect();
                (
                    seat,
                    DecisionKind::SetupTile {
                        number: hand.placed + 1,
                    },
                    options,
                )
            }
            Stage::Cell { tile } => (
                self.current(),
                DecisionKind::SetupCell { tile: tile.clone() },
                legal_cells(state)
                    .into_iter()
                    .map(|pos| Command::SetupCell { x: pos.x, y: pos.y })
                    .collect(),
            ),
            Stage::Orientation { tile, pos } => {
                let options = orientations();
                let def = content
                    .systems()
                    .tile(tile)
                    .expect("tiles on hands are in the catalog");
                let layouts = options
                    .iter()
                    .map(|option| match option {
                        Command::SetupOrientation { side, rotation } => {
                            def.side(*side).rotated(*rotation)
                        }
                        _ => unreachable!("only orientations"),
                    })
                    .collect();
                (
                    self.current(),
                    DecisionKind::SetupOrientation {
                        tile: tile.clone(),
                        x: pos.x,
                        y: pos.y,
                        layouts,
                    },
                    options,
                )
            }
            Stage::Forces { system } => {
                let seat = self.current();
                let last = self.hand(seat).tiles.is_empty();
                let mut options = force_options(content, state, self.hand(seat), *system);
                if !last {
                    options.push(Command::Done);
                }
                (
                    seat,
                    DecisionKind::SetupForces {
                        system: *system,
                        last,
                    },
                    options,
                )
            }
            Stage::Objectives { system } => {
                let seat = self.current();
                (
                    seat,
                    DecisionKind::SetupObjective { system: *system },
                    objective_options(state, self.hand(seat), *system),
                )
            }
            Stage::Storms => {
                let seat = self.storms[self.next_storm];
                (seat, DecisionKind::SetupStorm, storm_options(state))
            }
        };
        Some(DecisionRequest {
            seat,
            kind,
            options,
        })
    }

    fn place_objective(&mut self, ctx: &mut Ctx<'_>, seat: Seat, owner: Seat, area: AreaId) {
        let held = self
            .hand_mut(seat)
            .objectives
            .get_mut(&owner)
            .expect("option exists only for a held token");
        *held -= 1;
        ctx.state.objectives.push(ObjectiveToken { owner, area });
        ctx.emit(EventKind::ObjectivePlaced { seat, owner, area });
    }
}

/// Клетки, куда можно положить следующую систему: рядом стороной с уже лежащей, свободные
/// и не выводящие поле за предельный размер. Первая система ложится в начало координат.
pub fn legal_cells(state: &GameState) -> Vec<GridPos> {
    let board = state.board();
    if board.systems().is_empty() {
        return vec![SETUP_ORIGIN];
    }
    let (short, long) = board_limits(state.players().len());
    let mut cells: Vec<GridPos> = board
        .systems()
        .iter()
        .flat_map(|system| {
            crate::system::Edge::ALL
                .into_iter()
                .filter_map(move |edge| system.pos.step(edge))
        })
        .filter(|&pos| board.system_at(pos).is_none())
        .filter(|&pos| {
            let (width, height) = board.extent_with(Some(pos));
            width.min(height) <= short && width.max(height) <= long
        })
        .collect();
    cells.sort();
    cells.dedup();
    cells
}

fn orientations() -> Vec<Command> {
    [Side::A, Side::B]
        .into_iter()
        .flat_map(|side| (0..4).map(move |rotation| Command::SetupOrientation { side, rotation }))
        .collect()
}

/// Куда можно поставить ещё одну фигуру стартовых сил в системе: отряд в область своего
/// вида, пока не превышена вместимость, постройку на мир без построек.
fn force_options(
    content: &Content,
    state: &GameState,
    hand: &SetupHand,
    system: SystemId,
) -> Vec<Command> {
    let seat = hand.seat;
    let faction = faction_of(content, state, seat);
    let board = state.board();
    let mut options = Vec::new();
    for (unit, _) in hand.units.iter().filter(|&(_, &n)| n > 0) {
        let class = faction.unit(unit).expect("starting units exist").class;
        for area in board.areas_of(system) {
            let fits_kind = area.is_void() == (class == UnitClass::Ship);
            let room = state.pieces().unit_count(seat, area.id)
                < usize::from(modifiers::unit_capacity(state, seat, area.id));
            if fits_kind && room {
                options.push(Command::SetupUnit {
                    unit: unit.clone(),
                    area: area.id,
                });
            }
        }
    }
    for (&structure, _) in hand.structures.iter().filter(|&(_, &n)| n > 0) {
        for area in board.areas_of(system).filter(|area| area.is_world()) {
            if state.pieces().structures_in(area.id).next().is_none() {
                options.push(Command::SetupStructure {
                    structure,
                    area: area.id,
                });
            }
        }
    }
    options
}

/// Чьи жетоны цели можно положить на свободные места для цели системы. Нельзя класть два
/// жетона одной фракции в одну систему и жетон фракции, если на руках больше жетонов другой.
fn objective_options(state: &GameState, hand: &SetupHand, system: SystemId) -> Vec<Command> {
    let board = state.board();
    let most = hand.objectives.values().copied().max().unwrap_or(0);
    if most == 0 {
        return Vec::new();
    }
    let in_system = |owner: Seat| {
        state
            .objectives()
            .iter()
            .any(|token| token.owner == owner && board.area(token.area).system == system)
    };
    let owners: Vec<Seat> = hand
        .objectives
        .iter()
        .filter(|&(&owner, &count)| count == most && !in_system(owner))
        .map(|(&owner, _)| owner)
        .collect();
    let spots: Vec<AreaId> = board
        .areas_of(system)
        .filter(|area| area.world().is_some_and(|world| world.objective))
        .filter(|area| !state.objectives().iter().any(|t| t.area == area.id))
        .map(|area| area.id)
        .collect();
    spots
        .into_iter()
        .flat_map(|area| {
            owners
                .iter()
                .map(move |&owner| Command::SetupObjective { owner, area })
        })
        .collect()
}

/// Свободные стороны систем, включая внешний край поля.
fn storm_options(state: &GameState) -> Vec<Command> {
    let board = state.board();
    board
        .borders()
        .into_iter()
        .filter(|&border| !board.has_storm(border))
        .map(|border: Border| Command::SetupStorm { border })
        .collect()
}

impl Step for SetupFrame {
    fn run(&mut self, ctx: &mut Ctx<'_>) -> Flow {
        loop {
            match self.stage.clone() {
                Stage::Deal => {
                    ctx.state.phase = Phase::Setup;
                    ctx.emit(EventKind::PhaseStarted {
                        phase: Phase::Setup,
                    });
                    for seat in ctx.state.turn_order() {
                        let tiles = self.hand(seat).tiles.clone();
                        ctx.emit(EventKind::SystemsDealt { seat, tiles });
                    }
                    self.stage = Stage::Tile;
                }
                Stage::Tile => {
                    let hand = self.hand(self.current());
                    match hand.tiles.as_slice() {
                        [only] => {
                            self.stage = Stage::Cell { tile: only.clone() };
                        }
                        _ => return Flow::Await,
                    }
                }
                Stage::Cell { tile } => match legal_cells(ctx.state).as_slice() {
                    [only] => self.stage = Stage::Orientation { tile, pos: *only },
                    [] => unreachable!("a connected board within limits always has a free cell"),
                    _ => return Flow::Await,
                },
                Stage::Orientation { .. } | Stage::Storms => return Flow::Await,
                Stage::Forces { system } => {
                    let seat = self.current();
                    let hand = self.hand(seat);
                    if force_options(ctx.content, ctx.state, hand, system).is_empty() {
                        if hand.tiles.is_empty() && hand.forces_left() {
                            return_forces(ctx, self.hand_mut(seat));
                        }
                        self.stage = Stage::Objectives { system };
                        continue;
                    }
                    return Flow::Await;
                }
                Stage::Objectives { system } => {
                    let seat = self.current();
                    let options = objective_options(ctx.state, self.hand(seat), system);
                    match options.as_slice() {
                        [] => {
                            if self.hand(seat).tiles.is_empty() {
                                let hand = &mut self.hands[seat.index()];
                                for (owner, count) in return_objectives(ctx, hand) {
                                    *self.returned.entry(owner).or_default() += count;
                                }
                            }
                            self.advance();
                        }
                        [Command::SetupObjective { owner, area }] => {
                            let (owner, area) = (*owner, *area);
                            self.place_objective(ctx, seat, owner, area);
                        }
                        _ => return Flow::Await,
                    }
                }
                Stage::Finished => {
                    if self.next_storm >= self.storms.len() {
                        ctx.emit(EventKind::SetupFinished);
                        return Flow::Done(FrameResult::Finished);
                    }
                    unreachable!("setup finishes after the last storm");
                }
            }
        }
    }

    fn requests(&self, content: &Content, state: &GameState) -> Vec<DecisionRequest> {
        self.requests_for(content, state).into_iter().collect()
    }

    fn answer(&mut self, ctx: &mut Ctx<'_>, seat: Seat, command: Command) {
        match (self.stage.clone(), command) {
            (Stage::Tile, Command::SetupTile { tile }) => self.stage = Stage::Cell { tile },
            (Stage::Cell { tile }, Command::SetupCell { x, y }) => {
                self.stage = Stage::Orientation {
                    tile,
                    pos: GridPos { x, y },
                };
            }
            (Stage::Orientation { tile, pos }, Command::SetupOrientation { side, rotation }) => {
                let def = ctx
                    .content
                    .systems()
                    .tile(&tile)
                    .expect("tiles in hand exist");
                let system = ctx.state.board.add_system(&Placement {
                    tile: def,
                    side,
                    rotation,
                    pos,
                });
                let hand = self.hand_mut(seat);
                hand.tiles.retain(|held| *held != tile);
                hand.placed += 1;
                ctx.emit(EventKind::SystemPlaced {
                    seat,
                    system,
                    tile,
                    side,
                    rotation,
                    x: pos.x,
                    y: pos.y,
                });
                self.stage = Stage::Forces { system };
            }
            (Stage::Forces { .. }, Command::SetupUnit { unit, area }) => {
                let class = ctx.faction(seat).unit(&unit).expect("starting unit").class;
                let left = self
                    .hand_mut(seat)
                    .units
                    .get_mut(&unit)
                    .expect("option exists only for a unit in hand");
                *left -= 1;
                let id = ctx.state.pieces.add_unit(seat, &unit, class, area);
                ctx.emit(EventKind::UnitPlaced {
                    seat,
                    unit: id,
                    kind: unit,
                    area,
                    source: PlacementSource::Setup,
                });
            }
            (Stage::Forces { .. }, Command::SetupStructure { structure, area }) => {
                let left = self
                    .hand_mut(seat)
                    .structures
                    .get_mut(&structure)
                    .expect("option exists only for a structure in hand");
                *left -= 1;
                let id = ctx.state.pieces.add_structure(seat, structure, area);
                ctx.emit(EventKind::StructurePlaced {
                    seat,
                    structure: id,
                    kind: structure,
                    area,
                });
            }
            (Stage::Forces { system }, Command::Done) => {
                self.stage = Stage::Objectives { system };
            }
            (Stage::Objectives { .. }, Command::SetupObjective { owner, area }) => {
                self.place_objective(ctx, seat, owner, area);
            }
            (Stage::Storms, Command::SetupStorm { border }) => {
                ctx.state.board.place_storm(border);
                ctx.emit(EventKind::StormPlaced { seat, border });
                self.next_storm += 1;
                if self.next_storm >= self.storms.len() {
                    self.stage = Stage::Finished;
                }
            }
            (stage, command) => unreachable!("setup stage {stage:?} got {command:?}"),
        }
    }
}

/// Стартовые силы, которым не нашлось места на последней системе, уходят в запас
/// (трактовка 45).
fn return_forces(ctx: &mut Ctx<'_>, hand: &mut SetupHand) {
    let mut units = Vec::new();
    for (unit, count) in &mut hand.units {
        units.extend(std::iter::repeat_n(unit.clone(), usize::from(*count)));
        *count = 0;
    }
    let mut structures = Vec::new();
    for (&kind, count) in &mut hand.structures {
        structures.extend(std::iter::repeat_n(kind, usize::from(*count)));
        *count = 0;
    }
    ctx.emit(EventKind::ForcesReturned {
        seat: hand.seat,
        units,
        structures,
    });
}

/// Жетоны целей, которые игрок не смог положить ни на одну свою систему, уходят из партии
/// (трактовка 46).
fn return_objectives(ctx: &mut Ctx<'_>, hand: &mut SetupHand) -> Vec<(Seat, u8)> {
    let mut returned = Vec::new();
    for (&owner, count) in &mut hand.objectives {
        if *count > 0 {
            ctx.emit(EventKind::ObjectivesReturned {
                seat: hand.seat,
                owner,
                count: *count,
            });
            returned.push((owner, *count));
            *count = 0;
        }
    }
    returned
}
