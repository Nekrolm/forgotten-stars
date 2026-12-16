//! Выбывание и победа по выбыванию.

use crate::decision::{Command, Pending};
use crate::event::EventKind;
use crate::orders::OrderKind;
use crate::pieces::UnitClass;
use crate::player::Seat;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};
use crate::victory::EndReason;

/// Убрать у игрока все наземные отряды и постройки: останутся только корабли.
fn strand_in_space(scenario: &mut Scenario, seat: Seat) {
    let state = scenario.state_mut();
    let units: Vec<_> = state
        .pieces
        .units()
        .filter(|u| u.owner == seat && u.class == UnitClass::Ground)
        .map(|u| u.id)
        .collect();
    for unit in units {
        state.pieces.remove_unit(unit);
    }
    let structures: Vec<_> = state.pieces.structures_of(seat).map(|s| s.id).collect();
    for structure in structures {
        state.pieces.remove_structure(structure);
    }
}

#[test]
fn a_player_without_friendly_worlds_is_eliminated_after_an_order() {
    let mut scenario = Scenario::duel();
    // У Стражей остался один фрегат в пустоте: ни одного своего мира.
    strand_in_space(&mut scenario, WARDENS);
    let home = scenario.system("home-choir");
    // Стратегия Хора исполняется сразу; у Стражей на поле лежит свой приказ.
    let mut events = scenario.reveal(CHOIR, home, OrderKind::Strategize);
    events.extend(scenario.play(CHOIR, Command::Done));
    assert!(kinds(&events).contains(&EventKind::PlayerEliminated { seat: WARDENS }));
    assert_eq!(scenario.pending(), Pending::GameOver);
    let result = scenario.game.result().unwrap();
    assert_eq!(result.winners, [CHOIR]);
    assert_eq!(result.reason, EndReason::LastStanding);
    let state = scenario.state();
    assert!(!state.round().is_active(WARDENS));
    assert_eq!(
        state
            .pieces()
            .units()
            .filter(|u| u.owner == WARDENS)
            .count(),
        0
    );
    assert!(
        state
            .orders()
            .iter()
            .all(|(_, stack)| stack.iter().all(|t| t.owner != WARDENS))
    );
}

#[test]
fn players_with_worlds_stay_in_the_game() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-choir");
    let events = scenario.reveal(CHOIR, home, OrderKind::Strategize);
    assert!(
        !kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::PlayerEliminated { .. }))
    );
    assert!(scenario.state().round().is_active(WARDENS));
    assert!(scenario.game.result().is_none());
}

#[test]
fn when_everyone_loses_all_worlds_the_tie_breakers_decide() {
    let mut scenario = Scenario::duel();
    strand_in_space(&mut scenario, WARDENS);
    strand_in_space(&mut scenario, CHOIR);
    // У Хора два корабля, у Стражей один: больше отрядов на поле.
    let void = scenario.area("home-choir", crate::system::Quadrant::Ne);
    scenario.unit(CHOIR, "herald_corvette", void);
    let home = scenario.system("home-wardens");
    let mut events = scenario.reveal(WARDENS, home, OrderKind::Strategize);
    events.extend(scenario.play(WARDENS, Command::Done));
    assert!(
        !kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::PlayerEliminated { .. }))
    );
    let result = scenario.game.result().unwrap();
    assert_eq!(result.reason, EndReason::Elimination);
    assert_eq!(result.winners, [CHOIR]);
}
