//! Вид партии для игрока: скрытая информация не утекает.

use crate::decision::Command;
use crate::orders::OrderKind;
use crate::testkit::{CHOIR, Scenario, WARDENS};
use crate::view::GameView;

#[test]
fn only_own_top_order_kind_is_visible() {
    let mut scenario = Scenario::duel();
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

    let mine = scenario.game.view(WARDENS);
    let theirs = scenario.game.view(CHOIR);
    assert_eq!(
        mine.order_stacks[0].tokens[0].kind,
        Some(OrderKind::Advance)
    );
    assert_eq!(theirs.order_stacks[0].tokens[0].kind, None);
    assert_eq!(theirs.order_stacks[0].tokens[0].owner, WARDENS);

    // Под чужим приказом свой приказ уже не виден.
    scenario.play(
        CHOIR,
        Command::PlaceOrder {
            system: n01,
            kind: OrderKind::Deploy,
        },
    );
    let mine = scenario.game.view(WARDENS);
    assert_eq!(mine.order_stacks[0].tokens[0].kind, None);
    assert_eq!(mine.order_stacks[0].tokens[1].kind, None);
    let theirs = scenario.game.view(CHOIR);
    assert_eq!(
        theirs.order_stacks[0].tokens[1].kind,
        Some(OrderKind::Deploy)
    );
}

#[test]
fn hand_composition_and_decisions_are_private() {
    let scenario = Scenario::duel();
    let mine = scenario.game.view(WARDENS);
    let theirs = scenario.game.view(CHOIR);
    assert!(mine.players[0].own_orders_in_hand.is_some());
    assert!(theirs.players[0].own_orders_in_hand.is_none());
    assert_eq!(theirs.players[0].orders_in_hand, 8);
    assert!(mine.decision.is_some());
    assert!(theirs.decision.is_none());
    assert_eq!(theirs.waiting_for.len(), 1);
    assert_eq!(theirs.waiting_for[0].seat, WARDENS);
}

#[test]
fn view_survives_json_round_trip() {
    let scenario = Scenario::duel();
    let view = scenario.game.view(CHOIR);
    let json = serde_json::to_string(&view).unwrap();
    let back: GameView = serde_json::from_str(&json).unwrap();
    assert_eq!(back, view);
    // Скрытый вид приказа не появляется в тексте вида даже случайно.
    assert!(!json.contains("own_order_placed"));
}

#[test]
fn areas_show_owners_and_capacity() {
    let mut scenario = Scenario::duel();
    let wyndral = scenario.world("wyndral");
    let view = scenario.game.view(WARDENS);
    assert_eq!(view.areas.len(), view.board.areas().len());
    let area = &view.areas[usize::from(wyndral.0)];
    assert_eq!(area.area, wyndral);
    assert!(area.owners.is_empty());
    assert_eq!(
        area.capacity,
        view.board.area(wyndral).base_capacity(),
        "без способностей вместимость равна напечатанной"
    );

    scenario.unit(CHOIR, "novice", wyndral);
    assert_eq!(
        scenario.game.view(WARDENS).areas[usize::from(wyndral.0)].owners,
        [CHOIR]
    );
    scenario.unit(WARDENS, "watcher", wyndral);
    assert_eq!(
        scenario.game.view(CHOIR).areas[usize::from(wyndral.0)].owners,
        [WARDENS, CHOIR],
        "спорная область"
    );
}
