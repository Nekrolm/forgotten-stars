//! Приказ господства: ресурсы со своих миров активной системы.

use crate::decision::{Command, DecisionKind};
use crate::economy::AssetKind;
use crate::event::EventKind;
use crate::orders::OrderKind;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

#[test]
fn gains_assets_from_friendly_worlds_only() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    // Варнкет (кузня) свой, Тиррем (тайник) ничей и ничего не даёт.
    let events = scenario.play(WARDENS, Command::Execute);
    let gained: Vec<_> = kinds(&events)
        .into_iter()
        .filter(|e| matches!(e, EventKind::AssetGained { .. }))
        .collect();
    assert_eq!(
        gained,
        [EventKind::AssetGained {
            seat: WARDENS,
            kind: AssetKind::Forge
        }]
    );

    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    scenario.unit(WARDENS, "watcher", tirrem);
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    scenario.play(WARDENS, Command::Execute);
    let assets = scenario.state().player(WARDENS).assets;
    assert_eq!(
        (
            assets.count(AssetKind::Forge),
            assets.count(AssetKind::Cache)
        ),
        (1, 1)
    );
}

#[test]
fn contested_or_enemy_worlds_give_nothing() {
    let mut scenario = Scenario::duel();
    let varnketh = scenario.world("varnketh");
    scenario.structure(CHOIR, crate::pieces::StructureKind::City, varnketh);
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    scenario.play(WARDENS, Command::Execute);
    assert_eq!(
        scenario
            .state()
            .player(WARDENS)
            .assets
            .count(AssetKind::Forge),
        0
    );
}

#[test]
fn fourth_token_of_a_kind_is_not_gained() {
    let mut scenario = Scenario::duel();
    scenario.give(WARDENS, AssetKind::Forge, 3);
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Dominate);
    let events = scenario.play(WARDENS, Command::Execute);
    assert!(kinds(&events).contains(&EventKind::AssetAtLimit {
        seat: WARDENS,
        kind: AssetKind::Forge
    }));
    assert_eq!(
        scenario
            .state()
            .player(WARDENS)
            .assets
            .count(AssetKind::Forge),
        3
    );
}

#[test]
fn any_icon_asks_which_token_to_take() {
    let mut scenario = Scenario::duel();
    let umbrath = scenario.world("umbrath");
    scenario.unit(WARDENS, "watcher", umbrath);
    scenario.give(WARDENS, AssetKind::Cache, 3);
    let n03 = scenario.system("n03");
    scenario.reveal(WARDENS, n03, OrderKind::Dominate);
    scenario.play(WARDENS, Command::Execute);
    let request = scenario.request(WARDENS);
    assert_eq!(request.kind, DecisionKind::ChooseAsset { world: umbrath });
    // Тайников уже три: их не предлагают.
    assert_eq!(
        request.options,
        [
            Command::ChooseAsset {
                kind: AssetKind::Forge
            },
            Command::ChooseAsset {
                kind: AssetKind::Reinforcement
            }
        ]
    );
    let events = scenario.play(
        WARDENS,
        Command::ChooseAsset {
            kind: AssetKind::Reinforcement,
        },
    );
    assert!(kinds(&events).contains(&EventKind::AssetGained {
        seat: WARDENS,
        kind: AssetKind::Reinforcement
    }));
}

#[test]
fn any_icon_is_skipped_when_every_kind_is_full() {
    let mut scenario = Scenario::duel();
    let umbrath = scenario.world("umbrath");
    scenario.unit(WARDENS, "watcher", umbrath);
    for kind in AssetKind::ALL {
        scenario.give(WARDENS, kind, 3);
    }
    let n03 = scenario.system("n03");
    scenario.set_materiel(WARDENS, 0);
    scenario.reveal(WARDENS, n03, OrderKind::Dominate);
    let events = scenario.play(WARDENS, Command::Execute);
    assert!(
        kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::OrderResolved { .. }))
    );
}
