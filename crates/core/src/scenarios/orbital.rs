//! Орбитальный удар: когда предлагается, по каким мирам, сколько кубиков, как идёт урон.
//!
//! Корабли Стражей бьют из северо-восточной пустоты n01; оба мира n01 (Иоскара на
//! северо-западе и Юрмунд на юго-востоке) соседствуют с ней по стороне.

use crate::board::AreaId;
use crate::combat::{Combatant, DamageResult};
use crate::decision::{Command, DecisionKind};
use crate::event::{DestroyCause, EventKind};
use crate::modifiers::{Duration, Effect, Modifier, Rule, Source};
use crate::pieces::{StructureKind, UnitId};
use crate::system::Quadrant;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

struct Field {
    scenario: Scenario,
    void: AreaId,
    frigate: UnitId,
    ioskara: AreaId,
    jurmund: AreaId,
}

/// Фрегат Стражей готов войти в пустоту n01 из домашней системы.
fn field() -> Field {
    let mut scenario = Scenario::empty();
    let home_void = scenario.area("home-wardens", Quadrant::Sw);
    let frigate = scenario.unit(WARDENS, "lantern_frigate", home_void);
    Field {
        void: scenario.area("n01", Quadrant::Ne),
        ioskara: scenario.world("ioskara"),
        jurmund: scenario.world("jurmund"),
        frigate,
        scenario,
    }
}

fn strike(from: AreaId, target: AreaId) -> Command {
    Command::OrbitalStrike { from, target }
}

fn offers_strike(scenario: &Scenario) -> bool {
    scenario.awaits(WARDENS, |k| matches!(k, DecisionKind::OrbitalStrike { .. }))
}

#[test]
fn strike_is_offered_against_adjacent_enemy_worlds_and_destroys_by_offence() {
    let Field {
        mut scenario,
        void,
        frigate,
        ioskara,
        jurmund,
    } = field();
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.structure(CHOIR, StructureKind::City, jurmund);
    scenario.advance(WARDENS, void, &[frigate]);
    let request = scenario.request(WARDENS);
    assert_eq!(
        request.kind,
        DecisionKind::OrbitalStrike {
            system: scenario.system("n01")
        }
    );
    assert_eq!(
        request.options,
        [strike(void, ioskara), strike(void, jurmund), Command::Done]
    );
    scenario.script_dice("om");
    let events = kinds(&scenario.play(WARDENS, strike(void, ioskara)));
    assert!(events.contains(&EventKind::OrbitalStrikeStarted {
        seat: WARDENS,
        from: void,
        target: ioskara,
        ships: vec![frigate]
    }));
    assert!(events.contains(&EventKind::DiceRolled {
        seat: WARDENS,
        faces: crate::testkit::faces("om")
    }));
    // Одна атака при здоровье 2: послушник уцелел и не дрогнул.
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: novice },
        damage: 1,
        result: DamageResult::Ignored
    }));
    assert!(!scenario.state().pieces().unit(novice).unwrap().routed);
    assert!(events.contains(&EventKind::OrbitalStrikeEnded {
        seat: WARDENS,
        target: ioskara,
        damage: 1
    }));
    assert!(scenario.state().orbital_strike().is_none());

    let Field {
        mut scenario,
        void,
        frigate,
        ioskara,
        ..
    } = field();
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.advance(WARDENS, void, &[frigate]);
    scenario.script_dice("oo");
    let events = kinds(&scenario.play(WARDENS, strike(void, ioskara)));
    assert!(events.contains(&EventKind::UnitDestroyed {
        unit: novice,
        owner: CHOIR,
        kind: "novice".into(),
        area: ioskara,
        cause: DestroyCause::OrbitalStrike
    }));
}

#[test]
fn the_target_owner_assigns_strike_damage() {
    let Field {
        mut scenario,
        void,
        frigate,
        ioskara,
        ..
    } = field();
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.advance(WARDENS, void, &[frigate]);
    scenario.script_dice("oo");
    scenario.play(WARDENS, strike(void, ioskara));
    let request = scenario.request(CHOIR);
    assert_eq!(
        request.kind,
        DecisionKind::AssignDamage {
            area: ioskara,
            damage: 2
        }
    );
    let view = scenario.game.view(CHOIR);
    assert_eq!(view.orbital_strike.unwrap().dice.dice().len(), 2);
    let events = kinds(&scenario.play(
        CHOIR,
        Command::AssignDamage {
            target: Combatant::Unit { unit: cantor },
        },
    ));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: cantor },
        damage: 2,
        result: DamageResult::Ignored
    }));
    assert!(scenario.state().pieces().unit(novice).is_some());
    assert!(!scenario.state().pieces().unit(cantor).unwrap().routed);
}

#[test]
fn uncontrolled_friendly_and_bastion_worlds_are_not_targets() {
    let Field {
        mut scenario,
        void,
        frigate,
        ioskara,
        jurmund,
    } = field();
    scenario.unit(WARDENS, "watcher", ioskara);
    scenario.structure(CHOIR, StructureKind::Bastion, jurmund);
    scenario.unit(CHOIR, "novice", jurmund);
    let events = kinds(&scenario.advance(WARDENS, void, &[frigate]));
    assert!(!offers_strike(&scenario));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::OrderResolved { .. }))
    );
}

#[test]
fn an_ability_can_open_a_bastion_world_and_the_bastion_takes_damage() {
    let Field {
        mut scenario,
        void,
        frigate,
        jurmund,
        ..
    } = field();
    let bastion = scenario.structure(CHOIR, StructureKind::Bastion, jurmund);
    scenario.state_mut().modifiers.add(Modifier {
        owner: WARDENS,
        source: Source::Card("test".into()),
        duration: Duration::Order,
        effect: Effect::Allow(Rule::StrikeBastionWorld),
    });
    // Ещё один фрегат уже в пустоте: три кубика.
    scenario.unit(WARDENS, "lantern_frigate", void);
    scenario.advance(WARDENS, void, &[frigate]);
    assert!(scenario.options(WARDENS).contains(&strike(void, jurmund)));
    scenario.script_dice("oooo");
    let events = kinds(&scenario.play(WARDENS, strike(void, jurmund)));
    assert!(events.contains(&EventKind::StructureDestroyed {
        structure: bastion,
        owner: CHOIR,
        kind: StructureKind::Bastion,
        area: jurmund,
        cause: DestroyCause::OrbitalStrike
    }));
}

#[test]
fn routed_ships_stay_out_and_dice_are_capped_at_eight() {
    let Field {
        mut scenario,
        void,
        frigate,
        ioskara,
        ..
    } = field();
    scenario.rout(frigate);
    let beacons = scenario.units(WARDENS, "beacon_ship", void, 3);
    scenario.unit(CHOIR, "novice", ioskara);
    // Дрогнувший фрегат не двигается приказом, а корабли в пустоте остаются на месте.
    scenario.advance(WARDENS, void, &[]);
    let events = kinds(&scenario.play(WARDENS, strike(void, ioskara)));
    assert!(events.contains(&EventKind::OrbitalStrikeStarted {
        seat: WARDENS,
        from: void,
        target: ioskara,
        ships: beacons
    }));
    let dice = events
        .iter()
        .find_map(|e| match e {
            EventKind::DiceRolled { faces, .. } => Some(faces.len()),
            _ => None,
        })
        .unwrap();
    assert_eq!(dice, 8, "three ships of strength 4 roll eight dice");

    // Одни дрогнувшие корабли удара не дают.
    let Field {
        mut scenario,
        void,
        ioskara,
        ..
    } = field();
    let routed = scenario.unit(WARDENS, "lantern_frigate", void);
    scenario.rout(routed);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.advance(WARDENS, void, &[]);
    assert!(!offers_strike(&scenario));
}

#[test]
fn a_world_with_enemy_structures_only_can_be_struck_without_damage() {
    let Field {
        mut scenario,
        void,
        frigate,
        jurmund,
        ..
    } = field();
    scenario.structure(CHOIR, StructureKind::City, jurmund);
    scenario.advance(WARDENS, void, &[frigate]);
    scenario.script_dice("oo");
    let events = kinds(&scenario.play(WARDENS, strike(void, jurmund)));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::DamageSuffered { .. }))
    );
    assert!(events.contains(&EventKind::OrbitalStrikeEnded {
        seat: WARDENS,
        target: jurmund,
        damage: 2
    }));
}

#[test]
fn no_strike_after_a_combat_and_the_strike_can_be_declined() {
    let Field {
        mut scenario,
        void,
        frigate,
        ioskara,
        ..
    } = field();
    scenario.unit(CHOIR, "herald_corvette", void);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("oo");
    scenario.script_dice("mm");
    let events = kinds(&scenario.advance(WARDENS, void, &[frigate]));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::CombatEnded { .. }))
    );
    assert!(!offers_strike(&scenario));

    let Field {
        mut scenario,
        void,
        frigate,
        ioskara,
        ..
    } = field();
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.advance(WARDENS, void, &[frigate]);
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::OrbitalStrikeStarted { .. }))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::OrderResolved { .. }))
    );
}

#[test]
fn diagonal_worlds_are_out_of_reach() {
    let mut scenario = Scenario::empty();
    // n02 лежит стороной b: миры на севере, пустоты на юге.
    let void = scenario.area("n02", Quadrant::Se);
    scenario.unit(WARDENS, "lantern_frigate", void);
    let praxum = scenario.world("praxum");
    let rhovane = scenario.world("rhovane");
    scenario.unit(CHOIR, "novice", praxum);
    scenario.unit(CHOIR, "novice", rhovane);
    scenario.advance(WARDENS, void, &[]);
    assert_eq!(
        scenario.options(WARDENS),
        [strike(void, rhovane), Command::Done]
    );
}
