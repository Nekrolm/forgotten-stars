//! Полная процедура подготовки партии: раздача систем, выкладка в пределах поля, стартовые
//! силы, жетоны целей с двумя ограничениями, штормы в обратном порядке, переход к первому
//! раунду. Правила в разделе «Подготовка партии» `docs/rules-model.md`.

use std::collections::BTreeMap;

use crate::board::{Border, GridPos};
use crate::decision::{Command, DecisionKind};
use crate::event::{EventKind, PlacementSource};
use crate::flow::SETUP_ORIGIN;
use crate::pieces::StructureKind;
use crate::player::Seat;
use crate::round::Phase;
use crate::system::Side;
use crate::testkit::{Scenario, kinds};

const FOUR: [&str; 4] = ["wardens", "choir", "remnant", "clans"];

fn tile(id: &str) -> Command {
    Command::SetupTile { tile: id.into() }
}

fn cell(x: u8, y: u8) -> Command {
    Command::SetupCell { x, y }
}

fn upright() -> Command {
    Command::SetupOrientation {
        side: Side::A,
        rotation: 0,
    }
}

/// Задать системы на руках игроков, чтобы позиция не зависела от раздачи.
fn deal(scenario: &mut Scenario, hands: &[(Seat, &[&str])]) {
    for &(seat, tiles) in hands {
        scenario.setup_hand_mut(seat).tiles = tiles.iter().map(|&t| t.to_owned()).collect();
    }
}

/// Ход выкладки: выбрать систему (если спрашивают), клетку (если спрашивают), положить её
/// стороной a без поворота, затем закончить силы и разложить цели первыми вариантами.
fn place(scenario: &mut Scenario, seat: Seat, id: &str, at: GridPos) -> Vec<EventKind> {
    let mut events = Vec::new();
    if scenario.awaits(seat, |k| matches!(k, DecisionKind::SetupTile { .. })) {
        events.extend(kinds(&scenario.play(seat, tile(id))));
    }
    if scenario.awaits(seat, |k| matches!(k, DecisionKind::SetupCell { .. })) {
        events.extend(kinds(&scenario.play(seat, cell(at.x, at.y))));
    }
    events.extend(kinds(&scenario.play(seat, upright())));
    finish_turn(scenario, seat, &mut events);
    events
}

/// Закончить ход выкладки: силы — `Done` или первые варианты, цели — первые варианты.
fn finish_turn(scenario: &mut Scenario, seat: Seat, events: &mut Vec<EventKind>) {
    loop {
        let Some(request) = scenario.pending().for_seat(seat).cloned() else {
            return;
        };
        let command = match request.kind {
            DecisionKind::SetupForces { .. } if request.options.contains(&Command::Done) => {
                Command::Done
            }
            DecisionKind::SetupForces { .. } | DecisionKind::SetupObjective { .. } => {
                request.options[0].clone()
            }
            _ => return,
        };
        events.extend(kinds(&scenario.play(seat, command)));
    }
}

fn at(x: u8, y: u8) -> GridPos {
    GridPos { x, y }
}

fn cells(scenario: &Scenario, seat: Seat) -> Vec<GridPos> {
    scenario
        .options(seat)
        .into_iter()
        .map(|option| match option {
            Command::SetupCell { x, y } => at(x, y),
            other => panic!("not a cell: {other:?}"),
        })
        .collect()
}

#[test]
fn each_player_gets_the_home_system_two_neutrals_and_two_tokens_of_each_opponent() {
    let scenario = Scenario::full(&FOUR[..3], Seat(1), 7);
    let view = scenario.game.view(Seat(0));
    assert_eq!(view.phase, Phase::Setup);
    assert!(view.board.systems().is_empty());
    let setup = view.setup.expect("setup in progress");
    assert_eq!(setup.limits, (3, 3));
    assert_eq!(setup.placing, Some(Seat(1)));
    let mut neutrals = Vec::new();
    for hand in &setup.hands {
        let faction = &view.players[hand.seat.index()].faction;
        assert_eq!(hand.tiles.len(), 3);
        assert_eq!(hand.tiles[0], format!("home-{faction}"));
        neutrals.extend(hand.tiles[1..].iter().cloned());
        let others: BTreeMap<Seat, u8> = (0..3)
            .map(Seat)
            .filter(|&s| s != hand.seat)
            .map(|s| (s, 2))
            .collect();
        assert_eq!(hand.objectives, others);
        assert!(hand.units.values().sum::<u8>() > 0);
    }
    neutrals.sort();
    neutrals.dedup();
    assert_eq!(neutrals.len(), 6, "neutral systems are dealt once");
    assert!(neutrals.iter().all(|t| t.starts_with('n')));
    // Описания всех систем на руках приходят в виде партии.
    assert_eq!(setup.tiles.len(), 9);
}

#[test]
fn the_deal_is_random_but_follows_the_seed() {
    let tiles = |seed| {
        let scenario = Scenario::full(&FOUR, Seat(0), seed);
        scenario.game.view(Seat(0)).setup.unwrap().hands
    };
    assert_eq!(tiles(3), tiles(3));
    assert!((4..10).any(|seed| tiles(seed) != tiles(3)));
}

#[test]
fn the_first_system_lies_at_the_origin_and_the_next_must_touch_a_side() {
    let mut scenario = Scenario::full(&FOUR[..2], Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["home-wardens", "n01", "n02"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
        ],
    );
    let request = scenario.request(Seat(0));
    assert_eq!(request.kind, DecisionKind::SetupTile { number: 1 });
    assert_eq!(request.options.len(), 3);
    // Клетка единственная: её не спрашивают.
    scenario.play(Seat(0), tile("n01"));
    let request = scenario.request(Seat(0));
    let DecisionKind::SetupOrientation {
        tile: asked,
        x,
        y,
        layouts,
    } = &request.kind
    else {
        panic!("expected an orientation, got {:?}", request.kind);
    };
    assert_eq!(
        (asked.as_str(), *x, *y),
        ("n01", SETUP_ORIGIN.x, SETUP_ORIGIN.y)
    );
    // Любая сторона и любой поворот.
    assert_eq!(request.options.len(), 8);
    // Предпросмотр каждого варианта совпадает с тем, как система ляжет на поле.
    assert_eq!(layouts.len(), 8);
    let b3 = request
        .options
        .iter()
        .position(|o| {
            *o == Command::SetupOrientation {
                side: Side::B,
                rotation: 3,
            }
        })
        .unwrap();
    let preview = layouts[b3].clone();
    let events = kinds(&scenario.play(
        Seat(0),
        Command::SetupOrientation {
            side: Side::B,
            rotation: 3,
        },
    ));
    assert!(events.contains(&EventKind::SystemPlaced {
        seat: Seat(0),
        system: crate::board::SystemId(0),
        tile: "n01".into(),
        side: Side::B,
        rotation: 3,
        x: 3,
        y: 3
    }));
    let placed = &scenario.state().board().systems()[0];
    assert_eq!((placed.side, placed.rotation), (Side::B, 3));
    for area in scenario.state().board().areas_of(placed.id) {
        assert_eq!(&area.def, preview.area(area.quadrant));
    }
    // Вторая система — только рядом стороной, не по диагонали.
    let mut events = Vec::new();
    finish_turn(&mut scenario, Seat(0), &mut events);
    scenario.play(Seat(1), tile("n03"));
    assert_eq!(
        cells(&scenario, Seat(1)),
        [at(2, 3), at(3, 2), at(3, 4), at(4, 3)]
    );
}

#[test]
fn a_two_player_board_stays_within_three_by_two() {
    let mut scenario = Scenario::full(&FOUR[..2], Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["home-wardens", "n01", "n02"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
        ],
    );
    place(&mut scenario, Seat(0), "n01", at(3, 3));
    place(&mut scenario, Seat(1), "n03", at(4, 3));
    scenario.play(Seat(0), tile("n02"));
    // Ряд из трёх: четвёртой в ряд не бывать, поле не длиннее трёх.
    assert!(cells(&scenario, Seat(0)).contains(&at(5, 3)));
    scenario.play(Seat(0), cell(5, 3));
    scenario.play(Seat(0), upright());
    let mut events = Vec::new();
    finish_turn(&mut scenario, Seat(0), &mut events);
    scenario.play(Seat(1), tile("n04"));
    let options = cells(&scenario, Seat(1));
    assert!(!options.contains(&at(2, 3)) && !options.contains(&at(6, 3)));
    assert!(options.contains(&at(3, 2)) && options.contains(&at(4, 4)));
    scenario.play(Seat(1), cell(4, 4));
    scenario.play(Seat(1), upright());
    finish_turn(&mut scenario, Seat(1), &mut events);
    // Второй ряд начат снизу: сверху класть уже нельзя, поле не выше двух. Система
    // на руке одна, её не спрашивают.
    let options = cells(&scenario, Seat(0));
    assert_eq!(options, [at(3, 4), at(5, 4)]);
}

#[test]
fn the_long_side_of_a_four_player_board_is_fixed_by_the_fourth_system_in_a_row() {
    let mut scenario = Scenario::full(&FOUR, Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["home-wardens", "n01", "n02"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
            (Seat(2), &["home-remnant", "n05", "n06"]),
            (Seat(3), &["home-clans", "n07", "n08"]),
        ],
    );
    place(&mut scenario, Seat(0), "n01", at(3, 3));
    place(&mut scenario, Seat(1), "n03", at(4, 3));
    place(&mut scenario, Seat(2), "n05", at(5, 3));
    scenario.play(Seat(3), tile("n07"));
    // Три в ряд: поле может стать и шире, и выше; три в столбец ещё не лежат.
    let options = cells(&scenario, Seat(3));
    assert!(options.contains(&at(2, 3)) && options.contains(&at(6, 3)));
    scenario.play(Seat(3), cell(6, 3));
    scenario.play(Seat(3), upright());
    let mut events = Vec::new();
    finish_turn(&mut scenario, Seat(3), &mut events);
    // Четвёртая в ряд: поле четыре в ширину, пятой в ряд не бывать, в высоту до трёх.
    scenario.play(Seat(0), tile("n02"));
    let options = cells(&scenario, Seat(0));
    assert!(!options.contains(&at(2, 3)) && !options.contains(&at(7, 3)));
    assert!(options.contains(&at(3, 2)) && options.contains(&at(6, 4)));
    scenario.play(Seat(0), cell(3, 2));
    scenario.play(Seat(0), upright());
    finish_turn(&mut scenario, Seat(0), &mut events);
    place(&mut scenario, Seat(1), "n04", at(3, 4));
    // Три ряда заняты: выше или ниже класть нельзя.
    scenario.play(Seat(2), tile("n06"));
    let options = cells(&scenario, Seat(2));
    assert!(options.iter().all(|pos| (2..=4).contains(&pos.y)));
    assert!(!options.contains(&at(3, 1)) && !options.contains(&at(3, 5)));
}

#[test]
fn a_four_player_board_may_also_grow_four_high() {
    let mut scenario = Scenario::full(&FOUR, Seat(0), 1);
    for (seat, y) in [(0, 3), (1, 4), (2, 5)] {
        let held = scenario.setup_hand_mut(Seat(seat)).tiles[1].clone();
        place(&mut scenario, Seat(seat), &held, at(3, y));
    }
    let held = scenario.setup_hand_mut(Seat(3)).tiles[1].clone();
    scenario.play(Seat(3), tile(&held));
    assert!(cells(&scenario, Seat(3)).contains(&at(3, 6)));
    scenario.play(Seat(3), cell(3, 6));
    scenario.play(Seat(3), upright());
    let mut events = Vec::new();
    finish_turn(&mut scenario, Seat(3), &mut events);
    let held = scenario.setup_hand_mut(Seat(0)).tiles[1].clone();
    scenario.play(Seat(0), tile(&held));
    let options = cells(&scenario, Seat(0));
    assert!(!options.contains(&at(3, 2)) && !options.contains(&at(3, 7)));
    assert!(options.contains(&at(2, 3)) && options.contains(&at(4, 6)));
}

#[test]
fn starting_forces_go_unit_by_unit_within_capacity_and_the_last_system_takes_the_rest() {
    let mut scenario = Scenario::full(&FOUR[..2], Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["n01", "n02", "home-wardens"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
        ],
    );
    scenario.play(Seat(0), tile("n01"));
    scenario.play(Seat(0), upright());
    let request = scenario.request(Seat(0));
    let system = crate::board::SystemId(0);
    assert_eq!(
        request.kind,
        DecisionKind::SetupForces {
            system,
            last: false
        }
    );
    let ioskara = scenario.world("ioskara");
    let jurmund = scenario.world("jurmund");
    // Наземные отряды на миры, корабль в пустоты, фабрика на мир; можно ничего не ставить.
    let ships: Vec<_> = request
        .options
        .iter()
        .filter(|o| matches!(o, Command::SetupUnit { unit, .. } if unit == "lantern_frigate"))
        .collect();
    assert_eq!(ships.len(), 2);
    assert!(request.options.contains(&Command::SetupStructure {
        structure: StructureKind::Factory,
        area: ioskara
    }));
    assert!(request.options.contains(&Command::Done));
    // Вместимость мира 2: третьего отряда туда не поставить.
    for _ in 0..2 {
        let events = kinds(&scenario.play(
            Seat(0),
            Command::SetupUnit {
                unit: "watcher".into(),
                area: jurmund,
            },
        ));
        assert!(events.iter().any(|e| matches!(
            e,
            EventKind::UnitPlaced {
                source: PlacementSource::Setup,
                ..
            }
        )));
    }
    assert!(
        !scenario
            .options(Seat(0))
            .iter()
            .any(|o| matches!(o, Command::SetupUnit { area, .. } if *area == jurmund))
    );
    let events = kinds(&scenario.play(
        Seat(0),
        Command::SetupStructure {
            structure: StructureKind::Factory,
            area: ioskara,
        },
    ));
    assert!(events.iter().any(|e| matches!(
        e,
        EventKind::StructurePlaced {
            kind: StructureKind::Factory,
            ..
        }
    )));
    // На мире одна постройка.
    assert!(
        !scenario
            .options(Seat(0))
            .iter()
            .any(|o| matches!(o, Command::SetupStructure { .. }))
    );
    scenario.play(Seat(0), Command::Done);
    let mut events = Vec::new();
    finish_turn(&mut scenario, Seat(0), &mut events);
    place(&mut scenario, Seat(1), "home-choir", at(4, 3));
    place(&mut scenario, Seat(0), "n02", at(2, 3));
    place(&mut scenario, Seat(1), "n03", at(2, 4));
    // Последняя система Стражей: всё оставшееся выставляется, отказаться нельзя.
    scenario.play(Seat(0), cell(3, 4));
    scenario.play(Seat(0), upright());
    let request = scenario.request(Seat(0));
    assert!(matches!(
        request.kind,
        DecisionKind::SetupForces { last: true, .. }
    ));
    assert!(!request.options.contains(&Command::Done));
    while scenario.awaits(Seat(0), |k| matches!(k, DecisionKind::SetupForces { .. })) {
        let option = scenario.options(Seat(0))[0].clone();
        scenario.play(Seat(0), option);
    }
    let hand = scenario.setup_hand_mut(Seat(0)).clone();
    assert!(hand.units.values().all(|&n| n == 0));
    let on_board = scenario
        .state()
        .pieces()
        .units()
        .filter(|u| u.owner == Seat(0))
        .count();
    assert_eq!(on_board, 6);
}

#[test]
fn forces_that_do_not_fit_on_the_last_system_return_to_the_supply() {
    let mut scenario = Scenario::full(&FOUR[..2], Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["n02"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
        ],
    );
    // Последняя система игрока, сторона b: миры вместимостью 1 и 3, наземных отрядов пять.
    scenario.setup_hand_mut(Seat(0)).placed = 2;
    scenario.play(Seat(0), tile("n02"));
    scenario.play(
        Seat(0),
        Command::SetupOrientation {
            side: Side::B,
            rotation: 0,
        },
    );
    let mut events = Vec::new();
    while scenario.awaits(Seat(0), |k| matches!(k, DecisionKind::SetupForces { .. })) {
        let option = scenario.options(Seat(0))[0].clone();
        events.extend(kinds(&scenario.play(Seat(0), option)));
    }
    let returned = events
        .iter()
        .find_map(|e| match e {
            EventKind::ForcesReturned { units, .. } => Some(units.clone()),
            _ => None,
        })
        .expect("leftovers return");
    assert_eq!(returned.len(), 1);
    assert!(
        scenario
            .setup_hand_mut(Seat(0))
            .units
            .values()
            .all(|&n| n == 0)
    );
}

#[test]
fn objective_tokens_follow_both_restrictions() {
    let mut scenario = Scenario::full(&FOUR, Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["home-wardens", "n01", "n02"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
            (Seat(2), &["home-remnant", "n05", "n06"]),
            (Seat(3), &["home-clans", "n07", "n08"]),
        ],
    );
    scenario.play(Seat(0), tile("n01"));
    scenario.play(Seat(0), upright());
    scenario.play(Seat(0), Command::Done);
    let ioskara = scenario.world("ioskara");
    let jurmund = scenario.world("jurmund");
    let request = scenario.request(Seat(0));
    assert_eq!(
        request.kind,
        DecisionKind::SetupObjective {
            system: crate::board::SystemId(0)
        }
    );
    // Два места, по два жетона каждого из трёх соперников: шесть вариантов.
    assert_eq!(request.options.len(), 6);
    let events = kinds(&scenario.play(
        Seat(0),
        Command::SetupObjective {
            owner: Seat(1),
            area: ioskara,
        },
    ));
    assert!(events.contains(&EventKind::ObjectivePlaced {
        seat: Seat(0),
        owner: Seat(1),
        area: ioskara
    }));
    // Второй жетон того же соперника в эту систему нельзя, а у него теперь и меньше на руках.
    assert_eq!(
        scenario.options(Seat(0)),
        [
            Command::SetupObjective {
                owner: Seat(2),
                area: jurmund
            },
            Command::SetupObjective {
                owner: Seat(3),
                area: jurmund
            }
        ]
    );
    scenario.play(
        Seat(0),
        Command::SetupObjective {
            owner: Seat(2),
            area: jurmund,
        },
    );
    for seat in 1..4 {
        let held = scenario.setup_hand_mut(Seat(seat)).tiles[1].clone();
        let x = 3 + seat;
        place(&mut scenario, Seat(seat), &held, at(x, 3));
    }
    // На руках 1, 1 и 2: класть можно только жетон, которого больше всего.
    scenario.play(Seat(0), tile("n02"));
    scenario.play(Seat(0), cell(3, 4));
    scenario.play(Seat(0), upright());
    scenario.play(Seat(0), Command::Done);
    let options = scenario.options(Seat(0));
    assert_eq!(options.len(), 2);
    assert!(
        options
            .iter()
            .all(|o| matches!(o, Command::SetupObjective { owner: Seat(3), .. }))
    );
    let first = options[0].clone();
    scenario.play(Seat(0), first);
    // Теперь у всех по одному, но клановый жетон в этой системе уже лежит.
    let options = scenario.options(Seat(0));
    assert!(
        options
            .iter()
            .all(|o| !matches!(o, Command::SetupObjective { owner: Seat(3), .. }))
    );
    assert_eq!(options.len(), 2);
}

#[test]
fn in_a_duel_one_token_per_system_and_the_second_spot_stays_empty() {
    let mut scenario = Scenario::full(&FOUR[..2], Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["home-wardens", "n01", "n02"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
        ],
    );
    scenario.play(Seat(0), tile("n01"));
    scenario.play(Seat(0), upright());
    scenario.play(Seat(0), Command::Done);
    assert_eq!(scenario.options(Seat(0)).len(), 2);
    let first = scenario.options(Seat(0))[0].clone();
    scenario.play(Seat(0), first);
    // Второго жетона того же соперника в эту систему не положить: ход перешёл дальше.
    assert!(scenario.awaits(Seat(1), |k| matches!(k, DecisionKind::SetupTile { .. })));
    assert_eq!(
        scenario.setup_hand_mut(Seat(0)).objectives[&Seat(1)],
        1,
        "one token stays in hand"
    );
}

#[test]
fn a_single_legal_token_is_placed_without_asking() {
    let mut scenario = Scenario::full(&FOUR[..2], Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["home-wardens", "n01", "n02"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
        ],
    );
    // Домашняя система Стражей: места для целей на двух мирах из трёх. Одно место заранее
    // занято, поэтому вариант остаётся один.
    scenario.play(Seat(0), tile("home-wardens"));
    scenario.play(Seat(0), upright());
    let varnketh = scenario.world("varnketh");
    let tirrem = scenario.world("tirrem");
    scenario
        .state_mut()
        .objectives
        .push(crate::state::ObjectiveToken {
            owner: Seat(0),
            area: varnketh,
        });
    let events = kinds(&scenario.play(Seat(0), Command::Done));
    assert!(events.contains(&EventKind::ObjectivePlaced {
        seat: Seat(0),
        owner: Seat(1),
        area: tirrem
    }));
    assert!(scenario.awaits(Seat(1), |k| matches!(k, DecisionKind::SetupTile { .. })));
}

#[test]
fn tokens_that_fit_nowhere_leave_the_game() {
    let mut scenario = Scenario::full(&FOUR[..2], Seat(0), 1);
    deal(
        &mut scenario,
        &[
            (Seat(0), &["n01"]),
            (Seat(1), &["home-choir", "n03", "n04"]),
        ],
    );
    scenario.setup_hand_mut(Seat(0)).placed = 2;
    scenario.setup_hand_mut(Seat(0)).objectives = BTreeMap::from([(Seat(1), 3)]);
    scenario.play(Seat(0), tile("n01"));
    scenario.play(Seat(0), upright());
    let mut events = Vec::new();
    while scenario.awaits(Seat(0), |k| matches!(k, DecisionKind::SetupForces { .. })) {
        let option = scenario.options(Seat(0))[0].clone();
        events.extend(kinds(&scenario.play(Seat(0), option)));
    }
    finish_turn(&mut scenario, Seat(0), &mut events);
    assert!(events.contains(&EventKind::ObjectivesReturned {
        seat: Seat(0),
        owner: Seat(1),
        count: 2
    }));
}

#[test]
fn storms_go_from_the_last_placer_anticlockwise_on_any_free_side() {
    let mut scenario = Scenario::full(&FOUR[..3], Seat(1), 2);
    // Выкладка: первый игрок места 1, затем 2 и 0, трижды.
    let order = [Seat(1), Seat(2), Seat(0)];
    let mut placed = 0;
    while placed < 9 {
        let seat = order[placed % 3];
        let request = scenario.request(seat);
        assert!(matches!(
            request.kind,
            DecisionKind::SetupTile { .. }
                | DecisionKind::SetupCell { .. }
                | DecisionKind::SetupOrientation { .. }
        ));
        let mut events = Vec::new();
        if matches!(request.kind, DecisionKind::SetupTile { .. }) {
            events.extend(kinds(&scenario.play(seat, request.options[0].clone())));
        }
        if scenario.awaits(seat, |k| matches!(k, DecisionKind::SetupCell { .. })) {
            let first = scenario.options(seat)[0].clone();
            scenario.play(seat, first);
        }
        scenario.play(seat, upright());
        finish_turn(&mut scenario, seat, &mut events);
        placed += 1;
    }
    let board_sides = scenario.state().board().borders().len();
    // Последнюю систему выложил игрок места 0; против часовой стрелки — 0, 2, 1.
    for (index, seat) in [Seat(0), Seat(2), Seat(1)].into_iter().enumerate() {
        let request = scenario.request(seat);
        assert_eq!(request.kind, DecisionKind::SetupStorm);
        assert_eq!(request.options.len(), board_sides - index);
        // Внешний край поля тоже годится.
        let outer = request
            .options
            .iter()
            .find(|o| {
                matches!(
                    o,
                    Command::SetupStorm {
                        border: Border::Horizontal { y: 2, .. }
                    }
                )
            })
            .or_else(|| request.options.first())
            .cloned()
            .unwrap();
        let events = kinds(&scenario.play(seat, outer.clone()));
        let Command::SetupStorm { border } = outer else {
            unreachable!()
        };
        assert!(events.contains(&EventKind::StormPlaced { seat, border }));
        if index < 2 {
            assert!(!scenario.options(scenario.request_seat()).contains(&outer));
        } else {
            assert!(events.contains(&EventKind::SetupFinished));
            assert!(events.contains(&EventKind::RoundStarted { round: 1 }));
        }
    }
    assert_eq!(scenario.state().board().storms().len(), 3);
    assert_eq!(scenario.state().phase(), Phase::Planning);
    assert!(scenario.awaits(Seat(1), |k| matches!(k, DecisionKind::PlaceOrder { .. })));
    assert!(scenario.game.view(Seat(0)).setup.is_none());
    // Каждый игрок выставил стартовые силы, все чужие цели на поле.
    for seat in 0..3 {
        let objectives = scenario
            .state()
            .objectives()
            .iter()
            .filter(|t| t.owner == Seat(seat))
            .count();
        assert_eq!(objectives, 4);
    }
    crate::invariants::check(&scenario.game).unwrap();
}

impl Scenario {
    /// Чьё решение ждёт ядро (единственный запрос).
    fn request_seat(&self) -> Seat {
        self.pending().requests()[0].seat
    }
}
