//! Способности карт событий урезанных колод стартового набора: тест на каждую карту.

use crate::content::EventCardId;
use crate::decision::{Bounty, Command, DecisionKind};
use crate::economy::AssetKind;
use crate::event::{EventKind, PlacementSource};
use crate::orders::OrderKind;
use crate::player::Seat;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

fn card(id: &str) -> EventCardId {
    EventCardId(id.into())
}

/// Довести фазу обновления до решения о способности карты `id` у игрока `seat`:
/// у игрока один жетон на колоде событий, карта сверху колоды, шторм двигается первым
/// вариантом. Соперник до этого разыгрывает своё событие первыми вариантами.
fn to_ability(scenario: &mut Scenario, seat: Seat, id: &str) -> Vec<Command> {
    scenario.defer_tokens(seat, &[OrderKind::Strategize]);
    scenario.stack_event_deck(seat, &[id]);
    scenario.start_refresh();
    loop {
        let request = scenario.pending().requests()[0].clone();
        if request.seat == seat && matches!(request.kind, DecisionKind::ResolveEvent { .. }) {
            assert_eq!(request.kind, DecisionKind::ResolveEvent { card: card(id) });
            return request.options;
        }
        assert!(
            !matches!(request.kind, DecisionKind::PlaceOrder { .. }),
            "the ability of {id} was never offered"
        );
        scenario.play(request.seat, request.options[0].clone());
    }
}

#[test]
fn garrison_call_places_a_free_unit_on_a_friendly_world() {
    let mut scenario = Scenario::duel();
    let options = to_ability(&mut scenario, WARDENS, "garrison_call");
    let (varnketh, osselun) = (scenario.world("varnketh"), scenario.world("osselun"));
    let place = |unit: &str, area| Command::PlaceUnits {
        unit: unit.into(),
        area,
        count: 1,
    };
    // Латники только на мир со своей постройкой (фабрика на Осселуне), дозорные на любой свой.
    assert_eq!(
        options,
        [
            place("plated_guard", osselun),
            place("watcher", varnketh),
            place("watcher", osselun),
            Command::Done,
        ]
    );
    let materiel = scenario.state().player(WARDENS).materiel;
    let events = scenario.play(WARDENS, place("plated_guard", osselun));
    assert!(kinds(&events).iter().any(|e| matches!(
        e,
        EventKind::UnitPlaced { seat: WARDENS, kind, area, source: PlacementSource::EventCard(c), .. }
            if kind == "plated_guard" && *area == osselun && *c == card("garrison_call")
    )));
    // Бесплатно и без проверки уровня командования.
    assert_eq!(scenario.state().player(WARDENS).materiel, materiel);
    assert_eq!(
        scenario
            .state()
            .pieces()
            .figures_on_board(WARDENS, "plated_guard"),
        2
    );
}

#[test]
fn garrison_call_needs_free_figures() {
    let mut scenario = Scenario::duel();
    let tirrem = scenario.world("tirrem");
    // Фигурок латников шесть, одна уже на поле.
    scenario.units(WARDENS, "plated_guard", tirrem, 5);
    let options = to_ability(&mut scenario, WARDENS, "garrison_call");
    assert!(options.iter().all(|command| !matches!(
        command,
        Command::PlaceUnits { unit, .. } if unit == "plated_guard"
    )));
}

#[test]
fn tithe_gives_a_world_asset_or_its_income() {
    let mut scenario = Scenario::duel();
    let options = to_ability(&mut scenario, WARDENS, "tithe");
    let (varnketh, osselun) = (scenario.world("varnketh"), scenario.world("osselun"));
    assert_eq!(
        options,
        [
            Command::WorldBounty {
                world: varnketh,
                take: Bounty::Asset(AssetKind::Forge)
            },
            Command::WorldBounty {
                world: varnketh,
                take: Bounty::Materiel
            },
            Command::WorldBounty {
                world: osselun,
                take: Bounty::Materiel
            },
            Command::Done,
        ]
    );
    let before = scenario.state().player(WARDENS).materiel.amount();
    scenario.play(
        WARDENS,
        Command::WorldBounty {
            world: osselun,
            take: Bounty::Materiel,
        },
    );
    assert_eq!(
        scenario.state().player(WARDENS).materiel.amount(),
        before + 2
    );

    let mut scenario = Scenario::duel();
    to_ability(&mut scenario, WARDENS, "tithe");
    scenario.play(
        WARDENS,
        Command::WorldBounty {
            world: varnketh,
            take: Bounty::Asset(AssetKind::Forge),
        },
    );
    assert_eq!(
        scenario
            .state()
            .player(WARDENS)
            .assets
            .count(AssetKind::Forge),
        1
    );
}

#[test]
fn new_voices_places_two_novices_where_there_are_none_or_one_anywhere() {
    let mut scenario = Scenario::duel();
    let wyndral = scenario.world("wyndral");
    scenario.unit(CHOIR, "blade_cantor", wyndral);
    let options = to_ability(&mut scenario, CHOIR, "new_voices");
    let (kelemna, saphrax) = (scenario.world("kelemna"), scenario.world("saphrax"));
    let place = |area, count| Command::PlaceUnits {
        unit: "novice".into(),
        area,
        count,
    };
    // В домашней системе послушники уже есть, поэтому двоих можно поставить только на Виндраль.
    assert_eq!(
        options,
        [
            place(wyndral, 2),
            place(wyndral, 1),
            place(kelemna, 1),
            place(saphrax, 1),
            Command::Done,
        ]
    );
    scenario.play(CHOIR, place(wyndral, 2));
    assert_eq!(scenario.state().pieces().unit_count(CHOIR, wyndral), 3);
}

#[test]
fn new_voices_places_only_the_figures_left() {
    let mut scenario = Scenario::duel();
    let wyndral = scenario.world("wyndral");
    scenario.unit(CHOIR, "blade_cantor", wyndral);
    let undrel = scenario.world("undrel");
    // Девять фигурок послушников: две на поле, ещё шесть ставим, остаётся одна.
    scenario.units(CHOIR, "novice", undrel, 6);
    let options = to_ability(&mut scenario, CHOIR, "new_voices");
    assert!(options.contains(&Command::PlaceUnits {
        unit: "novice".into(),
        area: wyndral,
        count: 1
    }));
    assert!(
        options
            .iter()
            .all(|c| !matches!(c, Command::PlaceUnits { count: 2, .. }))
    );
}

#[test]
fn gifts_of_the_flock_gives_a_forge_and_a_reinforcement() {
    let mut scenario = Scenario::duel();
    let options = to_ability(&mut scenario, CHOIR, "gifts_of_the_flock");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = scenario.play(CHOIR, Command::Execute);
    assert!(kinds(&events).contains(&EventKind::EventCardResolved {
        seat: CHOIR,
        card: card("gifts_of_the_flock")
    }));
    let assets = scenario.state().player(CHOIR).assets;
    assert_eq!(assets.count(AssetKind::Forge), 1);
    assert_eq!(assets.count(AssetKind::Reinforcement), 1);
}

#[test]
fn an_ability_may_be_declined() {
    let mut scenario = Scenario::duel();
    to_ability(&mut scenario, CHOIR, "gifts_of_the_flock");
    let events = scenario.play(CHOIR, Command::Done);
    assert!(
        !kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::AssetGained { .. }))
    );
    assert_eq!(
        scenario
            .state()
            .player(CHOIR)
            .assets
            .count(AssetKind::Forge),
        0
    );
}

#[test]
fn pointer_only_cards_ask_nothing_after_the_storm() {
    let content = crate::testkit::content();
    for faction in ["wardens", "choir"] {
        for def in content
            .events()
            .deck_of(faction)
            .filter(|c| c.effect.is_none())
        {
            let mut scenario = Scenario::duel();
            let seat = if faction == "wardens" { WARDENS } else { CHOIR };
            scenario.defer_tokens(seat, &[OrderKind::Strategize]);
            scenario.stack_event_deck(seat, &[&def.id.0]);
            scenario.start_refresh();
            while let Some(request) = scenario.pending().requests().first().cloned() {
                assert!(
                    !matches!(request.kind, DecisionKind::ResolveEvent { .. }),
                    "{} has no ability",
                    def.id.0
                );
                if matches!(request.kind, DecisionKind::PlaceOrder { .. }) {
                    break;
                }
                scenario.play(request.seat, request.options[0].clone());
            }
        }
    }
}
