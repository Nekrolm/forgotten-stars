//! Фаза операций: раскрытие, исполнение или откладывание, пропуск хода, конец фазы.

use crate::decision::{Command, DecisionKind};
use crate::event::EventKind;
use crate::orders::OrderKind;
use crate::round::Phase;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

#[test]
fn revealed_order_may_be_executed_or_deferred() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    let events = scenario.reveal(WARDENS, home, OrderKind::Dominate);
    assert_eq!(
        kinds(&events),
        [EventKind::OrderRevealed {
            seat: WARDENS,
            system: home,
            kind: OrderKind::Dominate
        }]
    );
    let request = scenario.request(WARDENS);
    assert_eq!(
        request.kind,
        DecisionKind::ExecuteOrDefer {
            system: home,
            kind: OrderKind::Dominate
        }
    );
    assert_eq!(request.options, [Command::Execute, Command::Defer]);
    assert_eq!(
        scenario.state().active_order(),
        Some((WARDENS, home, OrderKind::Dominate))
    );
}

#[test]
fn deferred_order_goes_to_event_deck_without_effect() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    let assets_before = scenario.state().player(WARDENS).assets;
    let events = scenario.play(WARDENS, Command::Defer);
    assert!(kinds(&events).contains(&EventKind::OrderDeferred {
        seat: WARDENS,
        system: home,
        kind: OrderKind::Dominate
    }));
    let player = scenario.state().player(WARDENS);
    assert_eq!(player.event_deck_orders, [OrderKind::Dominate]);
    assert_eq!(
        player.assets, assets_before,
        "a deferred order has no effect"
    );
    assert_eq!(scenario.state().active_order(), None);
}

#[test]
fn executed_order_returns_to_hand() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    scenario.set_materiel(WARDENS, 0);
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    let in_hand = scenario.state().player(WARDENS).orders_in_hand[&OrderKind::Dominate];
    let events = scenario.play(WARDENS, Command::Execute);
    assert!(kinds(&events).contains(&EventKind::OrderResolved {
        seat: WARDENS,
        system: home,
        kind: OrderKind::Dominate,
        to_event_deck: false
    }));
    assert_eq!(
        scenario.state().player(WARDENS).orders_in_hand[&OrderKind::Dominate],
        in_hand + 1
    );
}

#[test]
fn strategize_resolves_at_once_and_goes_to_event_deck() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    let mut events = scenario.reveal(WARDENS, home, OrderKind::Strategize);
    // Выбора «исполнить или отложить» у стратегии нет: сразу открывается лавка улучшений.
    assert!(matches!(
        scenario.request(WARDENS).kind,
        crate::decision::DecisionKind::BuyUpgrades { .. }
    ));
    events.extend(scenario.play(WARDENS, Command::Done));
    assert!(kinds(&events).contains(&EventKind::OrderResolved {
        seat: WARDENS,
        system: home,
        kind: OrderKind::Strategize,
        to_event_deck: true
    }));
    assert_eq!(
        scenario.state().player(WARDENS).event_deck_orders,
        [OrderKind::Strategize]
    );
}

#[test]
fn player_without_a_top_order_skips_but_resolves_later() {
    let mut scenario = Scenario::duel();
    let wyndral = scenario.world("wyndral");
    scenario.unit(CHOIR, "novice", wyndral);
    let n01 = scenario.system("n01");
    // Стопка в n01: снизу приказ Стражей, сверху приказ Хора. Ход Стражей первый.
    scenario.start_operations(
        WARDENS,
        &[
            (WARDENS, n01, OrderKind::Dominate),
            (CHOIR, n01, OrderKind::Dominate),
        ],
    );
    assert!(scenario.pending().for_seat(WARDENS).is_none());
    assert_eq!(
        scenario.request(CHOIR).options,
        [Command::RevealOrder { system: n01 }]
    );
    scenario.play(CHOIR, Command::RevealOrder { system: n01 });
    let events = scenario.play(CHOIR, Command::Defer);
    // Теперь сверху приказ Стражей, и ход переходит к ним.
    assert!(!kinds(&events).contains(&EventKind::TurnSkipped { seat: WARDENS }));
    assert_eq!(
        scenario.options(WARDENS),
        [Command::RevealOrder { system: n01 }]
    );
}

#[test]
fn turn_is_skipped_when_only_opponent_orders_are_on_top() {
    let mut scenario = Scenario::duel();
    let choir_home = scenario.system("home-choir");
    let wardens_home = scenario.system("home-wardens");
    scenario.start_operations(
        WARDENS,
        &[
            (WARDENS, wardens_home, OrderKind::Dominate),
            (CHOIR, choir_home, OrderKind::Dominate),
            (CHOIR, choir_home, OrderKind::Deploy),
        ],
    );
    scenario.play(
        WARDENS,
        Command::RevealOrder {
            system: wardens_home,
        },
    );
    scenario.play(WARDENS, Command::Defer);
    scenario.play(CHOIR, Command::RevealOrder { system: choir_home });
    let events = scenario.play(CHOIR, Command::Defer);
    // У Стражей приказов больше нет: их ход пропущен, Хор ходит снова.
    assert!(kinds(&events).contains(&EventKind::TurnSkipped { seat: WARDENS }));
    assert_eq!(
        scenario.options(CHOIR),
        [Command::RevealOrder { system: choir_home }]
    );
}

#[test]
fn round_ends_when_no_orders_remain_and_tokens_come_back() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    let in_hand = scenario.state().player(WARDENS).orders_in_hand[&OrderKind::Strategize];
    scenario.start_operations(WARDENS, &[(WARDENS, home, OrderKind::Strategize)]);
    scenario.play(WARDENS, Command::RevealOrder { system: home });
    // Фаза обновления вернула жетон с колоды событий и начала второй раунд.
    scenario.finish_refresh();
    let state = scenario.state();
    assert_eq!(state.round().round(), 2);
    assert_eq!(state.round().first_player(), CHOIR);
    assert_eq!(state.phase(), Phase::Planning);
    assert!(state.player(WARDENS).event_deck_orders.is_empty());
    assert_eq!(
        state.player(WARDENS).orders_in_hand[&OrderKind::Strategize],
        in_hand + 1
    );
    assert_eq!(
        scenario.request(CHOIR).kind,
        DecisionKind::PlaceOrder { remaining: 4 }
    );
}
