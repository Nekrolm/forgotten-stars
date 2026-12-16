//! Приказ развёртывания: покупки, пределы и оплата.

use crate::board::AreaId;
use crate::decision::{Command, DecisionKind};
use crate::economy::AssetKind;
use crate::event::{DestroyCause, EventKind};
use crate::orders::OrderKind;
use crate::pieces::StructureKind;
use crate::system::Quadrant;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

fn deploy_at_home(scenario: &mut Scenario) {
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Deploy);
    scenario.play(WARDENS, Command::Execute);
}

fn buy(unit: &str, area: AreaId) -> Command {
    Command::BuyUnit {
        unit: unit.into(),
        area,
        cache: false,
        forge_for_level: false,
    }
}

fn units_offered(scenario: &Scenario) -> Vec<String> {
    let mut units: Vec<String> = scenario
        .options(WARDENS)
        .into_iter()
        .filter_map(|option| match option {
            Command::BuyUnit { unit, .. } => Some(unit),
            _ => None,
        })
        .collect();
    units.dedup();
    units
}

#[test]
fn units_go_to_own_and_uncontrolled_areas_of_matching_kind() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    deploy_at_home(&mut scenario);
    let request = scenario.request(WARDENS);
    let home = scenario.system("home-wardens");
    assert_eq!(
        request.kind,
        DecisionKind::DeployUnits {
            system: home,
            remaining: 3
        }
    );
    let void = scenario.area("home-wardens", Quadrant::Sw);
    let expected = vec![
        buy("watcher", scenario.world("varnketh")),
        buy("watcher", scenario.world("osselun")),
        buy("watcher", tirrem),
        buy("lantern_frigate", void),
        Command::Done,
    ];
    assert_eq!(request.options, expected);
}

#[test]
fn enemy_areas_are_not_offered() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    scenario.unit(CHOIR, "novice", tirrem);
    deploy_at_home(&mut scenario);
    assert!(!scenario.options(WARDENS).contains(&buy("watcher", tirrem)));
}

#[test]
fn deploy_limit_is_capacity_of_factory_worlds() {
    let mut scenario = Scenario::duel();
    scenario.set_materiel(WARDENS, 14);
    let tirrem = scenario.world("tirrem");
    let void = scenario.area("home-wardens", Quadrant::Sw);
    deploy_at_home(&mut scenario);
    // Дозорных в запасе только два, третьим покупаем фрегат.
    let purchases = [
        buy("watcher", tirrem),
        buy("watcher", tirrem),
        buy("lantern_frigate", void),
    ];
    for (purchase, remaining) in purchases.into_iter().zip((1..=3).rev()) {
        let home = scenario.system("home-wardens");
        assert_eq!(
            scenario.request(WARDENS).kind,
            DecisionKind::DeployUnits {
                system: home,
                remaining
            }
        );
        scenario.play(WARDENS, purchase);
    }
    // Предел исчерпан: дальше только постройка.
    assert!(matches!(
        scenario.request(WARDENS).kind,
        DecisionKind::DeployStructure { .. }
    ));
}

#[test]
fn purchase_spends_materiel_and_places_the_unit() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    deploy_at_home(&mut scenario);
    let events = scenario.play(WARDENS, buy("watcher", tirrem));
    let [
        EventKind::UnitPurchased {
            unit,
            materiel,
            cache,
            forge,
            ..
        },
    ] = kinds(&events)[..]
    else {
        panic!("unexpected events {events:?}");
    };
    assert_eq!((materiel, cache, forge), (2, false, 0));
    assert_eq!(scenario.state().player(WARDENS).materiel.amount(), 4);
    assert_eq!(scenario.state().pieces().unit(unit).unwrap().area, tirrem);
}

#[test]
fn nothing_affordable_skips_the_order() {
    let mut scenario = Scenario::duel();
    scenario.set_materiel(WARDENS, 1);
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Deploy);
    let events = scenario.play(WARDENS, Command::Execute);
    assert!(
        kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::OrderResolved { .. }))
    );
}

#[test]
fn command_level_gates_units_and_forge_lowers_it_by_one() {
    let mut scenario = Scenario::duel();
    deploy_at_home(&mut scenario);
    assert_eq!(units_offered(&scenario), ["watcher", "lantern_frigate"]);

    let mut scenario = Scenario::duel();
    scenario.give(WARDENS, AssetKind::Forge, 1);
    deploy_at_home(&mut scenario);
    assert_eq!(
        units_offered(&scenario),
        ["watcher", "lantern_frigate", "plated_guard"]
    );
    let tirrem = scenario.world("tirrem");
    let option = Command::BuyUnit {
        unit: "plated_guard".into(),
        area: tirrem,
        cache: false,
        forge_for_level: true,
    };
    assert!(scenario.options(WARDENS).contains(&option));
    scenario.play(WARDENS, option);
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
fn city_raises_command_level() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    scenario.structure(WARDENS, StructureKind::City, tirrem);
    deploy_at_home(&mut scenario);
    assert_eq!(
        units_offered(&scenario),
        ["watcher", "lantern_frigate", "plated_guard"]
    );
}

#[test]
fn one_forge_lowers_the_level_and_another_pays_the_forge_cost() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    scenario.structure(WARDENS, StructureKind::City, tirrem);
    scenario.set_materiel(WARDENS, 5);
    let void = scenario.area("home-wardens", Quadrant::Sw);
    let option = Command::BuyUnit {
        unit: "beacon_ship".into(),
        area: void,
        cache: false,
        forge_for_level: true,
    };

    // Одной кузни мало: она нужна и на цену, и на уровень.
    scenario.give(WARDENS, AssetKind::Forge, 1);
    deploy_at_home(&mut scenario);
    assert!(!scenario.options(WARDENS).contains(&option));

    let mut scenario = Scenario::duel();
    scenario.structure(WARDENS, StructureKind::City, tirrem);
    scenario.set_materiel(WARDENS, 5);
    scenario.give(WARDENS, AssetKind::Forge, 2);
    deploy_at_home(&mut scenario);
    let events = scenario.play(WARDENS, option);
    assert!(matches!(
        kinds(&events)[0],
        EventKind::UnitPurchased {
            forge: 2,
            materiel: 5,
            ..
        }
    ));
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
fn forge_cannot_lower_the_level_by_two() {
    let mut scenario = Scenario::duel();
    scenario.set_materiel(WARDENS, 14);
    scenario.give(WARDENS, AssetKind::Forge, 3);
    deploy_at_home(&mut scenario);
    // Уровень 0: отряды уровня 2 и 3 недоступны даже с кузнями.
    assert_eq!(
        units_offered(&scenario),
        ["watcher", "lantern_frigate", "plated_guard"]
    );
}

#[test]
fn cache_lowers_the_price_by_two_once_per_purchase() {
    let mut scenario = Scenario::duel();
    scenario.set_materiel(WARDENS, 0);
    scenario.give(WARDENS, AssetKind::Cache, 2);
    let tirrem = scenario.world("tirrem");
    deploy_at_home(&mut scenario);
    let with_cache = Command::BuyUnit {
        unit: "watcher".into(),
        area: tirrem,
        cache: true,
        forge_for_level: false,
    };
    let options = scenario.options(WARDENS);
    assert!(options.contains(&with_cache));
    assert!(
        !options.contains(&buy("watcher", tirrem)),
        "full price is unaffordable"
    );
    let events = scenario.play(WARDENS, with_cache);
    assert!(matches!(
        kinds(&events)[..],
        [EventKind::UnitPurchased {
            materiel: 0,
            cache: true,
            ..
        }]
    ));
    assert_eq!(
        scenario
            .state()
            .player(WARDENS)
            .assets
            .count(AssetKind::Cache),
        1
    );
}

#[test]
fn units_are_limited_by_figures() {
    let mut scenario = Scenario::duel();
    // Все шесть фигурок дозорных уже на поле: четыре стартовых и ещё две.
    let ioskara = scenario.world("ioskara");
    scenario.units(WARDENS, "watcher", ioskara, 2);
    deploy_at_home(&mut scenario);
    assert_eq!(units_offered(&scenario), ["lantern_frigate"]);
}

#[test]
fn without_a_factory_only_a_structure_can_be_bought() {
    let mut scenario = Scenario::duel();
    let n01 = scenario.system("n01");
    let ioskara = scenario.world("ioskara");
    scenario.unit(WARDENS, "watcher", ioskara);
    scenario.reveal(WARDENS, n01, OrderKind::Deploy);
    scenario.play(WARDENS, Command::Execute);
    let request = scenario.request(WARDENS);
    assert_eq!(request.kind, DecisionKind::DeployStructure { system: n01 });
    // Город 3, фабрика 2, бастион 2 при шести снабжения: все три вида на свой мир.
    assert_eq!(request.options.len(), 3 + 1);
}

#[test]
fn structure_goes_on_an_own_world_without_a_structure() {
    let mut scenario = Scenario::duel();
    scenario.set_materiel(WARDENS, 14);
    deploy_at_home(&mut scenario);
    scenario.play(WARDENS, Command::Done);
    let options = scenario.options(WARDENS);
    let osselun = scenario.world("osselun");
    let varnketh = scenario.world("varnketh");
    let tirrem = scenario.world("tirrem");
    let areas: Vec<AreaId> = options
        .iter()
        .filter_map(|o| match o {
            Command::BuyStructure {
                area, cache: false, ..
            } => Some(*area),
            _ => None,
        })
        .collect();
    // Осселун занят фабрикой, Тиррем ничей: остаётся только Варнкет.
    assert!(areas.iter().all(|&area| area == varnketh));
    assert!(!areas.contains(&osselun) && !areas.contains(&tirrem));
    assert_eq!(areas.len(), 3);

    let events = scenario.play(
        WARDENS,
        Command::BuyStructure {
            structure: StructureKind::City,
            area: varnketh,
            cache: false,
        },
    );
    // Одна постройка за приказ: приказ сразу завершается.
    assert!(
        kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::OrderResolved { .. }))
    );
    assert_eq!(scenario.state().pieces().command_level(WARDENS), 1);
    assert_eq!(scenario.state().player(WARDENS).materiel.amount(), 11);
}

#[test]
fn structures_are_limited_by_markers_and_common_supply() {
    let mut scenario = Scenario::duel();
    // Девять маркеров контроля: восемь построек плюс стартовая фабрика.
    let far = scenario.world("rhovane");
    for _ in 0..8 {
        scenario.structure(WARDENS, StructureKind::Bastion, far);
    }
    deploy_at_home(&mut scenario);
    // Свободных маркеров нет: шаг постройки пропускается, приказ завершается.
    let events = scenario.play(WARDENS, Command::Done);
    assert!(
        kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::OrderResolved { .. }))
    );

    let mut scenario = Scenario::duel();
    // Все десять бастионов на поле у соперника.
    let far = scenario.world("rhovane");
    for _ in 0..10 {
        scenario.structure(CHOIR, StructureKind::Bastion, far);
    }
    deploy_at_home(&mut scenario);
    scenario.play(WARDENS, Command::Done);
    assert!(scenario.options(WARDENS).iter().all(|o| !matches!(
        o,
        Command::BuyStructure {
            structure: StructureKind::Bastion,
            ..
        }
    )));
}

#[test]
fn deploying_beyond_capacity_destroys_the_excess_after_the_order() {
    let mut scenario = Scenario::duel();
    let varnketh = scenario.world("varnketh");
    deploy_at_home(&mut scenario);
    scenario.play(WARDENS, buy("watcher", varnketh));
    assert_eq!(scenario.state().pieces().unit_count(WARDENS, varnketh), 3);
    scenario.play(WARDENS, Command::Done);
    let events = scenario.play(WARDENS, Command::Done);
    // Все лишние одного вида: выбирать не из чего, лишний уничтожается сам.
    assert!(kinds(&events).iter().any(|e| matches!(
        e,
        EventKind::UnitDestroyed {
            cause: DestroyCause::Capacity,
            ..
        }
    )));
    assert_eq!(scenario.state().pieces().unit_count(WARDENS, varnketh), 2);
}
