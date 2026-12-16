//! Автомат решений: сохранение посреди приказа, шина триггеров.

use crate::decision::Command;
use crate::engine::Game;
use crate::event::EventKind;
use crate::modifiers::{Duration, Source};
use crate::orders::OrderKind;
use crate::state::GameState;
use crate::testkit::{CHOIR, Scenario, WARDENS, content};
use crate::triggers::{Trigger, TriggerEvent, Whose};

#[test]
fn game_saved_in_the_middle_of_an_order_resumes_identically() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Deploy);
    scenario.play(WARDENS, Command::Execute);

    let json = serde_json::to_string(scenario.state()).unwrap();
    let restored: GameState = serde_json::from_str(&json).unwrap();
    let mut copy = Game::resume(content(), restored);
    assert_eq!(copy.pending(), scenario.pending());

    let command = scenario.options(WARDENS)[0].clone();
    let original = scenario.play(WARDENS, command.clone());
    let resumed = copy.apply(WARDENS, command).unwrap();
    assert_eq!(original, resumed);
    assert_eq!(copy.state(), scenario.state());
}

#[test]
fn triggers_see_rule_events_and_queue_reactions() {
    let mut scenario = Scenario::duel();
    scenario.state_mut().triggers.add(Trigger {
        owner: CHOIR,
        source: Source::Card("test".into()),
        duration: Duration::Permanent,
        on: TriggerEvent::OrderRevealed {
            whose: Whose::Opponent,
        },
    });
    let home = scenario.system("home-wardens");
    let events = scenario.reveal(WARDENS, home, OrderKind::Dominate);
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, EventKind::OrderRevealed { .. }))
    );
    // Реакция поставлена в очередь и разыграна до продолжения приказа. Способностей пока
    // нет, поэтому шаг реакции пуст, но очередь должна опустеть.
    assert!(scenario.state().reactions.is_empty());
    assert!(scenario.pending().for_seat(WARDENS).is_some());
}

#[test]
fn trigger_matching_is_checked_on_emit() {
    let mut scenario = Scenario::duel();
    scenario.state_mut().triggers.add(Trigger {
        owner: CHOIR,
        source: Source::Card("test".into()),
        duration: Duration::Permanent,
        on: TriggerEvent::OrderRevealed { whose: Whose::Own },
    });
    let event = crate::event::Event {
        visibility: crate::event::Visibility::Public,
        kind: EventKind::OrderRevealed {
            seat: CHOIR,
            system: scenario.system("home-choir"),
            kind: OrderKind::Advance,
        },
    };
    assert_eq!(scenario.state().triggers.matching(&event).len(), 1);
}
