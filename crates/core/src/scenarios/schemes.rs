//! Карты событий полной колоды: новые тактики и замыслы, по тесту на карту в типичной
//! и в граничной ситуации. Карты из первых колод проверяет `events.rs`.

use crate::board::{AreaId, Border};
use crate::combat::{CombatCardId, Combatant};
use crate::content::{EventCardId, OrderUpgradeId};
use crate::decision::{Command, DecisionKind, Unavailable};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::event::{DestroyCause, EventKind, Visibility};
use crate::modifiers;
use crate::orders::OrderKind;
use crate::pieces::{StructureKind, UnitClass};
use crate::player::Seat;
use crate::storm::Direction;
use crate::system::Quadrant;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

const EAST_STORM: Border = Border::Vertical { x: 2, y: 0 };

pub(super) fn card(id: &str) -> EventCardId {
    EventCardId(id.into())
}

/// Довести фазу обновления до решения о способности карты `id` у игрока `seat`, как
/// в `events.rs`: один жетон на колоде событий, карта сверху, остальное первыми вариантами.
pub(super) fn to_ability(scenario: &mut Scenario, seat: Seat, id: &str) -> Vec<Command> {
    to_ability_with(scenario, seat, &[id])
}

pub(super) fn to_ability_with(
    scenario: &mut Scenario,
    seat: Seat,
    top_last: &[&str],
) -> Vec<Command> {
    to_ability_prepared(scenario, seat, top_last, |_| {})
}

/// То же, но после раскладки колоды позицию можно поправить.
pub(super) fn to_ability_prepared(
    scenario: &mut Scenario,
    seat: Seat,
    top_last: &[&str],
    prepare: impl FnOnce(&mut Scenario),
) -> Vec<Command> {
    let id = *top_last.last().expect("a card on top");
    scenario.defer_tokens(seat, &[OrderKind::Strategize]);
    scenario.stack_event_deck(seat, top_last);
    prepare(scenario);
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

/// Положить замысел игроку в игру, вынув карту из его колоды событий.
pub(super) fn give_scheme(scenario: &mut Scenario, seat: Seat, id: &str) {
    let player = scenario.state_mut().player_mut(seat);
    player.event_deck.retain(|c| c.0 != id);
    player.scheme = Some(card(id));
}

pub(super) fn scheme_request(
    scenario: &Scenario,
    seat: Seat,
) -> Option<(EventCardId, Vec<Command>)> {
    let request = scenario.pending().for_seat(seat).cloned()?;
    match request.kind {
        DecisionKind::UseScheme { card } => Some((card, request.options)),
        _ => None,
    }
}

pub(super) fn deck_errors(scenario: &Scenario) -> Vec<String> {
    crate::invariants::check(&scenario.game)
        .err()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.contains("event") || e.contains("structure") || e.contains("scheme"))
        .collect()
}

// ------------------------------------------------------------------ тактики Стражей

#[test]
fn raise_the_bulwark_builds_for_free_on_an_empty_world_or_pays_beside_a_structure() {
    let mut scenario = Scenario::duel();
    to_ability(&mut scenario, WARDENS, "raise_the_bulwark");
    scenario.set_materiel(WARDENS, 5);
    let options = scenario.options(WARDENS);
    let (varnketh, osselun) = (scenario.world("varnketh"), scenario.world("osselun"));
    let bastion = |area| Command::BuyStructure {
        structure: StructureKind::Bastion,
        area,
        cache: false,
    };
    assert_eq!(
        options,
        [bastion(varnketh), bastion(osselun), Command::Done]
    );
    // На Осселуне фабрика: бастион встаёт рядом с ней за 2 снабжения.
    let events = kinds(&scenario.play(WARDENS, bastion(osselun)));
    assert!(events.iter().any(|e| matches!(
        e,
        EventKind::StructurePurchased { seat: WARDENS, kind: StructureKind::Bastion, area, materiel: 2, .. }
            if *area == osselun
    )));
    assert_eq!(scenario.state().player(WARDENS).materiel.amount(), 3);
    assert_eq!(scenario.state().pieces().structures_in(osselun).count(), 2);
    assert!(
        deck_errors(&scenario).is_empty(),
        "{:?}",
        deck_errors(&scenario)
    );
}

#[test]
fn raise_the_bulwark_without_materiel_offers_only_empty_worlds_and_costs_nothing() {
    let mut scenario = Scenario::duel();
    to_ability(&mut scenario, WARDENS, "raise_the_bulwark");
    scenario.set_materiel(WARDENS, 1);
    let options = scenario.options(WARDENS);
    let varnketh = scenario.world("varnketh");
    let free = Command::BuyStructure {
        structure: StructureKind::Bastion,
        area: varnketh,
        cache: false,
    };
    assert_eq!(options, [free.clone(), Command::Done]);
    let events = kinds(&scenario.play(WARDENS, free));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::StructurePurchased { materiel: 0, .. }))
    );
    assert_eq!(scenario.state().player(WARDENS).materiel.amount(), 1);
}

#[test]
fn orders_vow_buys_an_order_upgrade_cheaper_per_bastion_world() {
    let mut scenario = Scenario::duel();
    let varnketh = scenario.world("varnketh");
    scenario.structure(WARDENS, StructureKind::Bastion, varnketh);
    to_ability(&mut scenario, WARDENS, "orders_vow");
    scenario.set_materiel(WARDENS, 0);
    assert_eq!(scenario.options(WARDENS), [Command::Execute, Command::Done]);
    scenario.play(WARDENS, Command::Execute);
    let request = scenario.request(WARDENS);
    let DecisionKind::BuyUpgrades {
        card: Some(by),
        combat,
        orders,
        ..
    } = request.kind
    else {
        panic!("not an event shop: {:?}", request.kind);
    };
    assert_eq!(by, card("orders_vow"));
    // Боевые улучшения этой картой не покупаются; «Испепеляющий залп» стоит 1 - 1 = 0.
    assert!(combat.iter().all(|o| o.unavailable.is_some()));
    let volley = orders.iter().find(|o| o.id == "searing_volley").unwrap();
    assert_eq!((volley.cost, volley.unavailable), (0, None));
    let upgrade = OrderUpgradeId("searing_volley".into());
    let events = kinds(&scenario.play(
        WARDENS,
        Command::BuyOrderUpgrade {
            upgrade: upgrade.clone(),
        },
    ));
    assert!(events.contains(&EventKind::OrderUpgradePurchased {
        seat: WARDENS,
        upgrade,
        materiel: 0
    }));
    assert!(!scenario.awaits(WARDENS, |k| matches!(k, DecisionKind::BuyUpgrades { .. })));
}

#[test]
fn orders_vow_is_not_offered_when_nothing_is_affordable() {
    let mut scenario = Scenario::duel();
    // Без бастионов скидки нет, а самое дешёвое улучшение стоит 1.
    let bastions: Vec<_> = scenario
        .state()
        .pieces()
        .structures_of(WARDENS)
        .filter(|s| s.kind == StructureKind::Bastion)
        .map(|s| s.id)
        .collect();
    for id in bastions {
        scenario.state_mut().pieces.remove_structure(id);
    }
    to_ability(&mut scenario, WARDENS, "orders_vow");
    scenario.set_materiel(WARDENS, 0);
    assert_eq!(scenario.options(WARDENS), [Command::Done]);
}

// ------------------------------------------------------------------ тактики Хора

#[test]
fn rift_offering_trades_a_novice_for_a_free_upgrade_limited_by_storms() {
    let mut scenario = Scenario::duel();
    let ioskara = scenario.world("ioskara");
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.set_materiel(CHOIR, 0);
    let options = to_ability(&mut scenario, CHOIR, "rift_offering");
    assert!(options.contains(&Command::DestroyUnit { unit: novice }));
    let events = kinds(&scenario.play(CHOIR, Command::DestroyUnit { unit: novice }));
    assert!(events.iter().any(|e| matches!(
        e,
        EventKind::UnitDestroyed { unit, cause: DestroyCause::EventCard, .. } if *unit == novice
    )));
    // У n01 один шторм на границе: даром любое улучшение уровня 0 или 1.
    let request = scenario.request(CHOIR);
    let DecisionKind::BuyUpgrades { combat, orders, .. } = request.kind else {
        panic!("not a shop");
    };
    let insight = combat.iter().find(|o| o.id == "seal_of_insight").unwrap();
    assert_eq!((insight.cost, insight.unavailable), (0, None));
    let requiem = combat.iter().find(|o| o.id == "requiem").unwrap();
    assert_eq!(requiem.unavailable, Some(Unavailable::CommandLevel));
    let hymn = orders.iter().find(|o| o.id == "storm_hymn").unwrap();
    assert_eq!((hymn.cost, hymn.unavailable), (0, None));
    let events = kinds(&scenario.play(
        CHOIR,
        Command::BuyCombatUpgrade {
            card: CombatCardId("seal_of_insight".into()),
            replace: CombatCardId("cutting_note".into()),
        },
    ));
    assert!(events.contains(&EventKind::CombatUpgradePurchased {
        seat: CHOIR,
        card: CombatCardId("seal_of_insight".into()),
        replaced: CombatCardId("cutting_note".into()),
        materiel: 0
    }));
    // Одно улучшение: лавка закрыта.
    assert!(!scenario.awaits(CHOIR, |k| matches!(k, DecisionKind::BuyUpgrades { .. })));
}

#[test]
fn rift_offering_in_a_system_without_storms_gives_only_level_zero() {
    let mut scenario = Scenario::duel();
    let home = scenario.system("home-choir");
    to_ability(&mut scenario, CHOIR, "rift_offering");
    let novice = scenario
        .state()
        .pieces()
        .units()
        .find(|u| u.owner == CHOIR && u.kind == "novice")
        .map(|u| (u.id, u.area))
        .unwrap();
    assert_eq!(scenario.state().board().area(novice.1).system, home);
    scenario.play(CHOIR, Command::DestroyUnit { unit: novice.0 });
    let DecisionKind::BuyUpgrades { orders, .. } = scenario.request(CHOIR).kind else {
        panic!("not a shop");
    };
    let wail = orders.iter().find(|o| o.id == "orbital_wail").unwrap();
    assert_eq!((wail.cost, wail.unavailable), (0, None));
    let hymn = orders.iter().find(|o| o.id == "storm_hymn").unwrap();
    assert_eq!(hymn.unavailable, Some(Unavailable::CommandLevel));
}

#[test]
fn rift_echo_draws_three_privately_and_resolves_one_tactic_without_a_storm() {
    let mut scenario = Scenario::duel();
    let options = to_ability_with(
        &mut scenario,
        CHOIR,
        &["gifts_of_the_flock", "new_voices", "void_hum", "rift_echo"],
    );
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = scenario.play(CHOIR, Command::Execute);
    let drawn = events
        .iter()
        .find(|e| matches!(e.kind, EventKind::OwnEventCardsDrawn { .. }))
        .unwrap();
    assert_eq!(drawn.visibility, Visibility::Private(CHOIR));
    // Замысел эхом не разыгрывается: выбор только из тактик.
    let request = scenario.request(CHOIR);
    assert_eq!(request.kind, DecisionKind::ChooseEventCard { drawn: 2 });
    assert_eq!(
        request.options,
        [
            Command::ChooseEventCard {
                card: card("gifts_of_the_flock")
            },
            Command::ChooseEventCard {
                card: card("new_voices")
            },
        ]
    );
    scenario.play(
        CHOIR,
        Command::ChooseEventCard {
            card: card("gifts_of_the_flock"),
        },
    );
    assert_eq!(
        scenario.request(CHOIR).kind,
        DecisionKind::ResolveEvent {
            card: card("gifts_of_the_flock")
        }
    );
    let events = kinds(&scenario.play(CHOIR, Command::Execute));
    assert!(events.contains(&EventKind::AssetGained {
        seat: CHOIR,
        kind: AssetKind::Forge
    }));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::StormMoved { .. }))
    );
    assert_eq!(scenario.state().player(CHOIR).event_deck_size(), 8);
}

#[test]
fn rift_echo_with_only_schemes_on_top_resolves_nothing() {
    let mut scenario = Scenario::duel();
    to_ability_with(
        &mut scenario,
        CHOIR,
        &["storm_turn", "ash_hymn", "void_hum", "rift_echo"],
    );
    scenario.play(CHOIR, Command::Execute);
    assert!(scenario.pending().for_seat(CHOIR).is_none_or(|r| !matches!(
        r.kind,
        DecisionKind::ChooseEventCard { .. } | DecisionKind::ResolveEvent { .. }
    )));
    assert_eq!(scenario.state().player(CHOIR).event_deck_size(), 8);
}

// ------------------------------------------------------------------ замыслы: вход в игру

#[test]
fn a_scheme_stays_in_play_and_replaces_the_previous_one() {
    let mut scenario = Scenario::duel();
    let options = to_ability_prepared(&mut scenario, CHOIR, &["void_hum"], |scenario| {
        give_scheme(scenario, CHOIR, "ash_hymn");
    });
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(CHOIR, Command::Execute));
    assert!(events.contains(&EventKind::SchemeDiscarded {
        seat: CHOIR,
        card: card("ash_hymn")
    }));
    assert!(events.contains(&EventKind::SchemeEntered {
        seat: CHOIR,
        card: card("void_hum")
    }));
    let player = scenario.state().player(CHOIR);
    assert_eq!(player.scheme, Some(card("void_hum")));
    assert_eq!(player.event_deck_size(), 7);
    assert!(player.event_deck.contains(&card("ash_hymn")));
    // Замысел в игре открыт всем.
    let view = scenario.game.view(WARDENS);
    assert_eq!(view.players[CHOIR.index()].scheme, Some(card("void_hum")));
    assert!(
        deck_errors(&scenario).is_empty(),
        "{:?}",
        deck_errors(&scenario)
    );
}

#[test]
fn a_declined_scheme_goes_back_to_the_deck() {
    let mut scenario = Scenario::duel();
    to_ability(&mut scenario, WARDENS, "signal_fire");
    scenario.play(WARDENS, Command::Done);
    let player = scenario.state().player(WARDENS);
    assert_eq!(player.scheme, None);
    assert_eq!(player.event_deck_size(), 8);
}

// ------------------------------------------------------------------ замыслы в бою

struct Fight {
    scenario: Scenario,
    osselun: AreaId,
    ioskara: AreaId,
}

fn fight() -> Fight {
    let scenario = Scenario::empty();
    Fight {
        osselun: scenario.world("osselun"),
        ioskara: scenario.world("ioskara"),
        scenario,
    }
}

#[test]
fn signal_fire_rallies_a_routed_unit_at_the_start_of_damage() {
    let Fight {
        mut scenario,
        osselun,
        ioskara,
    } = fight();
    give_scheme(&mut scenario, WARDENS, "signal_fire");
    scenario.unit(WARDENS, "plated_guard", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("dd");
    scenario.advance(CHOIR, osselun, &[novice]);
    let (asked, options) = scheme_request(&scenario, WARDENS).expect("scheme offered");
    assert_eq!(asked, card("signal_fire"));
    let rally = Command::RallyUnit {
        target: Combatant::Unit { unit: routed },
    };
    assert_eq!(options, [rally.clone(), Command::Done]);
    let events = kinds(&scenario.play(WARDENS, rally));
    assert!(events.contains(&EventKind::SchemeUsed {
        seat: WARDENS,
        card: card("signal_fire")
    }));
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: WARDENS,
        target: Combatant::Unit { unit: routed },
        area: osselun
    }));
    let player = scenario.state().player(WARDENS);
    assert_eq!(player.scheme, None);
    assert_eq!(player.event_deck_size(), 8);
}

#[test]
fn signal_fire_is_not_offered_without_a_routed_unit_or_outside_own_combat() {
    let Fight {
        mut scenario,
        osselun,
        ioskara,
    } = fight();
    give_scheme(&mut scenario, WARDENS, "signal_fire");
    scenario.unit(WARDENS, "plated_guard", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("dd");
    let events = kinds(&scenario.advance(CHOIR, osselun, &[novice]));
    assert!(scheme_request(&scenario, WARDENS).is_none());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::SchemeUsed { .. }))
    );
    assert_eq!(
        scenario.state().player(WARDENS).scheme,
        Some(card("signal_fire"))
    );
}

#[test]
fn forged_aegis_gives_two_defence_tokens_and_one_per_forge() {
    let Fight {
        mut scenario,
        osselun,
        ioskara,
    } = fight();
    give_scheme(&mut scenario, WARDENS, "forged_aegis");
    scenario.give(WARDENS, AssetKind::Forge, 2);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let (_, options) = scheme_request(&scenario, WARDENS).expect("scheme offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(WARDENS, Command::Execute));
    let defence = events
        .iter()
        .filter(|e| {
            **e == EventKind::CombatTokenGained {
                seat: WARDENS,
                face: Face::Defence,
                mirrored: false,
            }
        })
        .count();
    assert_eq!(defence, 4);
}

#[test]
fn forged_aegis_may_be_kept_for_later() {
    let Fight {
        mut scenario,
        osselun,
        ioskara,
    } = fight();
    give_scheme(&mut scenario, WARDENS, "forged_aegis");
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::CombatTokenGained { .. }))
    );
    assert_eq!(
        scenario.state().player(WARDENS).scheme,
        Some(card("forged_aegis"))
    );
}

#[test]
fn discordant_chorus_routs_an_enemy_at_the_end_of_damage() {
    let Fight {
        mut scenario,
        osselun,
        ioskara,
    } = fight();
    give_scheme(&mut scenario, CHOIR, "discordant_chorus");
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("dd");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &[guard]);
    let (_, options) = scheme_request(&scenario, CHOIR).expect("scheme offered");
    let rout = Command::RoutUnit {
        target: Combatant::Unit { unit: guard },
    };
    assert_eq!(options, [rout.clone(), Command::Done]);
    let events = kinds(&scenario.play(CHOIR, rout));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: WARDENS,
        target: Combatant::Unit { unit: guard },
        area: ioskara
    }));
}

#[test]
fn discordant_chorus_waits_for_the_end_of_the_damage_step() {
    let Fight {
        mut scenario,
        osselun,
        ioskara,
    } = fight();
    give_scheme(&mut scenario, CHOIR, "discordant_chorus");
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("dd");
    scenario.script_dice("d");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[guard]));
    // Урон уже посчитан, когда Хору предлагают замысел.
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::DamageAssessed { .. }))
    );
    scenario.play(CHOIR, Command::Done);
    assert_eq!(
        scenario.state().player(CHOIR).scheme,
        Some(card("discordant_chorus"))
    );
}

// ------------------------------------------------------------------ замысел удара

#[test]
fn beacon_ray_turns_every_strike_die_to_offence() {
    let mut scenario = Scenario::empty();
    give_scheme(&mut scenario, WARDENS, "beacon_ray");
    let home_void = scenario.area("home-wardens", Quadrant::Sw);
    let frigate = scenario.unit(WARDENS, "lantern_frigate", home_void);
    let void = scenario.area("n01", Quadrant::Ne);
    let ioskara = scenario.world("ioskara");
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.advance(WARDENS, void, &[frigate]);
    scenario.script_dice("dm");
    scenario.play(
        WARDENS,
        Command::OrbitalStrike {
            from: void,
            target: ioskara,
        },
    );
    let (_, options) = scheme_request(&scenario, WARDENS).expect("scheme offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(WARDENS, Command::Execute));
    assert!(events.contains(&EventKind::OrbitalStrikeEnded {
        seat: WARDENS,
        target: ioskara,
        damage: 2
    }));
}

#[test]
fn beacon_ray_is_not_offered_when_every_die_already_hits() {
    let mut scenario = Scenario::empty();
    give_scheme(&mut scenario, WARDENS, "beacon_ray");
    let home_void = scenario.area("home-wardens", Quadrant::Sw);
    let frigate = scenario.unit(WARDENS, "lantern_frigate", home_void);
    let void = scenario.area("n01", Quadrant::Ne);
    let ioskara = scenario.world("ioskara");
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.advance(WARDENS, void, &[frigate]);
    scenario.script_dice("oo");
    let events = kinds(&scenario.play(
        WARDENS,
        Command::OrbitalStrike {
            from: void,
            target: ioskara,
        },
    ));
    assert!(scheme_request(&scenario, WARDENS).is_none());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::OrbitalStrikeEnded { .. }))
    );
}

// ------------------------------------------------------------------ вместо раскрытия приказа

#[test]
fn long_vigil_rallies_a_system_instead_of_revealing_an_order() {
    let mut scenario = Scenario::duel();
    give_scheme(&mut scenario, WARDENS, "long_vigil");
    let varnketh = scenario.world("varnketh");
    let routed = scenario.units(WARDENS, "watcher", varnketh, 2);
    for &unit in &routed {
        scenario.rout(unit);
    }
    let home = scenario.system("home-wardens");
    let choir_home = scenario.system("home-choir");
    scenario.start_operations(
        WARDENS,
        &[
            (WARDENS, home, OrderKind::Dominate),
            (CHOIR, choir_home, OrderKind::Dominate),
        ],
    );
    let options = scenario.options(WARDENS);
    assert_eq!(
        options,
        [
            Command::RevealOrder { system: home },
            Command::UseScheme {
                card: card("long_vigil")
            }
        ]
    );
    scenario.play(
        WARDENS,
        Command::UseScheme {
            card: card("long_vigil"),
        },
    );
    // Вместо раскрытия отказаться нельзя: только выбор системы.
    let (_, options) = scheme_request(&scenario, WARDENS).unwrap();
    assert_eq!(options, [Command::ChooseSystem { system: home }]);
    let events = kinds(&scenario.play(WARDENS, Command::ChooseSystem { system: home }));
    assert!(events.contains(&EventKind::UnitsRallied {
        seat: WARDENS,
        units: routed.clone()
    }));
    // Ход перешёл к Хору, приказ Стражей остался на поле.
    assert_eq!(
        scenario.options(CHOIR),
        [Command::RevealOrder { system: choir_home }]
    );
    assert_eq!(scenario.state().orders().tops_of(WARDENS), [home]);
}

#[test]
fn long_vigil_is_not_offered_without_routed_units() {
    let mut scenario = Scenario::duel();
    give_scheme(&mut scenario, WARDENS, "long_vigil");
    let home = scenario.system("home-wardens");
    scenario.start_operations(WARDENS, &[(WARDENS, home, OrderKind::Dominate)]);
    assert_eq!(
        scenario.options(WARDENS),
        [Command::RevealOrder { system: home }]
    );
}

#[test]
fn ash_hymn_routs_an_enemy_where_the_choir_stands() {
    let mut scenario = Scenario::duel();
    give_scheme(&mut scenario, CHOIR, "ash_hymn");
    let (ioskara, jurmund) = (scenario.world("ioskara"), scenario.world("jurmund"));
    scenario.unit(CHOIR, "novice", ioskara);
    let watcher = scenario.unit(WARDENS, "watcher", jurmund);
    let choir_home = scenario.system("home-choir");
    scenario.start_operations(CHOIR, &[(CHOIR, choir_home, OrderKind::Dominate)]);
    let options = scenario.options(CHOIR);
    assert!(options.contains(&Command::UseScheme {
        card: card("ash_hymn")
    }));
    scenario.play(
        CHOIR,
        Command::UseScheme {
            card: card("ash_hymn"),
        },
    );
    let (_, options) = scheme_request(&scenario, CHOIR).unwrap();
    let rout = Command::RoutUnit {
        target: Combatant::Unit { unit: watcher },
    };
    assert_eq!(options, std::slice::from_ref(&rout));
    let events = kinds(&scenario.play(CHOIR, rout));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: WARDENS,
        target: Combatant::Unit { unit: watcher },
        area: jurmund
    }));
    assert!(scenario.state().pieces().unit(watcher).unwrap().routed);
}

#[test]
fn ash_hymn_needs_an_own_unit_in_the_enemy_system() {
    let mut scenario = Scenario::duel();
    give_scheme(&mut scenario, CHOIR, "ash_hymn");
    let jurmund = scenario.world("jurmund");
    scenario.unit(WARDENS, "watcher", jurmund);
    let choir_home = scenario.system("home-choir");
    scenario.start_operations(CHOIR, &[(CHOIR, choir_home, OrderKind::Dominate)]);
    assert_eq!(
        scenario.options(CHOIR),
        [Command::RevealOrder { system: choir_home }]
    );
}

// ------------------------------------------------------------------ замысел наступления

/// Пустоты n02 и n01: между системами лежит шторм. Корабли Хора идут из первой во вторую.
fn across_the_storm(scenario: &Scenario) -> (AreaId, AreaId, &'static str, &'static str) {
    let board = scenario.state().board();
    let void_of = |tile: &str| {
        board
            .areas_of(scenario.system(tile))
            .find(|area| area.is_void())
            .expect("a void")
            .id
    };
    assert!(board.has_storm(EAST_STORM));
    (
        void_of("n02"),
        scenario.area("n01", Quadrant::Ne),
        "herald_corvette",
        "lantern_frigate",
    )
}

/// Хор раскрывает наступление на систему цели и решает, применить ли «Гул пустоты».
fn void_hum_advance(use_scheme: bool) -> (Scenario, crate::pieces::UnitId, AreaId, Vec<EventKind>) {
    let mut scenario = Scenario::empty();
    give_scheme(&mut scenario, CHOIR, "void_hum");
    let (from, target, choir, wardens) = across_the_storm(&scenario);
    let unit = scenario.unit(CHOIR, choir, from);
    scenario.unit(WARDENS, wardens, target);
    let system = scenario.state().board().area(target).system;
    scenario.reveal(CHOIR, system, OrderKind::Advance);
    scenario.play(CHOIR, Command::Execute);
    let (_, options) = scheme_request(&scenario, CHOIR).expect("scheme offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let answer = if use_scheme {
        Command::Execute
    } else {
        Command::Done
    };
    let events = kinds(&scenario.play(CHOIR, answer));
    (scenario, unit, target, events)
}

#[test]
fn void_hum_crosses_storms_and_adds_a_morale_die_in_the_combat() {
    let (mut scenario, unit, target, events) = void_hum_advance(true);
    assert!(events.contains(&EventKind::SchemeUsed {
        seat: CHOIR,
        card: card("void_hum")
    }));
    assert!(modifiers::can_cross_storm(
        scenario.state(),
        CHOIR,
        UnitClass::Ground
    ));
    assert!(modifiers::can_cross_storm(
        scenario.state(),
        CHOIR,
        UnitClass::Ship
    ));
    scenario.script_dice("oo");
    scenario.script_dice("oo");
    let mut events = Vec::new();
    if !scenario
        .options(CHOIR)
        .contains(&Command::MoveUnit { unit, to: target })
    {
        events.extend(kinds(&scenario.play(CHOIR, Command::Done)));
    }
    events.extend(kinds(
        &scenario.play(CHOIR, Command::MoveUnit { unit, to: target }),
    ));
    while scenario.awaits(CHOIR, |k| {
        matches!(
            k,
            DecisionKind::MoveShips { .. } | DecisionKind::MoveGroundUnits { .. }
        )
    }) {
        events.extend(kinds(&scenario.play(CHOIR, Command::Done)));
    }
    assert!(events.contains(&EventKind::DieGained {
        seat: CHOIR,
        face: Face::Morale,
        rolled: false
    }));
}

fn from_area(scenario: &Scenario, unit: crate::pieces::UnitId) -> AreaId {
    let (from, ..) = across_the_storm(scenario);
    assert_eq!(scenario.state().pieces().unit(unit).unwrap().area, from);
    from
}

#[test]
fn without_void_hum_the_storm_blocks_the_advance() {
    let (scenario, unit, target, _) = void_hum_advance(false);
    assert_eq!(
        scenario.state().player(CHOIR).scheme,
        Some(card("void_hum"))
    );
    assert!(!modifiers::can_cross_storm(
        scenario.state(),
        CHOIR,
        UnitClass::Ship
    ));
    // Корабль за штормом двигаться не может: наступление кончилось без хода.
    let options = scenario
        .pending()
        .for_seat(CHOIR)
        .map(|r| r.options.clone())
        .unwrap_or_default();
    assert!(!options.contains(&Command::MoveUnit { unit, to: target }));
    assert_eq!(
        scenario.state().pieces().unit(unit).unwrap().area,
        from_area(&scenario, unit)
    );
}

// ------------------------------------------------------------------ замысел шторма

#[test]
fn storm_turn_cancels_a_storm_move_and_moves_it_elsewhere() {
    let mut scenario = Scenario::duel();
    give_scheme(&mut scenario, CHOIR, "storm_turn");
    scenario.stack_event_deck(WARDENS, &["garrison_call"]);
    scenario.start_refresh();
    // Стражи двигают восточный шторм на юг; Хор может отменить ход.
    scenario.play(
        WARDENS,
        Command::MoveStorm {
            storm: EAST_STORM,
            direction: Direction::South,
        },
    );
    let (asked, options) = scheme_request(&scenario, CHOIR).expect("scheme offered");
    assert_eq!(asked, card("storm_turn"));
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(CHOIR, Command::Execute));
    assert!(events.contains(&EventKind::StormMoveCancelled {
        seat: WARDENS,
        storm: EAST_STORM
    }));
    let request = scenario.request(CHOIR);
    assert!(matches!(request.kind, DecisionKind::MoveStorm { .. }));
    let west = Command::MoveStorm {
        storm: EAST_STORM,
        direction: Direction::West,
    };
    assert!(request.options.contains(&west));
    let events = kinds(&scenario.play(CHOIR, west));
    assert!(events.contains(&EventKind::StormMoved {
        seat: CHOIR,
        from: EAST_STORM,
        to: Border::Vertical { x: 1, y: 0 },
        direction: Direction::West
    }));
    assert!(
        !scenario
            .state()
            .board()
            .has_storm(Border::Vertical { x: 2, y: 1 })
    );
    assert_eq!(scenario.state().player(CHOIR).scheme, None);
}

#[test]
fn a_declined_storm_turn_lets_the_move_happen() {
    let mut scenario = Scenario::duel();
    give_scheme(&mut scenario, CHOIR, "storm_turn");
    scenario.stack_event_deck(WARDENS, &["garrison_call"]);
    scenario.start_refresh();
    scenario.play(
        WARDENS,
        Command::MoveStorm {
            storm: EAST_STORM,
            direction: Direction::South,
        },
    );
    let events = kinds(&scenario.play(CHOIR, Command::Done));
    assert!(events.contains(&EventKind::StormMoved {
        seat: WARDENS,
        from: EAST_STORM,
        to: Border::Vertical { x: 2, y: 1 },
        direction: Direction::South
    }));
    assert_eq!(
        scenario.state().player(CHOIR).scheme,
        Some(card("storm_turn"))
    );
}
