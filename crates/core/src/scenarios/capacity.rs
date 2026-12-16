//! Проверка вместимости после приказа.

use crate::decision::{Command, DecisionKind};
use crate::orders::OrderKind;
use crate::testkit::{CHOIR, Scenario, WARDENS};

#[test]
fn both_players_choose_independently_and_in_any_order() {
    let mut scenario = Scenario::duel();
    // У обоих лишние отряды разных видов на своих мирах.
    let varnketh = scenario.world("varnketh");
    scenario.unit(WARDENS, "plated_guard", varnketh);
    let kelemna = scenario.world("kelemna");
    let cantor = scenario.unit(CHOIR, "blade_cantor", kelemna);
    let home = scenario.system("home-wardens");
    // Без снабжения способность фракции нечем оплатить, и приказ не задаёт о ней вопроса.
    scenario.set_materiel(WARDENS, 0);
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    scenario.play(WARDENS, Command::Execute);

    let pending = scenario.pending();
    assert_eq!(
        pending.requests().len(),
        2,
        "both players are asked at once"
    );
    assert_eq!(
        scenario.request(CHOIR).kind,
        DecisionKind::DestroyExcess {
            area: kelemna,
            excess: 1
        }
    );
    // Хор отвечает раньше первого игрока.
    scenario.play(CHOIR, Command::DestroyUnit { unit: cantor });
    assert!(scenario.pending().for_seat(CHOIR).is_none());
    let option = scenario.options(WARDENS)[0].clone();
    scenario.play(WARDENS, option);
    assert_eq!(scenario.state().pieces().unit_count(WARDENS, varnketh), 2);
    assert_eq!(scenario.state().pieces().unit_count(CHOIR, kelemna), 2);
}

#[test]
fn identical_excess_units_are_removed_without_asking() {
    let mut scenario = Scenario::duel();
    let kelemna = scenario.world("kelemna");
    scenario.units(CHOIR, "novice", kelemna, 2);
    let home = scenario.system("home-wardens");
    // Без снабжения способность фракции нечем оплатить, и приказ не задаёт о ней вопроса.
    scenario.set_materiel(WARDENS, 0);
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    scenario.play(WARDENS, Command::Execute);
    assert_eq!(scenario.state().pieces().unit_count(CHOIR, kelemna), 2);
}

#[test]
fn routed_and_fresh_units_are_different_choices() {
    let mut scenario = Scenario::duel();
    let varnketh = scenario.world("varnketh");
    let extra = scenario.unit(WARDENS, "watcher", varnketh);
    scenario.state_mut().pieces.unit_mut(extra).unwrap().routed = true;
    let home = scenario.system("home-wardens");
    // Без снабжения способность фракции нечем оплатить, и приказ не задаёт о ней вопроса.
    scenario.set_materiel(WARDENS, 0);
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    scenario.play(WARDENS, Command::Execute);
    assert_eq!(scenario.options(WARDENS).len(), 2);
}
