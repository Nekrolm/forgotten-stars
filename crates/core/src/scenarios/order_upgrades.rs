//! Улучшения приказов: где спрашиваются, что делают, раз за раунд и не при отложенном
//! приказе. На каждое улучшение — обычный и крайний случай.

use crate::board::AreaId;
use crate::combat::{Combatant, DamageResult};
use crate::content::OrderUpgradeId;
use crate::decision::{Command, DecisionKind};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::event::{DestroyCause, EventKind, PlacementSource};
use crate::modifiers;
use crate::orders::OrderKind;
use crate::pieces::{StructureKind, UnitClass};
use crate::player::Seat;
use crate::system::Quadrant;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

fn id(upgrade: &str) -> OrderUpgradeId {
    OrderUpgradeId(upgrade.into())
}

fn give_upgrade(scenario: &mut Scenario, seat: Seat, upgrade: &str) {
    scenario
        .state_mut()
        .player_mut(seat)
        .order_upgrades
        .push(id(upgrade));
}

/// Открытый вопрос об улучшении приказа: какое улучшение и варианты.
fn upgrade_request(scenario: &Scenario, seat: Seat) -> Option<(OrderUpgradeId, Vec<Command>)> {
    let request = scenario.pending().for_seat(seat).cloned()?;
    match request.kind {
        DecisionKind::UseOrderUpgrade { upgrade } => Some((upgrade, request.options)),
        _ => None,
    }
}

fn used(events: &[EventKind], seat: Seat, upgrade: &str) -> bool {
    events.contains(&EventKind::OrderUpgradeUsed {
        seat,
        upgrade: id(upgrade),
    })
}

fn is_used(scenario: &Scenario, seat: Seat, upgrade: &str) -> bool {
    scenario
        .state()
        .player(seat)
        .used_upgrades
        .contains(&id(upgrade))
}

/// Отказаться от всех покупок и шагов, пока ядро ждёт решений этих видов.
fn skip(
    scenario: &mut Scenario,
    seat: Seat,
    kind: impl Fn(&DecisionKind) -> bool,
) -> Vec<EventKind> {
    let mut events = Vec::new();
    while scenario.awaits(seat, &kind) {
        events.extend(kinds(&scenario.play(seat, Command::Done)));
    }
    events
}

// --- Стратегия: замена постройки при раскрытии -------------------------------------------

#[test]
fn stronghold_refit_swaps_an_own_structure_when_strategize_is_executed() {
    let mut scenario = Scenario::duel();
    give_upgrade(&mut scenario, WARDENS, "stronghold_refit");
    let osselun = scenario.world("osselun");
    let home = scenario.system("home-wardens");
    // Стратегию нельзя отложить: она исполняется сразу после раскрытия.
    scenario.reveal(WARDENS, home, OrderKind::Strategize);
    let (upgrade, options) = upgrade_request(&scenario, WARDENS).expect("refit offered");
    assert_eq!(upgrade, id("stronghold_refit"));
    let swap = Command::SwapStructure {
        area: osselun,
        from: StructureKind::Factory,
        to: StructureKind::City,
    };
    assert!(options.contains(&swap));
    assert!(!options.contains(&Command::SwapStructure {
        area: osselun,
        from: StructureKind::Factory,
        to: StructureKind::Factory,
    }));
    assert_eq!(options.last(), Some(&Command::Done));
    let events = kinds(&scenario.play(WARDENS, swap));
    assert!(used(&events, WARDENS, "stronghold_refit"));
    assert!(events.contains(&EventKind::StructureSwapped {
        seat: WARDENS,
        area: osselun,
        from: StructureKind::Factory,
        to: StructureKind::City,
    }));
    let kinds_here: Vec<_> = scenario
        .state()
        .pieces()
        .structures_in(osselun)
        .map(|s| s.kind)
        .collect();
    assert_eq!(kinds_here, [StructureKind::City]);
    // Уровень командования вырос сразу: лавка открылась уже с новым уровнем.
    assert!(scenario.awaits(WARDENS, |k| matches!(k, DecisionKind::BuyUpgrades { .. })));
    let view = scenario.game.view(WARDENS);
    let own = &view.players[WARDENS.index()].order_upgrades;
    assert!(
        own.iter()
            .any(|u| u.upgrade == id("stronghold_refit") && u.used)
    );
}

#[test]
fn stronghold_refit_is_asked_once_a_round_and_may_be_declined() {
    let mut scenario = Scenario::duel();
    give_upgrade(&mut scenario, WARDENS, "stronghold_refit");
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Strategize);
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::OrderUpgradeUsed { .. }))
    );
    assert!(!is_used(&scenario, WARDENS, "stronghold_refit"));
    assert!(scenario.awaits(WARDENS, |k| matches!(k, DecisionKind::BuyUpgrades { .. })));

    // Применённое в этом раунде улучшение больше не спрашивается.
    let mut scenario = Scenario::duel();
    give_upgrade(&mut scenario, WARDENS, "stronghold_refit");
    scenario
        .state_mut()
        .player_mut(WARDENS)
        .used_upgrades
        .push(id("stronghold_refit"));
    scenario.reveal(WARDENS, home, OrderKind::Strategize);
    assert!(upgrade_request(&scenario, WARDENS).is_none());
}

#[test]
fn stronghold_refit_keeps_an_extra_bastion_beside_another_structure() {
    let mut scenario = Scenario::duel();
    give_upgrade(&mut scenario, WARDENS, "stronghold_refit");
    let osselun = scenario.world("osselun");
    scenario.structure(WARDENS, StructureKind::Bastion, osselun);
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Strategize);
    let (_, options) = upgrade_request(&scenario, WARDENS).expect("refit offered");
    assert!(!options.iter().any(|o| matches!(
        o,
        Command::SwapStructure { area, from: StructureKind::Bastion, .. } if *area == osselun
    )));
    // Фабрика рядом с бастионом может стать городом, но не вторым бастионом.
    assert!(options.contains(&Command::SwapStructure {
        area: osselun,
        from: StructureKind::Factory,
        to: StructureKind::City,
    }));
    assert!(!options.contains(&Command::SwapStructure {
        area: osselun,
        from: StructureKind::Factory,
        to: StructureKind::Bastion,
    }));
}

#[test]
fn used_upgrades_are_ready_again_after_the_round() {
    let mut scenario = Scenario::duel();
    give_upgrade(&mut scenario, WARDENS, "stronghold_refit");
    scenario
        .state_mut()
        .player_mut(WARDENS)
        .used_upgrades
        .push(id("stronghold_refit"));
    scenario.start_refresh();
    scenario.finish_refresh();
    assert!(scenario.state().player(WARDENS).used_upgrades.is_empty());
    assert!(
        scenario
            .state()
            .player(WARDENS)
            .upgrade_ready(&id("stronghold_refit"))
    );
}

// --- Развёртывание: бастионы как фабрики -------------------------------------------------

/// Стражи: фабрика на Оссельуне и бастион на Варнкете, по дозорному на каждом.
fn bastion_home(with_bastion: bool) -> Scenario {
    let mut scenario = Scenario::empty();
    give_upgrade(&mut scenario, WARDENS, "bastion_forges");
    let osselun = scenario.world("osselun");
    let varnketh = scenario.world("varnketh");
    scenario.structure(WARDENS, StructureKind::Factory, osselun);
    scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(WARDENS, "watcher", varnketh);
    if with_bastion {
        scenario.structure(WARDENS, StructureKind::Bastion, varnketh);
    }
    scenario.set_materiel(WARDENS, 10);
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Deploy);
    scenario.play(WARDENS, Command::Execute);
    scenario
}

fn remaining(scenario: &Scenario) -> u8 {
    match scenario.request(WARDENS).kind {
        DecisionKind::DeployUnits { remaining, .. } => remaining,
        other => panic!("not a deploy: {other:?}"),
    }
}

#[test]
fn bastion_forges_count_bastions_as_factories_minus_one_each() {
    let mut scenario = bastion_home(true);
    let (_, options) = upgrade_request(&scenario, WARDENS).expect("forges offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(WARDENS, Command::Execute));
    assert!(used(&events, WARDENS, "bastion_forges"));
    // Оссельун 3 + Варнкет 2 − 1 за бастион.
    assert_eq!(remaining(&scenario), 4);
    let varnketh = scenario.world("varnketh");
    assert!(scenario.options(WARDENS).iter().any(|o| matches!(
        o,
        Command::BuyUnit { area, .. } if *area == varnketh
    )));
}

#[test]
fn bastion_forges_need_a_bastion_and_can_be_declined() {
    let scenario = bastion_home(false);
    assert!(upgrade_request(&scenario, WARDENS).is_none());
    assert_eq!(remaining(&scenario), 3);

    let mut scenario = bastion_home(true);
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(!used(&events, WARDENS, "bastion_forges"));
    assert_eq!(remaining(&scenario), 3);
}

// --- Развёртывание: покупка отряда после приказа ------------------------------------------

/// Хор: фабрика и два послушника на Сафраксе, города на Келемне и Ундреле (уровень 2).
fn summoning(materiel: u8, defer: bool) -> Scenario {
    let mut scenario = Scenario::empty();
    give_upgrade(&mut scenario, CHOIR, "summoning_rite");
    let saphrax = scenario.world("saphrax");
    scenario.structure(CHOIR, StructureKind::Factory, saphrax);
    scenario.units(CHOIR, "novice", saphrax, 2);
    for world in ["kelemna", "undrel"] {
        let area = scenario.world(world);
        scenario.structure(CHOIR, StructureKind::City, area);
    }
    scenario.set_materiel(CHOIR, materiel);
    let home = scenario.system("home-choir");
    scenario.reveal(CHOIR, home, OrderKind::Deploy);
    if defer {
        scenario.play(CHOIR, Command::Defer);
    } else {
        scenario.play(CHOIR, Command::Execute);
        skip(&mut scenario, CHOIR, |k| {
            matches!(
                k,
                DecisionKind::DeployUnits { .. } | DecisionKind::DeployStructure { .. }
            )
        });
    }
    scenario
}

#[test]
fn summoning_rite_buys_a_unit_after_deploy_cheaper_per_novice() {
    let mut scenario = summoning(2, false);
    let saphrax = scenario.world("saphrax");
    let (upgrade, options) = upgrade_request(&scenario, CHOIR).expect("rite offered");
    assert_eq!(upgrade, id("summoning_rite"));
    let units: Vec<&str> = options
        .iter()
        .filter_map(|o| match o {
            Command::BuyUnit { unit, .. } => Some(unit.as_str()),
            _ => None,
        })
        .collect();
    // Жнец уровня 2 стоит 4 − 2 послушника; голос Разлома выше уровня 2, крейсеру нужна
    // кузня, корвету некуда встать: своей пустоты в системе нет.
    assert!(units.contains(&"bone_reaper"));
    assert!(!units.contains(&"rift_voice"));
    assert!(!units.contains(&"cathedral_cruiser"));
    assert!(!units.contains(&"herald_corvette"));
    let buy = Command::BuyUnit {
        unit: "bone_reaper".into(),
        area: saphrax,
        cache: false,
        forge_for_level: false,
    };
    let events = kinds(&scenario.play(CHOIR, buy));
    assert!(used(&events, CHOIR, "summoning_rite"));
    assert!(events.iter().any(|e| matches!(
        e,
        EventKind::UnitPurchased { kind, materiel: 2, area, .. } if kind == "bone_reaper" && *area == saphrax
    )));
    assert_eq!(scenario.state().player(CHOIR).materiel.amount(), 0);
}

#[test]
fn summoning_rite_is_optional_and_not_offered_for_a_deferred_deploy() {
    let mut scenario = summoning(2, false);
    let events = kinds(&scenario.play(CHOIR, Command::Done));
    assert!(!used(&events, CHOIR, "summoning_rite"));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::UnitPurchased { .. }))
    );

    let scenario = summoning(2, true);
    assert!(upgrade_request(&scenario, CHOIR).is_none());
    assert!(!is_used(&scenario, CHOIR, "summoning_rite"));
}

// --- Стратегия: лишние жетоны на колоду событий ---------------------------------------------

fn whispers() -> Scenario {
    let mut scenario = Scenario::empty();
    give_upgrade(&mut scenario, CHOIR, "whispered_designs");
    let saphrax = scenario.world("saphrax");
    scenario.unit(CHOIR, "novice", saphrax);
    let home = scenario.system("home-choir");
    scenario.reveal(CHOIR, home, OrderKind::Strategize);
    skip(&mut scenario, CHOIR, |k| {
        matches!(k, DecisionKind::BuyUpgrades { .. })
    });
    scenario
}

#[test]
fn whispered_designs_put_two_more_tokens_on_the_event_deck() {
    let mut scenario = whispers();
    let (_, options) = upgrade_request(&scenario, CHOIR).expect("designs offered");
    assert!(options.contains(&Command::AddEventToken {
        kind: OrderKind::Deploy
    }));
    let before = scenario.state().player(CHOIR).event_deck_orders.len();
    let events = kinds(&scenario.play(
        CHOIR,
        Command::AddEventToken {
            kind: OrderKind::Deploy,
        },
    ));
    assert!(used(&events, CHOIR, "whispered_designs"));
    let (_, options) = upgrade_request(&scenario, CHOIR).expect("second token");
    assert!(options.contains(&Command::AddEventToken {
        kind: OrderKind::Advance
    }));
    let events = kinds(&scenario.play(
        CHOIR,
        Command::AddEventToken {
            kind: OrderKind::Advance,
        },
    ));
    assert!(events.contains(&EventKind::EventTokenAdded {
        seat: CHOIR,
        kind: OrderKind::Advance
    }));
    assert!(upgrade_request(&scenario, CHOIR).is_none());
    let player = scenario.state().player(CHOIR);
    assert_eq!(player.event_deck_orders.len(), before + 2);
}

#[test]
fn whispered_designs_may_stop_after_one_token_or_be_declined() {
    let mut scenario = whispers();
    scenario.play(
        CHOIR,
        Command::AddEventToken {
            kind: OrderKind::Dominate,
        },
    );
    let before = scenario.state().player(CHOIR).event_deck_orders.len();
    scenario.play(CHOIR, Command::Done);
    assert!(upgrade_request(&scenario, CHOIR).is_none());
    assert_eq!(
        scenario.state().player(CHOIR).event_deck_orders.len(),
        before
    );

    let mut scenario = whispers();
    let events = kinds(&scenario.play(CHOIR, Command::Done));
    assert!(!used(&events, CHOIR, "whispered_designs"));
}

// --- Наступление: подкрепление вдали от своих миров и штормы --------------------------------

/// Фрегат Стражей входит в пустоту n01, где стоит корвет Хора.
fn campaign(own_world_there: bool) -> Vec<EventKind> {
    let mut scenario = Scenario::empty();
    give_upgrade(&mut scenario, WARDENS, "distant_campaign");
    let home_void = scenario.area("home-wardens", Quadrant::Sw);
    let frigate = scenario.unit(WARDENS, "lantern_frigate", home_void);
    let void = scenario.area("n01", Quadrant::Ne);
    scenario.unit(CHOIR, "herald_corvette", void);
    if own_world_there {
        let ioskara = scenario.world("ioskara");
        scenario.unit(WARDENS, "watcher", ioskara);
    }
    kinds(&scenario.advance(WARDENS, void, &[frigate]))
}

#[test]
fn distant_campaign_gives_a_reinforcement_for_a_combat_away_from_own_worlds() {
    let events = campaign(false);
    assert!(used(&events, WARDENS, "distant_campaign"));
    let gained = events
        .iter()
        .position(|e| {
            *e == EventKind::AssetGained {
                seat: WARDENS,
                kind: AssetKind::Reinforcement,
            }
        })
        .expect("token gained");
    let started = events
        .iter()
        .position(|e| matches!(e, EventKind::CombatStarted { .. }))
        .expect("combat started");
    assert!(gained < started);
}

#[test]
fn distant_campaign_does_nothing_with_an_own_world_in_the_system() {
    let events = campaign(true);
    assert!(!used(&events, WARDENS, "distant_campaign"));
    assert!(!events.contains(&EventKind::AssetGained {
        seat: WARDENS,
        kind: AssetKind::Reinforcement,
    }));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::CombatStarted { .. }))
    );
}

/// Корвет Хора в пустоте n02 за штормом; наступление на n01.
fn storm_hymn(blocked: bool) -> (Scenario, crate::pieces::UnitId, AreaId) {
    let mut scenario = Scenario::empty();
    give_upgrade(&mut scenario, CHOIR, "storm_hymn");
    let from = if blocked {
        scenario
            .state()
            .board()
            .areas_of(scenario.system("n02"))
            .find(|area| area.is_void())
            .expect("a void")
            .id
    } else {
        scenario.area("n01", Quadrant::Ne)
    };
    let corvette = scenario.unit(CHOIR, "herald_corvette", from);
    let target = scenario.area("n01", Quadrant::Ne);
    let system = scenario.system("n01");
    scenario.reveal(CHOIR, system, OrderKind::Advance);
    scenario.play(CHOIR, Command::Execute);
    (scenario, corvette, target)
}

#[test]
fn storm_hymn_lets_ships_cross_storms_during_the_advance() {
    let (mut scenario, corvette, target) = storm_hymn(true);
    let (upgrade, options) = upgrade_request(&scenario, CHOIR).expect("hymn offered");
    assert_eq!(upgrade, id("storm_hymn"));
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(CHOIR, Command::Execute));
    assert!(used(&events, CHOIR, "storm_hymn"));
    assert!(modifiers::can_cross_storm(
        scenario.state(),
        CHOIR,
        UnitClass::Ship
    ));
    assert!(!modifiers::can_cross_storm(
        scenario.state(),
        CHOIR,
        UnitClass::Ground
    ));
    assert!(scenario.options(CHOIR).contains(&Command::MoveUnit {
        unit: corvette,
        to: target
    }));
}

#[test]
fn storm_hymn_is_not_asked_without_a_blocked_ship_and_may_be_declined() {
    let (scenario, _, _) = storm_hymn(false);
    assert!(upgrade_request(&scenario, CHOIR).is_none());

    let (mut scenario, corvette, target) = storm_hymn(true);
    scenario.play(CHOIR, Command::Done);
    assert!(!is_used(&scenario, CHOIR, "storm_hymn"));
    let moves = scenario
        .pending()
        .for_seat(CHOIR)
        .map(|r| r.options.clone())
        .unwrap_or_default();
    assert!(!moves.contains(&Command::MoveUnit {
        unit: corvette,
        to: target
    }));
}

// --- Орбитальный удар ---------------------------------------------------------------------

/// Корабль игрока `seat` уже стоит в пустоте n01; на Иоскаре отряд противника, по желанию
/// с бастионом. Игрок раскрывает наступление на n01 и ждёт выбора удара.
fn strike_field(
    seat: Seat,
    upgrade: &str,
    defender: &str,
    bastion: bool,
) -> (Scenario, AreaId, AreaId, crate::pieces::UnitId) {
    let mut scenario = Scenario::empty();
    give_upgrade(&mut scenario, seat, upgrade);
    let other = if seat == WARDENS { CHOIR } else { WARDENS };
    let ship = if seat == WARDENS {
        "lantern_frigate"
    } else {
        "herald_corvette"
    };
    let void = scenario.area("n01", Quadrant::Ne);
    scenario.unit(seat, ship, void);
    let ioskara = scenario.world("ioskara");
    let unit = scenario.unit(other, defender, ioskara);
    if bastion {
        scenario.structure(other, StructureKind::Bastion, ioskara);
    }
    let system = scenario.system("n01");
    scenario.reveal(seat, system, OrderKind::Advance);
    scenario.play(seat, Command::Execute);
    skip(&mut scenario, seat, |k| {
        matches!(
            k,
            DecisionKind::MoveShips { .. } | DecisionKind::MoveGroundUnits { .. }
        )
    });
    (scenario, void, ioskara, unit)
}

fn strike(from: AreaId, target: AreaId) -> Command {
    Command::OrbitalStrike { from, target }
}

#[test]
fn searing_volley_adds_a_die_and_turns_morale_into_offence() {
    let (mut scenario, void, ioskara, novice) =
        strike_field(WARDENS, "searing_volley", "novice", false);
    scenario.play(WARDENS, strike(void, ioskara));
    let (_, options) = upgrade_request(&scenario, WARDENS).expect("declared before the roll");
    assert_eq!(options, [Command::Execute, Command::Done]);
    scenario.script_dice("omd");
    let events = kinds(&scenario.play(WARDENS, Command::Execute));
    assert!(used(&events, WARDENS, "searing_volley"));
    assert!(events.contains(&EventKind::DiceRolled {
        seat: WARDENS,
        faces: crate::testkit::faces("omd")
    }));
    let (_, options) = upgrade_request(&scenario, WARDENS).expect("convert after the roll");
    assert_eq!(
        options,
        [Command::ConvertDie { from: Face::Morale }, Command::Done]
    );
    let events = kinds(&scenario.play(WARDENS, Command::ConvertDie { from: Face::Morale }));
    assert!(events.contains(&EventKind::DieConverted {
        seat: WARDENS,
        from: Face::Morale,
        to: Face::Offence
    }));
    assert!(events.contains(&EventKind::UnitDestroyed {
        unit: novice,
        owner: CHOIR,
        kind: "novice".into(),
        area: ioskara,
        cause: DestroyCause::OrbitalStrike
    }));
}

#[test]
fn searing_volley_declined_keeps_the_plain_roll() {
    let (mut scenario, void, ioskara, novice) =
        strike_field(WARDENS, "searing_volley", "novice", false);
    scenario.play(WARDENS, strike(void, ioskara));
    scenario.script_dice("om");
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(events.contains(&EventKind::DiceRolled {
        seat: WARDENS,
        faces: crate::testkit::faces("om")
    }));
    assert!(!is_used(&scenario, WARDENS, "searing_volley"));
    assert!(scenario.state().pieces().unit(novice).is_some());
}

#[test]
fn orbital_wail_spends_morale_to_rout_damaged_survivors() {
    let (mut scenario, void, ioskara, guard) =
        strike_field(CHOIR, "orbital_wail", "plated_guard", false);
    scenario.play(CHOIR, strike(void, ioskara));
    scenario.script_dice("oom");
    scenario.play(CHOIR, Command::Execute);
    let (_, options) = upgrade_request(&scenario, CHOIR).expect("spend morale");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(CHOIR, Command::Execute));
    assert!(events.contains(&EventKind::DiceLost {
        seat: CHOIR,
        face: Face::Morale,
        count: 1,
        spent: true
    }));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: WARDENS,
        target: Combatant::Unit { unit: guard },
        damage: 2,
        result: DamageResult::Ignored
    }));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: WARDENS,
        target: Combatant::Unit { unit: guard },
        area: ioskara
    }));
    assert!(scenario.state().pieces().unit(guard).unwrap().routed);
}

#[test]
fn orbital_wail_without_a_morale_die_routs_nobody() {
    let (mut scenario, void, ioskara, guard) =
        strike_field(CHOIR, "orbital_wail", "plated_guard", false);
    scenario.play(CHOIR, strike(void, ioskara));
    scenario.script_dice("ood");
    let events = kinds(&scenario.play(CHOIR, Command::Execute));
    assert!(used(&events, CHOIR, "orbital_wail"));
    assert!(upgrade_request(&scenario, CHOIR).is_none());
    assert!(!scenario.state().pieces().unit(guard).unwrap().routed);
}

#[test]
fn landing_under_fire_strikes_a_bastion_world_and_lands_a_guard() {
    let (mut scenario, void, ioskara, novice) =
        strike_field(WARDENS, "landing_under_fire", "novice", true);
    assert!(scenario.options(WARDENS).contains(&strike(void, ioskara)));
    scenario.script_dice("dd");
    let events = kinds(&scenario.play(WARDENS, strike(void, ioskara)));
    // Цель с бастионом объявляет улучшение вместе с выбором цели.
    assert!(used(&events, WARDENS, "landing_under_fire"));
    let (_, options) = upgrade_request(&scenario, WARDENS).expect("spend defence");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(WARDENS, Command::Execute));
    assert!(events.contains(&EventKind::DiceLost {
        seat: WARDENS,
        face: Face::Defence,
        count: 2,
        spent: true
    }));
    assert!(events.iter().any(|e| matches!(
        e,
        EventKind::UnitPlaced { kind, area, source: PlacementSource::OrderUpgrade(_), .. }
            if kind == "plated_guard" && *area == ioskara
    )));
    let ended = events
        .iter()
        .position(|e| matches!(e, EventKind::OrbitalStrikeEnded { .. }))
        .expect("strike ended");
    let combat = events
        .iter()
        .position(|e| matches!(e, EventKind::CombatStarted { area, .. } if *area == ioskara))
        .expect("combat after the strike");
    assert!(ended < combat);
    assert!(scenario.state().pieces().unit(novice).is_some());
}

#[test]
fn landing_under_fire_needs_two_defence_dice_and_a_ready_upgrade() {
    let (mut scenario, void, ioskara, _) =
        strike_field(WARDENS, "landing_under_fire", "novice", true);
    scenario.script_dice("do");
    scenario.play(WARDENS, strike(void, ioskara));
    assert!(upgrade_request(&scenario, WARDENS).is_none());

    // Улучшение уже применено в этом раунде: мир с бастионом не цель.
    let mut scenario = Scenario::empty();
    give_upgrade(&mut scenario, WARDENS, "landing_under_fire");
    scenario
        .state_mut()
        .player_mut(WARDENS)
        .used_upgrades
        .push(id("landing_under_fire"));
    let void = scenario.area("n01", Quadrant::Ne);
    scenario.unit(WARDENS, "lantern_frigate", void);
    let ioskara = scenario.world("ioskara");
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.structure(CHOIR, StructureKind::Bastion, ioskara);
    let system = scenario.system("n01");
    scenario.reveal(WARDENS, system, OrderKind::Advance);
    scenario.play(WARDENS, Command::Execute);
    skip(&mut scenario, WARDENS, |k| {
        matches!(
            k,
            DecisionKind::MoveShips { .. } | DecisionKind::MoveGroundUnits { .. }
        )
    });
    assert!(!scenario.awaits(WARDENS, |k| matches!(k, DecisionKind::OrbitalStrike { .. })));
}

#[test]
fn crushing_chorale_makes_the_defender_destroy_a_unit_or_structure() {
    let (mut scenario, void, ioskara, watcher) =
        strike_field(CHOIR, "crushing_chorale", "watcher", true);
    scenario.script_dice("dd");
    scenario.play(CHOIR, strike(void, ioskara));
    scenario.play(CHOIR, Command::Execute);
    let request = scenario.request(WARDENS);
    assert_eq!(
        request.kind,
        DecisionKind::DestroyForUpgrade {
            upgrade: id("crushing_chorale"),
            area: ioskara
        }
    );
    let bastion = scenario
        .state()
        .pieces()
        .structures_in(ioskara)
        .next()
        .unwrap()
        .id;
    assert_eq!(
        request.options,
        [
            Command::DestroyUnit { unit: watcher },
            Command::DestroyStructure { structure: bastion }
        ]
    );
    let events = kinds(&scenario.play(WARDENS, Command::DestroyStructure { structure: bastion }));
    assert!(events.contains(&EventKind::StructureDestroyed {
        structure: bastion,
        owner: WARDENS,
        kind: StructureKind::Bastion,
        area: ioskara,
        cause: DestroyCause::OrderUpgrade
    }));
    assert!(scenario.state().pieces().unit(watcher).is_some());
}

#[test]
fn crushing_chorale_without_two_defence_dice_only_opens_the_bastion_world() {
    let (mut scenario, void, ioskara, watcher) =
        strike_field(CHOIR, "crushing_chorale", "watcher", true);
    scenario.script_dice("od");
    let events = kinds(&scenario.play(CHOIR, strike(void, ioskara)));
    assert!(used(&events, CHOIR, "crushing_chorale"));
    // Один значок атаки: урон распределяет владелец, бастион тоже может его принять.
    let pending = scenario.pending();
    let request = pending.for_seat(WARDENS);
    assert!(request.is_none_or(|r| matches!(r.kind, DecisionKind::AssignDamage { .. })));
    assert!(upgrade_request(&scenario, CHOIR).is_none());
    let _ = watcher;
}
