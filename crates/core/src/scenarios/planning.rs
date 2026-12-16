//! Фаза планирования.

use crate::board::SystemId;
use crate::decision::{Command, DecisionKind};
use crate::error::RuleError;
use crate::event::{EventKind, Visibility};
use crate::orders::OrderKind;
use crate::round::Phase;
use crate::testkit::{CHOIR, Scenario, WARDENS, duel};

fn systems_in(options: &[Command]) -> Vec<SystemId> {
    let mut systems: Vec<SystemId> = options
        .iter()
        .map(|option| match option {
            Command::PlaceOrder { system, .. } => *system,
            other => panic!("unexpected option {other:?}"),
        })
        .collect();
    systems.dedup();
    systems
}

#[test]
fn first_player_places_first_in_own_and_adjacent_systems() {
    let scenario = Scenario::duel();
    let request = scenario.request(WARDENS);
    assert_eq!(request.kind, DecisionKind::PlaceOrder { remaining: 4 });
    // Домашняя система и две соседние с ней, все четыре вида приказов.
    let expected = vec![
        scenario.system("home-wardens"),
        scenario.system("n01"),
        scenario.system("n03"),
    ];
    assert_eq!(systems_in(&request.options), expected);
    assert_eq!(request.options.len(), 3 * 4);
    assert!(scenario.pending().for_seat(CHOIR).is_none());
}

#[test]
fn players_alternate_until_each_placed_four() {
    let mut scenario = Scenario::duel();
    let wardens = scenario.system("home-wardens");
    let choir = scenario.system("home-choir");
    for round in 0..4u8 {
        assert_eq!(
            scenario.request(WARDENS).kind,
            DecisionKind::PlaceOrder {
                remaining: 4 - round
            }
        );
        let kind = OrderKind::ALL[usize::from(round)];
        scenario.play(
            WARDENS,
            Command::PlaceOrder {
                system: wardens,
                kind,
            },
        );
        scenario.play(
            CHOIR,
            Command::PlaceOrder {
                system: choir,
                kind,
            },
        );
    }
    assert_eq!(scenario.state().phase(), Phase::Operations);
    assert_eq!(scenario.state().orders().stack(wardens).len(), 4);
    assert_eq!(
        scenario
            .state()
            .player(WARDENS)
            .orders_in_hand
            .values()
            .sum::<u8>(),
        4
    );
}

#[test]
fn order_outside_reach_or_out_of_turn_is_rejected() {
    let mut game = duel();
    let far = game.state().board().system_by_tile("home-choir").unwrap();
    let before = game.state().clone();
    assert_eq!(
        game.apply(
            WARDENS,
            Command::PlaceOrder {
                system: far,
                kind: OrderKind::Advance
            }
        ),
        Err(RuleError::IllegalCommand)
    );
    assert_eq!(
        game.apply(
            CHOIR,
            Command::PlaceOrder {
                system: far,
                kind: OrderKind::Advance
            }
        ),
        Err(RuleError::NotYourDecision { seat: CHOIR })
    );
    assert_eq!(game.state(), &before, "a rejected command changes nothing");
}

#[test]
fn spent_order_kind_is_no_longer_offered() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    let choir = scenario.system("home-choir");
    for _ in 0..2 {
        scenario.play(
            WARDENS,
            Command::PlaceOrder {
                system: home,
                kind: OrderKind::Advance,
            },
        );
        scenario.play(
            CHOIR,
            Command::PlaceOrder {
                system: choir,
                kind: OrderKind::Deploy,
            },
        );
    }
    let options = scenario.options(WARDENS);
    assert!(options.iter().all(|option| !matches!(
        option,
        Command::PlaceOrder {
            kind: OrderKind::Advance,
            ..
        }
    )));
    assert_eq!(options.len(), 3 * 3);
}

#[test]
fn placing_order_hides_its_kind_from_the_opponent() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    let events = scenario.play(
        WARDENS,
        Command::PlaceOrder {
            system: home,
            kind: OrderKind::Dominate,
        },
    );
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].visibility, Visibility::Public);
    assert_eq!(
        events[0].kind,
        EventKind::OrderPlaced {
            seat: WARDENS,
            system: home
        }
    );
    assert_eq!(events[1].visibility, Visibility::Private(WARDENS));
    assert!(!events[1].is_visible_to(CHOIR));
}

#[test]
fn orders_stack_in_shared_systems() {
    let mut scenario = Scenario::duel();
    // Хор получает отряд в n04, рядом с n01, и может класть приказы туда же, куда Стражи.
    let wyndral = scenario.world("wyndral");
    scenario.unit(CHOIR, "novice", wyndral);
    let n01 = scenario.system("n01");
    scenario.play(
        WARDENS,
        Command::PlaceOrder {
            system: n01,
            kind: OrderKind::Advance,
        },
    );
    scenario.play(
        CHOIR,
        Command::PlaceOrder {
            system: n01,
            kind: OrderKind::Deploy,
        },
    );
    let stack = scenario.state().orders().stack(n01);
    assert_eq!(stack.len(), 2);
    assert_eq!(stack[1].owner, CHOIR, "the newest order lies on top");
}

#[test]
fn player_with_nowhere_to_place_is_skipped() {
    let mut scenario = Scenario::duel();
    // У Хора не осталось фигур: класть приказы некуда.
    let state = scenario.state_mut();
    state.pieces.remove_all_of(CHOIR);
    for _ in 0..4 {
        assert!(scenario.pending().for_seat(CHOIR).is_none());
        let option = scenario.options(WARDENS)[0].clone();
        scenario.play(WARDENS, option);
    }
    assert_eq!(scenario.state().phase(), Phase::Operations);
    assert_eq!(scenario.state().orders().tops_of(WARDENS).len(), 1);
}
