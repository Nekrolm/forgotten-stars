//! Приказ наступления: корабли, наземные отряды, пути, штормы, пределы и вход в бой.

use crate::board::AreaId;
use crate::combat::CombatSetup;
use crate::decision::{Command, DecisionKind};
use crate::event::EventKind;
use crate::modifiers::{Duration, Effect, Modifier, Rule, Source};
use crate::ops::movement::Movement;
use crate::orders::OrderKind;
use crate::pieces::{StructureKind, UnitClass, UnitId};
use crate::system::Quadrant;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

fn advance(scenario: &mut Scenario, tile: &str) {
    let system = scenario.system(tile);
    scenario.reveal(WARDENS, system, OrderKind::Advance);
    scenario.play(WARDENS, Command::Execute);
}

fn mv(unit: UnitId, to: AreaId) -> Command {
    Command::MoveUnit { unit, to }
}

fn offered(scenario: &Scenario, unit: UnitId, to: AreaId) -> bool {
    scenario
        .pending()
        .for_seat(WARDENS)
        .is_some_and(|request| request.options.contains(&mv(unit, to)))
}

fn units_at(scenario: &Scenario, area: AreaId) -> Vec<UnitId> {
    scenario
        .state()
        .pieces()
        .units_in(area)
        .filter(|u| u.owner == WARDENS)
        .map(|u| u.id)
        .collect()
}

#[test]
fn ships_need_no_path_but_must_end_in_the_active_system() {
    let mut scenario = Scenario::duel();
    let frigate = units_at(&scenario, scenario.area("home-wardens", Quadrant::Sw))[0];
    advance(&mut scenario, "n01");
    let n01 = scenario.system("n01");
    let request = scenario.request(WARDENS);
    assert_eq!(request.kind, DecisionKind::MoveShips { system: n01 });
    assert_eq!(
        request.options,
        [
            mv(frigate, scenario.area("n01", Quadrant::Ne)),
            mv(frigate, scenario.area("n01", Quadrant::Sw)),
            Command::Done
        ]
    );
}

#[test]
fn ships_cannot_cross_a_storm_unless_allowed() {
    let mut scenario = Scenario::duel();
    let void = scenario.area("n02", Quadrant::Sw);
    let ship = scenario.unit(WARDENS, "lantern_frigate", void);
    advance(&mut scenario, "n01");
    assert!(!offered(
        &scenario,
        ship,
        scenario.area("n01", Quadrant::Ne)
    ));

    let mut scenario = Scenario::duel();
    let ship = scenario.unit(WARDENS, "lantern_frigate", void);
    scenario.state_mut().modifiers.add(Modifier {
        owner: WARDENS,
        source: Source::Card("test".into()),
        duration: Duration::Order,
        effect: Effect::Allow(Rule::CrossStorm {
            class: Some(UnitClass::Ship),
        }),
    });
    advance(&mut scenario, "n01");
    assert!(offered(&scenario, ship, scenario.area("n01", Quadrant::Ne)));
}

#[test]
fn ships_come_from_one_adjacent_system_only() {
    let mut scenario = Scenario::duel();
    let frigate = units_at(&scenario, scenario.area("home-wardens", Quadrant::Sw))[0];
    let other = scenario.unit(
        WARDENS,
        "lantern_frigate",
        scenario.area("n04", Quadrant::Ne),
    );
    advance(&mut scenario, "n01");
    let target = scenario.area("n01", Quadrant::Ne);
    assert!(offered(&scenario, other, target));
    scenario.play(WARDENS, mv(frigate, target));
    assert!(!offered(&scenario, other, target));
    assert!(
        !offered(&scenario, frigate, scenario.area("n01", Quadrant::Sw)),
        "a unit moves once"
    );
}

#[test]
fn adjacent_world_always_gives_a_path() {
    let mut scenario = Scenario::duel();
    let osselun = scenario.world("osselun");
    let watcher = units_at(&scenario, osselun)[0];
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    assert!(matches!(
        scenario.request(WARDENS).kind,
        DecisionKind::MoveGroundUnits { .. }
    ));
    assert!(offered(&scenario, watcher, scenario.world("ioskara")));
    // Соседний мир — путь напрямую, промежуточных областей нет.
    let events = kinds(&scenario.play(WARDENS, mv(watcher, scenario.world("ioskara"))));
    assert!(events.iter().any(|event| matches!(event,
        EventKind::UnitMoved { unit, via, .. } if *unit == watcher && via.is_empty())));
    // До Юрмунда нет цепочки своих областей.
    assert!(!offered(&scenario, watcher, scenario.world("jurmund")));
}

#[test]
fn ships_carry_ground_units_through_a_friendly_void() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    let jurmund = scenario.world("jurmund");
    let watcher = scenario.unit(WARDENS, "watcher", tirrem);
    let frigate = units_at(&scenario, scenario.area("home-wardens", Quadrant::Sw))[0];
    advance(&mut scenario, "n01");
    // Других кораблей нет: шаг кораблей закончился сам.
    scenario.play(WARDENS, mv(frigate, scenario.area("n01", Quadrant::Sw)));
    assert!(offered(&scenario, watcher, jurmund));
    let events = kinds(&scenario.play(WARDENS, mv(watcher, jurmund)));
    // Событие несёт путь: клиент показывает, как отряд садится на корабль и высаживается.
    let via = events
        .iter()
        .find_map(|event| match event {
            EventKind::UnitMoved { unit, via, .. } if *unit == watcher => Some(via.clone()),
            _ => None,
        })
        .expect("the move is reported");
    assert!(!via.is_empty(), "the path through the void is reported");
    assert!(via.contains(&scenario.area("n01", Quadrant::Sw)));
    assert!(!via.contains(&tirrem) && !via.contains(&jurmund));
    assert_eq!(
        scenario.state().pieces().unit(watcher).unwrap().area,
        jurmund
    );
}

#[test]
fn without_ships_the_void_blocks_the_path() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    let watcher = scenario.unit(WARDENS, "watcher", tirrem);
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    assert!(!offered(&scenario, watcher, scenario.world("jurmund")));
}

#[test]
fn ground_units_come_from_one_adjacent_system_matching_the_ships() {
    let mut scenario = Scenario::duel();
    // Свой корабль в пустоте n01 делает её частью пути из n04.
    scenario.unit(
        WARDENS,
        "lantern_frigate",
        scenario.area("n01", Quadrant::Sw),
    );
    let wyndral = scenario.world("wyndral");
    let southern = scenario.unit(WARDENS, "watcher", wyndral);
    let osselun = scenario.world("osselun");
    let western = units_at(&scenario, osselun)[0];
    let ioskara = scenario.world("ioskara");
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    assert!(offered(&scenario, southern, ioskara));
    assert!(offered(&scenario, western, ioskara));
    scenario.play(WARDENS, mv(western, ioskara));
    assert!(
        !offered(&scenario, southern, ioskara),
        "second adjacent system"
    );

    // Корабли пришли из домашней системы: наземные из n04 идти не могут.
    let mut scenario = Scenario::duel();
    scenario.unit(
        WARDENS,
        "lantern_frigate",
        scenario.area("n01", Quadrant::Sw),
    );
    let southern = scenario.unit(WARDENS, "watcher", wyndral);
    let frigate = units_at(&scenario, scenario.area("home-wardens", Quadrant::Sw))[0];
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, mv(frigate, scenario.area("n01", Quadrant::Ne)));
    scenario.play(WARDENS, Command::Done);
    assert!(!offered(&scenario, southern, ioskara));
}

#[test]
fn world_taken_in_this_advance_is_not_part_of_a_path() {
    let mut scenario = Scenario::duel();
    scenario.unit(
        WARDENS,
        "lantern_frigate",
        scenario.area("n01", Quadrant::Ne),
    );
    let osselun = scenario.world("osselun");
    let varnketh = scenario.world("varnketh");
    let ioskara = scenario.world("ioskara");
    let jurmund = scenario.world("jurmund");
    let first = units_at(&scenario, osselun)[0];
    let second = units_at(&scenario, varnketh)[0];
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    assert!(!offered(&scenario, second, jurmund));
    scenario.play(WARDENS, mv(first, ioskara));
    // Иоскара стала своей только что: пути через неё нет.
    assert!(!offered(&scenario, second, jurmund));

    // Если Иоскара своя с начала движения, путь через неё есть.
    let mut scenario = Scenario::duel();
    scenario.unit(
        WARDENS,
        "lantern_frigate",
        scenario.area("n01", Quadrant::Ne),
    );
    scenario.unit(WARDENS, "watcher", ioskara);
    let second = units_at(&scenario, varnketh)[0];
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    assert!(offered(&scenario, second, jurmund));
}

#[test]
fn storm_blocks_ground_paths() {
    let build = |storm: bool| {
        let mut scenario = Scenario::duel();
        if !storm {
            let n03 = scenario.system("n03");
            let border = scenario
                .state()
                .board()
                .system(n03)
                .pos
                .border(crate::system::Edge::East);
            assert!(scenario.state_mut().board.remove_storm(border));
        }
        let umbrath = scenario.world("umbrath");
        let watcher = scenario.unit(WARDENS, "watcher", umbrath);
        scenario.unit(
            WARDENS,
            "lantern_frigate",
            scenario.area("n04", Quadrant::Sw),
        );
        advance(&mut scenario, "n04");
        if scenario.request(WARDENS).kind
            != (DecisionKind::MoveGroundUnits {
                system: scenario.system("n04"),
            })
        {
            scenario.play(WARDENS, Command::Done);
        }
        (scenario, watcher)
    };
    let (scenario, watcher) = build(false);
    assert!(offered(&scenario, watcher, scenario.world("xerith")));
    let (scenario, watcher) = build(true);
    assert!(!offered(&scenario, watcher, scenario.world("xerith")));
}

#[test]
fn routed_units_cannot_move() {
    let mut scenario = Scenario::duel();
    let osselun = scenario.world("osselun");
    let watcher = units_at(&scenario, osselun)[0];
    scenario
        .state_mut()
        .pieces
        .unit_mut(watcher)
        .unwrap()
        .routed = true;
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    assert!(!offered(&scenario, watcher, scenario.world("ioskara")));
}

#[test]
fn at_most_five_units_end_in_one_area() {
    let mut scenario = Scenario::empty();
    let osselun = scenario.world("osselun");
    let ioskara = scenario.world("ioskara");
    let watchers = scenario.units(WARDENS, "watcher", osselun, 6);
    advance(&mut scenario, "n01");
    for &watcher in &watchers[..5] {
        scenario.play(WARDENS, mv(watcher, ioskara));
    }
    // Шестому идти некуда, наступление закончилось само; лишние сверх вместимости уничтожены.
    assert_eq!(
        scenario.state().pieces().unit(watchers[5]).unwrap().area,
        osselun
    );
    assert_eq!(scenario.state().pieces().unit_count(WARDENS, ioskara), 3);
}

#[test]
fn only_one_area_becomes_contested() {
    let mut scenario = Scenario::duel();
    let ne = scenario.area("n01", Quadrant::Ne);
    let sw = scenario.area("n01", Quadrant::Sw);
    scenario.unit(CHOIR, "herald_corvette", ne);
    scenario.unit(CHOIR, "herald_corvette", sw);
    let home_void = scenario.area("home-wardens", Quadrant::Sw);
    let first = units_at(&scenario, home_void)[0];
    let second = scenario.unit(WARDENS, "lantern_frigate", home_void);
    advance(&mut scenario, "n01");
    assert!(offered(&scenario, first, sw));
    let events = scenario.play(WARDENS, mv(first, ne));
    assert!(kinds(&events).contains(&EventKind::AreaContested {
        area: ne,
        by_advance: true
    }));
    assert!(!offered(&scenario, second, sw));
    assert!(offered(&scenario, second, ne));
}

#[test]
fn contested_area_starts_combat() {
    let mut scenario = Scenario::duel();
    scenario.without_combat_cards();
    let ioskara = scenario.world("ioskara");
    scenario.unit(CHOIR, "novice", ioskara);
    let osselun = scenario.world("osselun");
    let watcher = units_at(&scenario, osselun)
        .into_iter()
        .find(|&id| scenario.state().pieces().unit(id).unwrap().kind == "watcher")
        .unwrap();
    // Равный боевой дух: защитник побеждает, атакующий отступает туда, откуда пришёл.
    scenario.script_dice("dd");
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    scenario.play(WARDENS, mv(watcher, ioskara));
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(events.contains(&EventKind::CombatStarted {
        area: ioskara,
        attacker: WARDENS,
        defender: CHOIR
    }));
    assert!(events.contains(&EventKind::UnitsRetreated {
        seat: WARDENS,
        units: vec![watcher],
        from: ioskara,
        to: osselun
    }));
    assert!(events.contains(&EventKind::CombatEnded {
        area: ioskara,
        winner: CHOIR
    }));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::OrderResolved { .. }))
    );
}

#[test]
fn enemy_bastion_alone_defends_a_world() {
    let mut scenario = Scenario::duel();
    let ioskara = scenario.world("ioskara");
    scenario.structure(CHOIR, StructureKind::Bastion, ioskara);
    let watcher = units_at(&scenario, scenario.world("osselun"))[0];
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    let events = kinds(&scenario.play(WARDENS, mv(watcher, ioskara)));
    assert!(events.contains(&EventKind::AreaContested {
        area: ioskara,
        by_advance: true
    }));
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::CombatStarted { .. }))
    );
}

#[test]
fn combat_setup_remembers_where_attackers_came_from() {
    let mut scenario = Scenario::duel();
    let ioskara = scenario.world("ioskara");
    let osselun = scenario.world("osselun");
    scenario.unit(CHOIR, "novice", ioskara);
    let n01 = scenario.system("n01");
    let moved = units_at(&scenario, osselun)[0];
    let mut movement = Movement::new(WARDENS, n01);
    scenario.state_mut().pieces.unit_mut(moved).unwrap().area = ioskara;
    assert!(movement.record(scenario.state(), moved, osselun, ioskara));
    let setup = CombatSetup::after_advance(scenario.state(), ioskara, &movement);
    assert_eq!((setup.attacker, setup.defender), (WARDENS, CHOIR));
    assert_eq!(setup.origins, [(moved, osselun)]);
    assert!(setup.by_advance);
}

#[test]
fn excess_after_advance_is_destroyed_by_owner_choice() {
    let mut scenario = Scenario::duel();
    let osselun = scenario.world("osselun");
    let ioskara = scenario.world("ioskara");
    scenario.unit(WARDENS, "watcher", osselun);
    advance(&mut scenario, "n01");
    scenario.play(WARDENS, Command::Done);
    for unit in units_at(&scenario, osselun) {
        scenario.play(WARDENS, mv(unit, ioskara));
    }
    let guard = scenario
        .state()
        .pieces()
        .units_in(ioskara)
        .find(|u| u.kind == "plated_guard")
        .unwrap()
        .id;
    scenario.play(WARDENS, Command::Done);
    let request = scenario.request(WARDENS);
    assert_eq!(
        request.kind,
        DecisionKind::DestroyExcess {
            area: ioskara,
            excess: 1
        }
    );
    assert_eq!(request.options.len(), 2, "one watcher and the guard");
    scenario.play(WARDENS, Command::DestroyUnit { unit: guard });
    assert_eq!(scenario.state().pieces().unit_count(WARDENS, ioskara), 3);
    assert!(scenario.state().pieces().unit(guard).is_none());
}
