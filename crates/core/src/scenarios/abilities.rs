//! Способности фракций на втором шаге приказа господства.

use crate::board::Border;
use crate::decision::{Command, DecisionKind};
use crate::event::EventKind;
use crate::orders::OrderKind;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

/// Раскрыть и исполнить господство в домашней системе; ресурс «на выбор» не нужен.
fn dominate_home(scenario: &mut Scenario, seat: crate::player::Seat) -> Vec<Command> {
    let faction = scenario.state().player(seat).faction.clone();
    let home = scenario.system(&format!("home-{faction}"));
    scenario.reveal(seat, home, OrderKind::Dominate);
    scenario.play(seat, Command::Execute);
    let request = scenario.request(seat);
    assert_eq!(request.kind, DecisionKind::FactionAbility { system: home });
    request.options
}

#[test]
fn ordination_replaces_a_unit_with_the_next_kind_for_one_materiel() {
    let mut scenario = Scenario::duel();
    let options = dominate_home(&mut scenario, WARDENS);
    let replaces: Vec<_> = options
        .iter()
        .filter_map(|c| match c {
            Command::ReplaceUnit { with, .. } => Some(with.as_str()),
            _ => None,
        })
        .collect();
    // Дозорные на Варнкете и на Осселуне, латники на Осселуне; плюс отказ.
    assert_eq!(replaces, ["plated_guard", "siege_ark", "plated_guard"]);
    assert_eq!(options.last(), Some(&Command::Done));
    let guard = scenario
        .state()
        .pieces()
        .units()
        .find(|u| u.kind == "plated_guard")
        .unwrap()
        .clone();
    let events = scenario.play(
        WARDENS,
        Command::ReplaceUnit {
            unit: guard.id,
            with: "siege_ark".into(),
        },
    );
    assert!(kinds(&events).contains(&EventKind::MaterielSpent {
        seat: WARDENS,
        amount: 1
    }));
    let pieces = scenario.state().pieces();
    assert!(pieces.unit(guard.id).is_none());
    assert_eq!(pieces.figures_on_board(WARDENS, "siege_ark"), 1);
    assert_eq!(pieces.figures_on_board(WARDENS, "plated_guard"), 0);
    assert_eq!(scenario.state().player(WARDENS).materiel.amount(), 5);
}

#[test]
fn ordination_brings_a_routed_unit_back_ready() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    let watcher = scenario.unit(WARDENS, "watcher", tirrem);
    scenario.rout(watcher);
    dominate_home(&mut scenario, WARDENS);
    let events = scenario.play(
        WARDENS,
        Command::ReplaceUnit {
            unit: watcher,
            with: "plated_guard".into(),
        },
    );
    let new = kinds(&events)
        .into_iter()
        .find_map(|e| match e {
            EventKind::UnitReplaced { unit, area, .. } if area == tirrem => Some(unit),
            _ => None,
        })
        .unwrap();
    assert!(!scenario.state().pieces().unit(new).unwrap().routed);
}

#[test]
fn ordination_needs_materiel_and_free_figures() {
    let mut scenario = Scenario::duel();
    scenario.set_materiel(WARDENS, 0);
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    scenario.play(WARDENS, Command::Execute);
    assert!(
        scenario
            .pending()
            .for_seat(WARDENS)
            .is_none_or(|r| !matches!(r.kind, DecisionKind::FactionAbility { .. }))
    );

    let mut scenario = Scenario::duel();
    let praxum = scenario.world("praxum");
    // Все шесть латников на поле: заменить дозорных не на кого.
    scenario.units(WARDENS, "plated_guard", praxum, 5);
    let options = dominate_home(&mut scenario, WARDENS);
    assert!(options.iter().all(|c| !matches!(
        c,
        Command::ReplaceUnit { with, .. } if with == "plated_guard"
    )));
}

#[test]
fn the_ability_may_be_declined() {
    let mut scenario = Scenario::duel();
    dominate_home(&mut scenario, WARDENS);
    let events = scenario.play(WARDENS, Command::Done);
    assert!(
        !kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::FactionAbilityUsed { .. }))
    );
    assert_eq!(scenario.state().player(WARDENS).materiel.amount(), 6);
}

#[test]
fn pilgrimage_moves_a_novice_to_a_friendly_or_free_world_next_door() {
    let mut scenario = Scenario::duel();
    let wyndral = scenario.world("wyndral");
    scenario.unit(WARDENS, "watcher", wyndral);
    let options = dominate_home(&mut scenario, CHOIR);
    let targets: Vec<_> = options
        .iter()
        .filter_map(|c| match c {
            Command::MoveUnit { to, .. } => Some(*to),
            _ => None,
        })
        .collect();
    // Соседние системы: n02 (Праксум, Рован) и n04 (Виндраль вражеский, Ксерит ничей).
    let expected = [
        scenario.world("praxum"),
        scenario.world("rhovane"),
        scenario.world("xerith"),
    ];
    assert_eq!(targets, expected);
    let novice = scenario
        .state()
        .pieces()
        .units()
        .find(|u| u.kind == "novice")
        .unwrap()
        .id;
    let events = scenario.play(
        CHOIR,
        Command::MoveUnit {
            unit: novice,
            to: expected[2],
        },
    );
    assert!(kinds(&events).contains(&EventKind::FactionAbilityUsed {
        seat: CHOIR,
        faction: "choir".into()
    }));
    assert_eq!(
        scenario.state().pieces().unit(novice).unwrap().area,
        expected[2]
    );
}

#[test]
fn pilgrimage_does_not_cross_a_storm_and_keeps_a_routed_novice_routed() {
    let mut scenario = Scenario::duel();
    // Шторм между домом Хора и n02.
    scenario
        .state_mut()
        .board
        .place_storm(Border::Horizontal { x: 2, y: 1 });
    let kelemna = scenario.world("kelemna");
    let novice = scenario
        .state()
        .pieces()
        .units_in(kelemna)
        .next()
        .unwrap()
        .id;
    scenario.rout(novice);
    let options = dominate_home(&mut scenario, CHOIR);
    let praxum = scenario.world("praxum");
    let xerith = scenario.world("xerith");
    assert!(
        options
            .iter()
            .all(|c| !matches!(c, Command::MoveUnit { to, .. } if *to == praxum))
    );
    // Оба послушника одного вида и в одной области, но один дрогнул: это разные варианты.
    let sources = options
        .iter()
        .filter(|c| matches!(c, Command::MoveUnit { to, .. } if *to == xerith))
        .count();
    assert_eq!(sources, 2);
    scenario.play(
        CHOIR,
        Command::MoveUnit {
            unit: novice,
            to: xerith,
        },
    );
    assert!(scenario.state().pieces().unit(novice).unwrap().routed);
}

#[test]
fn only_the_named_kind_makes_a_pilgrimage() {
    let mut scenario = Scenario::duel();
    let options = dominate_home(&mut scenario, CHOIR);
    for command in options {
        if let Command::MoveUnit { unit, .. } = command {
            assert_eq!(scenario.state().pieces().unit(unit).unwrap().kind, "novice");
        }
    }
}
