//! Бой без способностей карт: подготовка, раунды исполнения, урон, итог, отступление,
//! захват построек.
//!
//! Позиции собираются на пустом поле. Атакующие Стражи входят на Иоскару (n01, северо-запад)
//! с Оссэлуна (домашняя система, северо-восток), соседнего мира через границу систем.

use crate::board::AreaId;
use crate::combat::{
    self, CombatCardId, CombatSetup, Combatant, DamageResult, RetreatBlocked, Victory,
};
use crate::decision::{Command, DecisionKind};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::effects;
use crate::engine::Game;
use crate::engine::frame::Ctx;
use crate::event::{DestroyCause, EventKind};
use crate::modifiers::{Duration, Effect, Modifier, Rule, Source};
use crate::orders::OrderKind;
use crate::pieces::{StructureKind, UnitId};
use crate::state::GameState;
use crate::system::Quadrant;
use crate::testkit::{CHOIR, Scenario, WARDENS, content, kinds};
use crate::triggers::{Trigger, TriggerEvent, Whose};

struct Field {
    scenario: Scenario,
    osselun: AreaId,
    ioskara: AreaId,
    jurmund: AreaId,
}

fn field() -> Field {
    let scenario = Scenario::empty();
    Field {
        osselun: scenario.world("osselun"),
        ioskara: scenario.world("ioskara"),
        jurmund: scenario.world("jurmund"),
        scenario,
    }
}

fn count(events: &[EventKind], test: impl Fn(&EventKind) -> bool) -> usize {
    events.iter().filter(|e| test(e)).count()
}

fn rolled(events: &[EventKind], seat: crate::player::Seat) -> Vec<Face> {
    events
        .iter()
        .find_map(|e| match e {
            EventKind::DiceRolled { seat: s, faces } if *s == seat => Some(faces.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{seat:?} rolled no dice"))
}

fn decided(events: &[EventKind]) -> (crate::player::Seat, Victory) {
    events
        .iter()
        .find_map(|e| match e {
            EventKind::CombatDecided { winner, by, .. } => Some((*winner, *by)),
            _ => None,
        })
        .expect("combat was decided")
}

fn modifier(seat: crate::player::Seat, effect: Effect) -> Modifier {
    Modifier {
        owner: seat,
        source: Source::Card("test".into()),
        duration: Duration::Combat,
        effect,
    }
}

#[test]
fn defender_without_standing_forces_loses_at_once_and_structures_change_hands() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    let city = scenario.structure(CHOIR, StructureKind::City, ioskara);
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[watcher]));
    assert_eq!(decided(&events), (WARDENS, Victory::Unopposed));
    assert_eq!(
        count(&events, |e| matches!(e, EventKind::DiceRolled { .. })),
        0
    );
    assert!(events.contains(&EventKind::StructureCaptured {
        structure: city,
        kind: StructureKind::City,
        area: ioskara,
        from: CHOIR,
        to: WARDENS
    }));
    assert_eq!(
        scenario.state().pieces().structure(city).unwrap().owner,
        WARDENS
    );
    assert!(scenario.state().combat().is_none());
}

#[test]
fn routed_defenders_of_an_unopposed_world_retreat_to_a_friendly_world() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        jurmund,
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(novice);
    // Свой корабль в пустоте даёт путь до Юрмунда.
    scenario.unit(CHOIR, "herald_corvette", scenario.area("n01", Quadrant::Ne));
    scenario.unit(CHOIR, "novice", jurmund);
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[watcher]));
    assert_eq!(decided(&events), (WARDENS, Victory::Unopposed));
    assert!(events.contains(&EventKind::UnitsRetreated {
        seat: CHOIR,
        units: vec![novice],
        from: ioskara,
        to: jurmund
    }));
    let novice = scenario.state().pieces().unit(novice).unwrap();
    assert_eq!(novice.area, jurmund);
    assert!(novice.routed);
}

#[test]
fn retreating_units_with_nowhere_to_go_are_destroyed() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(novice);
    // Оссэлун — откуда пришли атакующие, домашняя система — их соседняя система;
    // других соседних миров у Иоскары нет, а до Юрмунда нет своего пути.
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[watcher]));
    assert!(events.contains(&EventKind::RetreatImpossible {
        seat: CHOIR,
        area: ioskara,
        reason: RetreatBlocked::NoArea,
    }));
    assert!(events.contains(&EventKind::UnitDestroyed {
        unit: novice,
        owner: CHOIR,
        kind: "novice".into(),
        area: ioskara,
        cause: DestroyCause::NoRetreat
    }));
}

#[test]
fn dice_come_from_standing_units_and_bastions_and_morale_decides_after_three_rounds() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    let bastion = scenario.structure(CHOIR, StructureKind::Bastion, ioskara);
    scenario.unit(CHOIR, "novice", ioskara);
    let routed = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(routed);
    // Сила 2 + 1 у атакующего; 2 (бастион) + 1 у защитника, дрогнувший кубиков не даёт.
    scenario.script_dice("ddd" /* атакующий */);
    scenario.script_dice("ddd" /* защитник */);
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[guard, watcher]));
    assert_eq!(rolled(&events, WARDENS).len(), 3);
    assert_eq!(rolled(&events, CHOIR).len(), 3);
    assert_eq!(
        count(&events, |e| matches!(
            e,
            EventKind::ExecutionRoundStarted { .. }
        )),
        3
    );
    // 3 + 2 у атакующего; 2 (недрогнувший послушник) + 2 (бастион) у защитника.
    assert!(events.contains(&EventKind::MoraleCompared {
        attacker: 5,
        defender: 4
    }));
    assert_eq!(decided(&events), (WARDENS, Victory::Morale));
    // Защитникам некуда отступить, бастион переходит к победителю.
    assert_eq!(scenario.state().pieces().unit_count(CHOIR, ioskara), 0);
    assert_eq!(
        scenario.state().pieces().structure(bastion).unwrap().owner,
        WARDENS
    );
}

#[test]
fn no_more_than_eight_dice_are_rolled() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let arks = scenario.units(WARDENS, "siege_ark", osselun, 5);
    scenario.unit(CHOIR, "novice", ioskara);
    let events = kinds(&scenario.advance(WARDENS, ioskara, &arks));
    assert_eq!(rolled(&events, WARDENS).len(), 8);
}

#[test]
fn morale_tie_goes_to_the_defender_and_the_attacker_retreats_where_it_came_from() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("dd");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[watcher]));
    assert!(events.contains(&EventKind::MoraleCompared {
        attacker: 2,
        defender: 2
    }));
    assert_eq!(decided(&events), (CHOIR, Victory::Morale));
    // Оссэлун опустел и стал ничьим: туда отступать можно.
    assert!(events.contains(&EventKind::UnitsRetreated {
        seat: WARDENS,
        units: vec![watcher],
        from: ioskara,
        to: osselun
    }));
    assert!(scenario.state().pieces().unit(watcher).unwrap().routed);
    assert!(events.contains(&EventKind::CombatEnded {
        area: ioskara,
        winner: CHOIR
    }));
}

#[test]
fn owner_assigns_damage_among_distinct_units_and_the_leftover_routs() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("mmmm");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[ark]));
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: CHOIR,
        offence: 3,
        defence: 0,
        damage: 3
    }));
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: WARDENS,
        offence: 0,
        defence: 0,
        damage: 0
    }));
    let request = scenario.request(CHOIR);
    assert_eq!(
        request.kind,
        DecisionKind::AssignDamage {
            area: ioskara,
            damage: 3
        }
    );
    assert_eq!(
        request.options,
        [
            Command::AssignDamage {
                target: Combatant::Unit { unit: cantor }
            },
            Command::AssignDamage {
                target: Combatant::Unit { unit: novice }
            },
        ]
    );
    let events = kinds(&scenario.play(
        CHOIR,
        Command::AssignDamage {
            target: Combatant::Unit { unit: novice },
        },
    ));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: novice },
        damage: 2,
        result: DamageResult::Destroyed
    }));
    // Остаток урона меньше здоровья певчего клинка: он дрожит, распределение окончено.
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: cantor },
        damage: 1,
        result: DamageResult::Routed
    }));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: CHOIR,
        target: Combatant::Unit { unit: cantor },
        area: ioskara
    }));
    // Урон не копится: во втором раунде дрогнувший клинок получает 3 и уничтожается.
    assert_eq!(
        count(&events, |e| matches!(
            e,
            EventKind::ExecutionRoundStarted { .. }
        )),
        1
    );
    assert_eq!(decided(&events), (WARDENS, Victory::Elimination));
    assert!(scenario.state().pieces().unit(cantor).is_none());
}

#[test]
fn identical_targets_or_overwhelming_damage_need_no_choice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    let novices = scenario.units(CHOIR, "novice", ioskara, 2);
    scenario.script_dice("ooo");
    scenario.script_dice("mm");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[ark]));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: novices[0] },
        damage: 2,
        result: DamageResult::Destroyed
    }));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: novices[1] },
        damage: 1,
        result: DamageResult::Routed
    }));

    // Урона хватает на всех: порядок ничего не меняет.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ooooo");
    scenario.script_dice("mmmm");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[ark, guard]));
    assert_eq!(
        count(&events, |e| matches!(
            e,
            EventKind::UnitDestroyed {
                cause: DestroyCause::Combat,
                ..
            }
        )),
        2
    );
    assert_eq!(decided(&events), (WARDENS, Victory::Elimination));
}

#[test]
fn routed_units_take_damage_only_when_nothing_else_stands() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let routed = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(routed);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    // Два раунда по 2 урона: сначала только певчий клинок, потом выбор из двух дрогнувших.
    scenario.script_dice("oo");
    scenario.script_dice("mmm");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[guard]));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: cantor },
        damage: 2,
        result: DamageResult::Routed
    }));
    let request = scenario.request(CHOIR);
    assert_eq!(request.options.len(), 2);
    assert!(request.options.contains(&Command::AssignDamage {
        target: Combatant::Unit { unit: routed }
    }));
    // Уже дрогнувший отряд от урона меньше здоровья ничего не теряет.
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
}

#[test]
fn bastion_shields_routed_units_ignores_small_damage_and_falls_to_enough() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let bastion = scenario.structure(CHOIR, StructureKind::Bastion, ioskara);
    let routed = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(routed);
    scenario.script_dice("oo");
    scenario.script_dice("dd");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[guard]));
    assert_eq!(
        count(&events, |e| matches!(
            e,
            EventKind::DamageAssessed { damage: 0, .. }
        )),
        6
    );
    // Боевой дух 3 против 2: бастион переходит к атакующему.
    assert_eq!(decided(&events), (WARDENS, Victory::Morale));
    assert_eq!(
        scenario.state().pieces().structure(bastion).unwrap().owner,
        WARDENS
    );

    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let bastion_two = scenario.structure(CHOIR, StructureKind::Bastion, ioskara);
    let routed = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(routed);
    scenario.script_dice("oo");
    scenario.script_dice("mm");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[guard]));
    // Дрогнувший послушник за бастионом урона не получает, бастион его игнорирует.
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Bastion {
            structure: bastion_two
        },
        damage: 2,
        result: DamageResult::Ignored
    }));
    assert!(scenario.state().pieces().unit(routed).unwrap().routed);

    // Урона 5 при здоровье бастиона 3 и послушника 2: оба уничтожены.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let bastion = scenario.structure(CHOIR, StructureKind::Bastion, ioskara);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("ooooo");
    scenario.script_dice("mmm");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[ark, guard]));
    assert!(events.contains(&EventKind::StructureDestroyed {
        structure: bastion,
        owner: CHOIR,
        kind: StructureKind::Bastion,
        area: ioskara,
        cause: DestroyCause::Combat
    }));
    assert_eq!(decided(&events), (WARDENS, Victory::Elimination));
}

#[test]
fn reinforcements_are_capped_by_units_and_stock_give_no_dice_but_count_as_units() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watchers = scenario.units(WARDENS, "watcher", osselun, 2);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.give(WARDENS, AssetKind::Reinforcement, 3);
    scenario.give(CHOIR, AssetKind::Reinforcement, 1);
    scenario.script_dice("dd");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &watchers);
    let request = scenario.request(WARDENS);
    assert_eq!(
        request.kind,
        DecisionKind::CommitReinforcements {
            area: ioskara,
            max: 2
        }
    );
    assert_eq!(request.options.len(), 3);
    assert!(
        scenario.pending().for_seat(CHOIR).is_none(),
        "attacker first"
    );
    let events = kinds(&scenario.play(WARDENS, Command::Reinforce { count: 2 }));
    assert!(events.contains(&EventKind::ReinforcementsCommitted {
        seat: WARDENS,
        count: 2
    }));
    assert_eq!(
        scenario
            .state()
            .player(WARDENS)
            .assets
            .count(AssetKind::Reinforcement),
        1
    );
    let request = scenario.request(CHOIR);
    assert_eq!(
        request.kind,
        DecisionKind::CommitReinforcements {
            area: ioskara,
            max: 1
        }
    );
    let view = scenario.game.view(CHOIR);
    assert_eq!(
        view.combat.as_ref().unwrap().attacker.reinforcements.len(),
        2
    );
    let events = kinds(&scenario.play(CHOIR, Command::Reinforce { count: 1 }));
    // Боевой дух: два дозорных и два жетона по 2 против послушника и жетона.
    assert!(events.contains(&EventKind::MoraleCompared {
        attacker: 8,
        defender: 4
    }));
    assert_eq!(decided(&events), (WARDENS, Victory::Morale));
    // Введённые жетоны в запас не возвращаются.
    assert_eq!(
        scenario
            .state()
            .player(CHOIR)
            .assets
            .count(AssetKind::Reinforcement),
        0
    );
}

#[test]
fn reinforcement_tokens_can_take_damage() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.give(CHOIR, AssetKind::Reinforcement, 1);
    scenario.script_dice("ooo");
    scenario.script_dice("m");
    scenario.advance(WARDENS, ioskara, &[ark]);
    scenario.play(CHOIR, Command::Reinforce { count: 1 });
    let token = Combatant::Reinforcement { token: 0 };
    assert!(
        scenario
            .options(CHOIR)
            .contains(&Command::AssignDamage { target: token })
    );
    let events = kinds(&scenario.play(CHOIR, Command::AssignDamage { target: token }));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: token,
        damage: 2,
        result: DamageResult::Destroyed
    }));
}

#[test]
fn combat_in_a_void_uses_ships_and_captures_nothing() {
    let mut scenario = Scenario::empty();
    let home_void = scenario.area("home-wardens", Quadrant::Sw);
    let void = scenario.area("n01", Quadrant::Ne);
    let frigate = scenario.unit(WARDENS, "lantern_frigate", home_void);
    let corvette = scenario.unit(CHOIR, "herald_corvette", void);
    scenario.give(CHOIR, AssetKind::Reinforcement, 1);
    scenario.script_dice("oo");
    scenario.script_dice("mm");
    scenario.advance(WARDENS, void, &[frigate]);
    let view = scenario.game.view(WARDENS);
    assert!(!view.combat.unwrap().on_world);
    scenario.play(CHOIR, Command::Reinforce { count: 1 });
    // Жетон в пустоте — корабль нулевого уровня со здоровьем 2.
    assert_eq!(scenario.options(CHOIR).len(), 2);
    scenario.play(
        CHOIR,
        Command::AssignDamage {
            target: Combatant::Unit { unit: corvette },
        },
    );
    assert!(scenario.state().pieces().unit(corvette).is_none());
    assert!(
        scenario
            .state()
            .pieces()
            .units_in(void)
            .all(|u| u.owner == WARDENS)
    );
}

#[test]
fn capture_without_control_markers_destroys_the_structure() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    let varnketh = scenario.world("varnketh");
    for _ in 0..9 {
        scenario.structure(WARDENS, StructureKind::City, varnketh);
    }
    let city = scenario.structure(CHOIR, StructureKind::City, ioskara);
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[watcher]));
    assert!(events.contains(&EventKind::StructureDestroyed {
        structure: city,
        owner: CHOIR,
        kind: StructureKind::City,
        area: ioskara,
        cause: DestroyCause::NoControlMarker
    }));
}

#[test]
fn damage_and_rout_questions_go_through_modifiers() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario
        .state_mut()
        .modifiers
        .add(modifier(CHOIR, Effect::Forbid(Rule::BecomeRouted)));
    scenario
        .state_mut()
        .modifiers
        .add(modifier(WARDENS, Effect::Forbid(Rule::SufferDamage)));
    scenario.script_dice("oom");
    scenario.script_dice("ooo");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[ark]));
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: WARDENS,
        offence: 3,
        defence: 0,
        damage: 0
    }));
    assert!(events.contains(&EventKind::DamageSuffered {
        owner: CHOIR,
        target: Combatant::Unit { unit: cantor },
        damage: 2,
        result: DamageResult::Ignored
    }));
    assert_eq!(
        count(&events, |e| matches!(e, EventKind::UnitRouted { .. })),
        0,
        "the cantor never routs"
    );
    // Модификаторы до конца боя сняты.
    assert_eq!(scenario.state().modifiers().iter().count(), 0);
}

#[test]
fn combat_tokens_count_for_one_execution_round_and_fire_triggers() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.give(WARDENS, AssetKind::Reinforcement, 1);
    scenario.state_mut().triggers.add(Trigger {
        owner: CHOIR,
        source: Source::Card("test".into()),
        duration: Duration::Combat,
        on: TriggerEvent::CombatTokenGained {
            whose: Whose::Opponent,
        },
    });
    scenario.state_mut().triggers.add(Trigger {
        owner: WARDENS,
        source: Source::Card("test".into()),
        duration: Duration::Combat,
        on: TriggerEvent::UnitRouted {
            whose: Whose::Opponent,
        },
    });
    scenario.script_dice("d");
    scenario.script_dice("mmm");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    assert!(scenario.awaits(WARDENS, |k| matches!(
        k,
        DecisionKind::CommitReinforcements { .. }
    )));
    // Эффект карты в окне подготовки: жетон атаки.
    let game = &mut scenario.game;
    let mut events = Vec::new();
    let mut ctx = Ctx::new(&game.content, &mut game.state, &mut events);
    assert!(effects::gain_combat_token(&mut ctx, WARDENS, Face::Offence));
    assert!(!effects::gain_combat_token(&mut ctx, WARDENS, Face::Morale));
    assert_eq!(game.state.reactions.len(), 1, "opponent's trigger fired");
    game.state.reactions.clear();
    let events = kinds(&scenario.play(WARDENS, Command::Reinforce { count: 0 }));
    let assessed: Vec<u8> = events
        .iter()
        .filter_map(|e| match e {
            EventKind::DamageAssessed {
                seat: CHOIR,
                offence,
                ..
            } => Some(*offence),
            _ => None,
        })
        .collect();
    assert_eq!(
        assessed,
        [1, 0, 0],
        "the token is gone after the first round"
    );

    // Запрет получать жетоны.
    let mut state: GameState = scenario.state().clone();
    state.combat = Some(crate::combat::Combat {
        area: ioskara,
        on_world: true,
        attacker: crate::combat::CombatSide::new(WARDENS),
        defender: crate::combat::CombatSide::new(CHOIR),
        by_advance: true,
        origins: Vec::new(),
        round: 1,
        card_choice: None,
        outcome: None,
        repeat_damage: false,
    });
    state
        .modifiers
        .add(modifier(WARDENS, Effect::Forbid(Rule::GainCombatTokens)));
    let content = content();
    let mut events = Vec::new();
    let mut ctx = Ctx::new(&content, &mut state, &mut events);
    assert!(!effects::gain_combat_token(
        &mut ctx,
        WARDENS,
        Face::Defence
    ));
    assert!(effects::gain_combat_token(&mut ctx, CHOIR, Face::Defence));
}

#[test]
fn attacker_placed_by_an_effect_cannot_retreat_and_the_combat_waits_for_the_order() {
    let Field {
        mut scenario,
        ioskara,
        ..
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", ioskara);
    scenario.unit(CHOIR, "novice", ioskara);
    let setup = CombatSetup::by_effect(scenario.state(), ioskara, WARDENS).unwrap();
    assert!(!setup.by_advance);
    combat::defer(scenario.state_mut(), setup);
    // Бой в области, переставшей быть спорной, пропускается.
    let jurmund = scenario.world("jurmund");
    combat::defer(
        scenario.state_mut(),
        CombatSetup {
            area: jurmund,
            attacker: WARDENS,
            defender: CHOIR,
            by_advance: false,
            origins: Vec::new(),
        },
    );
    scenario.script_dice("dd");
    let home = scenario.system("home-wardens");
    let events = kinds(&scenario.reveal(WARDENS, home, OrderKind::Strategize));
    assert_eq!(
        count(&events, |e| matches!(e, EventKind::CombatStarted { .. })),
        1
    );
    assert_eq!(decided(&events), (CHOIR, Victory::Morale));
    assert!(events.contains(&EventKind::UnitDestroyed {
        unit: watcher,
        owner: WARDENS,
        kind: "watcher".into(),
        area: ioskara,
        cause: DestroyCause::NoRetreat
    }));
    let resolved = events
        .iter()
        .position(|e| matches!(e, EventKind::OrderResolved { .. }))
        .unwrap();
    let ended = events
        .iter()
        .position(|e| matches!(e, EventKind::CombatEnded { .. }))
        .unwrap();
    assert!(ended < resolved, "the combat ends inside the order");
    assert_eq!(scenario.state().deferred_combats().count(), 0);
}

#[test]
fn retreat_over_capacity_is_trimmed_right_after_the_retreat() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watchers = scenario.units(WARDENS, "watcher", osselun, 4);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("dd");
    scenario.advance(WARDENS, ioskara, &watchers[..1]);
    // Дозорный вернулся дрогнувшим к трём своим: четыре при вместимости 3, бой ещё идёт.
    assert_eq!(
        scenario.request(WARDENS).kind,
        DecisionKind::DestroyExcess {
            area: osselun,
            excess: 1
        }
    );
    assert!(scenario.state().combat().is_some());
    scenario.play(WARDENS, Command::DestroyUnit { unit: watchers[0] });
    assert!(scenario.state().combat().is_none());
}

#[test]
fn defender_chooses_where_to_retreat_among_friendly_areas() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        jurmund,
    } = field();
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    // Свои пустоты n01 дают пути к Юрмунду и к Уиндралу в соседней системе n04.
    scenario.unit(CHOIR, "herald_corvette", scenario.area("n01", Quadrant::Ne));
    scenario.unit(CHOIR, "herald_corvette", scenario.area("n01", Quadrant::Sw));
    scenario.unit(CHOIR, "novice", jurmund);
    let wyndral = scenario.world("wyndral");
    scenario.structure(CHOIR, StructureKind::City, wyndral);
    scenario.script_dice("dd");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &[guard]);
    let request = scenario.request(CHOIR);
    assert_eq!(request.kind, DecisionKind::Retreat { from: ioskara });
    assert_eq!(
        request.options,
        [
            Command::Retreat { to: jurmund },
            Command::Retreat { to: wyndral }
        ]
    );
    scenario.play(CHOIR, Command::Retreat { to: wyndral });
    let novice = scenario.state().pieces().unit(novice).unwrap();
    assert_eq!((novice.area, novice.routed), (wyndral, true));
}

#[test]
fn hidden_card_choice_is_simultaneous_and_revealed_attacker_first() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.give(WARDENS, AssetKind::Reinforcement, 1);
    scenario.combat_deck(
        WARDENS,
        &["undying_lantern", "enamel_bulwark", "enamel_bulwark"],
    );
    scenario.combat_deck(CHOIR, &["throng_masks"]);
    scenario.script_dice("d");
    scenario.script_dice("d");
    scenario.script_dice("m");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let card = |id: &str| CombatCardId(id.into());
    scenario.play(WARDENS, Command::Reinforce { count: 0 });

    assert_eq!(scenario.pending().requests().len(), 2);
    assert_eq!(
        scenario.options(WARDENS),
        [
            Command::PlayCombatCard {
                card: card("enamel_bulwark")
            },
            Command::PlayCombatCard {
                card: card("undying_lantern")
            }
        ]
    );
    let events = scenario.play(
        CHOIR,
        Command::PlayCombatCard {
            card: card("throng_masks"),
        },
    );
    assert!(
        crate::event::visible_to(&events, WARDENS)
            .iter()
            .all(|e| !matches!(e.kind, EventKind::OwnCombatCardChosen { .. }))
    );
    let theirs = scenario.game.view(WARDENS).combat.unwrap();
    assert!(theirs.defender.card_chosen);
    assert_eq!(theirs.defender.own_chosen_card, None);
    assert_eq!(theirs.defender.hand, None);
    assert_eq!(theirs.defender.hand_size, 0);
    assert_eq!(theirs.attacker.hand_size, 3);
    // Зритель, не участвующий в бою, видит то же, что соперник: ни рук, ни выбранных карт.
    let spectator = scenario.game.view(crate::player::Seat(2)).combat.unwrap();
    assert_eq!(spectator.attacker.hand, None);
    assert_eq!(spectator.defender.hand, None);
    assert_eq!(spectator.defender.own_chosen_card, None);
    assert!(spectator.defender.card_chosen);
    let mine = scenario.game.view(CHOIR).combat.unwrap();
    assert_eq!(mine.defender.own_chosen_card, Some(card("throng_masks")));
    assert!(!mine.attacker.card_chosen);
    assert_eq!(mine.attacker.hand, None);

    let events = kinds(&scenario.play(
        WARDENS,
        Command::PlayCombatCard {
            card: card("enamel_bulwark"),
        },
    ));
    let revealed: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            EventKind::CombatCardRevealed { seat, .. } => Some(*seat),
            _ => None,
        })
        .collect();
    assert_eq!(revealed, [WARDENS, CHOIR]);
    // Во втором раунде карта есть только у атакующего: спрашивают только его.
    assert_eq!(scenario.pending().requests().len(), 1);
    let combat = scenario.state().combat().unwrap();
    assert_eq!(combat.attacker.played.len(), 1);
    assert_eq!(combat.defender.played.len(), 1);
    assert_eq!(
        combat.attacker.hand,
        [card("enamel_bulwark"), card("undying_lantern")]
    );
}

#[test]
fn combat_saved_mid_damage_resumes_identically() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("mmmm");
    scenario.advance(WARDENS, ioskara, &[ark]);
    let json = serde_json::to_string(scenario.state()).unwrap();
    let restored: GameState = serde_json::from_str(&json).unwrap();
    let mut copy = Game::resume(content(), restored);
    assert_eq!(copy.pending(), scenario.pending());
    let command = Command::AssignDamage {
        target: Combatant::Unit { unit: cantor },
    };
    let original = scenario.play(CHOIR, command.clone());
    let resumed = copy.apply(CHOIR, command).unwrap();
    assert_eq!(original, resumed);
}

#[test]
fn everyone_sees_the_combat_without_hidden_parts() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let ark: UnitId = scenario.unit(WARDENS, "siege_ark", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("dmmm");
    scenario.advance(WARDENS, ioskara, &[ark]);
    // Бой остановился на распределении урона защитником.
    let a = scenario.game.view(WARDENS).combat.unwrap();
    let b = scenario.game.view(CHOIR).combat.unwrap();
    // Без карт скрывать нечего: виды отличаются только своей (пустой) рукой.
    let public = |mut view: crate::view::CombatView| {
        view.attacker.hand = None;
        view.defender.hand = None;
        view
    };
    assert_eq!(a.attacker.hand, Some(Vec::new()));
    assert_eq!(public(a.clone()), public(b));
    assert_eq!(a.round, 1);
    assert_eq!((a.attacker.offence, a.attacker.defence), (3, 0));
    assert_eq!((a.defender.offence, a.defender.defence), (0, 1));
    // Дух: осадный ковчег 3; три кубика + послушник 2 + клинок 2.
    assert_eq!((a.attacker.morale, a.defender.morale), (3, 7));
    let json = serde_json::to_string(&scenario.game.view(CHOIR)).unwrap();
    let _: crate::view::GameView = serde_json::from_str(&json).unwrap();
}

#[test]
fn the_view_breaks_totals_down_by_source_and_previews_the_retreat() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field();
    let watchers = scenario.units(WARDENS, "watcher", osselun, 2);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.structure(CHOIR, StructureKind::Bastion, ioskara);
    scenario.give(WARDENS, AssetKind::Reinforcement, 1);
    scenario.give(CHOIR, AssetKind::Reinforcement, 1);
    scenario.script_dice("om");
    scenario.script_dice("ddm");
    scenario.advance(WARDENS, ioskara, &watchers);
    scenario.play(WARDENS, Command::Reinforce { count: 1 });
    // Бой ждёт подкреплений защитника, жетон атакующего уже в бою.
    let view = scenario.game.view(CHOIR).combat.unwrap();
    for side in [&view.attacker, &view.defender] {
        assert_eq!(side.offence_sources.total(), side.offence);
        assert_eq!(side.defence_sources.total(), side.defence);
        assert_eq!(side.morale_sources.total(), side.morale);
        // Отряды, жетоны подкрепления и бастион дают только боевой дух.
        assert_eq!(side.offence_sources.units, 0);
        assert_eq!(side.defence_sources.bastion, 0);
    }
    let attacker = &view.attacker;
    assert_eq!(attacker.morale_sources.dice, 1);
    // Два дозорных по 2 и жетон подкрепления как отряд нулевого уровня.
    assert_eq!(attacker.morale_sources.units, 4);
    assert_eq!(attacker.morale_sources.reinforcements, 2);
    assert!(view.defender.morale_sources.bastion > 0);
    // Атакующий отступил бы туда, откуда пришёл; защитнику некуда: соседние миры — это
    // сторона атакующих, а до Юрмунда нет своего пути.
    let retreat = attacker.retreat.as_ref().unwrap();
    assert_eq!((retreat.to.clone(), retreat.blocked), (vec![osselun], None));
    let retreat = view.defender.retreat.as_ref().unwrap();
    assert!(retreat.to.is_empty());
    assert_eq!(retreat.blocked, Some(RetreatBlocked::NoArea));
}

#[test]
fn an_attacker_placed_by_an_effect_sees_why_it_cannot_retreat() {
    let Field {
        mut scenario,
        ioskara,
        ..
    } = field();
    scenario.unit(WARDENS, "watcher", ioskara);
    scenario.unit(CHOIR, "novice", ioskara);
    let setup = CombatSetup::by_effect(scenario.state(), ioskara, WARDENS).unwrap();
    combat::defer(scenario.state_mut(), setup);
    scenario.script_dice("dd");
    let home = scenario.system("home-wardens");
    let events = kinds(&scenario.reveal(WARDENS, home, OrderKind::Strategize));
    assert!(events.contains(&EventKind::RetreatImpossible {
        seat: WARDENS,
        area: ioskara,
        reason: RetreatBlocked::NotByAdvance,
    }));
}
