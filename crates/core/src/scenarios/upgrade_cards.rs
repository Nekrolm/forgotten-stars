//! Боевые улучшения: по тесту на каждую из восемнадцати карт в типичной и в граничной
//! ситуации. Позиции те же, что в `cards.rs`: Стражи на Оссэлуне, Хор на Иоскаре, соседний
//! мир Хора — Юрмунд.

use super::cards::{
    Field, ability, asked_card_ability, card, field, gained, has, play, tokens, unit,
};
use crate::decision::Command;
use crate::dice::Face;
use crate::event::EventKind;
use crate::testkit::{CHOIR, WARDENS, kinds};

fn alternative(index: u8) -> Command {
    Command::ChooseAlternative { index }
}

fn spend(face: Face) -> Command {
    Command::SpendDie { face }
}

/// События первого раунда исполнения: до начала второго.
fn first_round(events: &[EventKind]) -> Vec<EventKind> {
    events
        .iter()
        .take_while(|e| !matches!(e, EventKind::ExecutionRoundStarted { round: 2 }))
        .cloned()
        .collect()
}

fn routed_count(events: &[EventKind], owner: crate::player::Seat) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, EventKind::UnitRouted { owner: o, .. } if *o == owner))
        .count()
}

// ------------------------------------------------------------------ Конклав Стражей

/// «Тени дозора»: жетон атаки или защиты за каждый кубик духа; дозорные — кубики духа
/// на отступление своих отрядов.
#[test]
fn watch_shadows_turns_morale_dice_into_tokens_and_retreats() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["watch_shadows"], &[]);
    let watchers = scenario.units(WARDENS, "watcher", osselun, 2);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("mm");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &watchers);
    play(&mut scenario, WARDENS, "watch_shadows");
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [alternative(0), alternative(1)]);
    scenario.play(WARDENS, alternative(0));
    scenario.play(WARDENS, alternative(1));
    assert_eq!(tokens(&scenario, WARDENS), (1, 1));
    // Способность отряда: тратить кубики духа на отступление.
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [spend(Face::Morale), Command::Done]);
    let events = kinds(&scenario.play(WARDENS, spend(Face::Morale)));
    assert!(events.contains(&EventKind::UnitsRetreated {
        seat: WARDENS,
        units: vec![watchers[0]],
        from: ioskara,
        to: osselun
    }));
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [spend(Face::Morale), Command::Done]);
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::UnitsRetreated { .. }
    )));
}

#[test]
fn watch_shadows_gives_nothing_without_morale_dice_and_needs_a_watcher() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["watch_shadows"], &[]);
    scenario.unit(WARDENS, "plated_guard", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("dd");
    scenario.advance(CHOIR, osselun, &[novice]);
    let events = play(&mut scenario, WARDENS, "watch_shadows");
    assert_eq!(gained(&events, WARDENS), (0, 0));
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: WARDENS,
        card: card("watch_shadows"),
        active: false
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Рассвет колосса»: два брошенных кубика; колосс — все свои в строй и любые кубики
/// на дух.
#[test]
fn colossus_dawn_rallies_everyone_and_turns_dice_to_morale() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["colossus_dawn"], &[]);
    scenario.unit(WARDENS, "lantern_colossus", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("ood");
    scenario.script_dice("mo" /* кубики карты */);
    scenario.advance(CHOIR, osselun, &[novice]);
    let events = play(&mut scenario, WARDENS, "colossus_dawn");
    let rolled = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                EventKind::DieGained {
                    seat: WARDENS,
                    rolled: true,
                    ..
                }
            )
        })
        .count();
    assert_eq!(rolled, 2);
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: WARDENS,
        target: unit(routed),
        area: osselun
    }));
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(
        options,
        [
            Command::ConvertDie {
                from: Face::Offence
            },
            Command::ConvertDie {
                from: Face::Defence
            },
            Command::Done
        ]
    );
    for _ in 0..3 {
        scenario.play(
            WARDENS,
            Command::ConvertDie {
                from: Face::Offence,
            },
        );
    }
    let dice = &scenario.state().combat().unwrap().defender.dice;
    assert_eq!(
        (dice.count(Face::Morale), dice.count(Face::Defence)),
        (4, 1)
    );
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(
        options,
        [
            Command::ConvertDie {
                from: Face::Defence
            },
            Command::Done
        ]
    );
}

#[test]
fn colossus_dawn_only_rolls_without_a_colossus_or_beacon_ship() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["colossus_dawn"], &[]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("d");
    scenario.script_dice("oo");
    let events = kinds(&scenario.advance(WARDENS, ioskara, &[watcher]));
    assert!(!events.is_empty());
    let events = play(&mut scenario, WARDENS, "colossus_dawn");
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: WARDENS,
        card: card("colossus_dawn"),
        active: false
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Залп маяка»: два брошенных кубика; колосс — каждый потраченный кубик атаки даёт два
/// жетона атаки.
#[test]
fn beacon_barrage_trades_offence_dice_for_two_tokens_each() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["beacon_barrage"], &[]);
    let colossus = scenario.unit(WARDENS, "lantern_colossus", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("ood");
    scenario.script_dice("d");
    scenario.script_dice("dm");
    scenario.advance(WARDENS, ioskara, &[colossus]);
    play(&mut scenario, WARDENS, "beacon_barrage");
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [spend(Face::Offence), Command::Done]);
    let events = kinds(&scenario.play(WARDENS, spend(Face::Offence)));
    assert!(events.contains(&EventKind::DiceLost {
        seat: WARDENS,
        face: Face::Offence,
        count: 1,
        spent: true
    }));
    assert_eq!(tokens(&scenario, WARDENS), (2, 0));
    // Второй кубик атаки последний: после него вопрос кончается сам, и идёт урон.
    let events = first_round(&kinds(&scenario.play(WARDENS, spend(Face::Offence))));
    assert_eq!(gained(&events, WARDENS), (2, 0));
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: CHOIR,
        offence: 7,
        defence: 1,
        damage: 6
    }));
}

#[test]
fn beacon_barrage_asks_nothing_without_offence_dice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["beacon_barrage"], &[]);
    let colossus = scenario.unit(WARDENS, "lantern_colossus", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("ddd");
    scenario.script_dice("d");
    scenario.script_dice("dm");
    scenario.advance(WARDENS, ioskara, &[colossus]);
    let events = play(&mut scenario, WARDENS, "beacon_barrage");
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: WARDENS,
        card: card("beacon_barrage"),
        active: true
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Сомкнутые ряды»: два жетона защиты и, в обороне, свой отряд в строй; латники —
/// кубик защиты или духа.
#[test]
fn closed_ranks_rallies_a_defender_and_adds_a_die() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["closed_ranks"], &[]);
    scenario.unit(WARDENS, "plated_guard", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("dd");
    scenario.advance(CHOIR, osselun, &[novice]);
    let events = play(&mut scenario, WARDENS, "closed_ranks");
    assert_eq!(gained(&events, WARDENS), (0, 2));
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: WARDENS,
        target: unit(routed),
        area: osselun
    }));
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [alternative(0), alternative(1)]);
    let events = kinds(&scenario.play(WARDENS, alternative(1)));
    assert!(events.contains(&EventKind::DieGained {
        seat: WARDENS,
        face: Face::Morale,
        rolled: false
    }));
}

#[test]
fn closed_ranks_does_not_rally_an_attacker() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["closed_ranks"], &[]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    // Наступающий дрогнувший дозорный остался бы дома; в бою дрогнувших нет, а способность
    // отряда без латников, бастиона и фрегата молчит.
    scenario
        .state_mut()
        .pieces
        .unit_mut(watcher)
        .unwrap()
        .routed = true;
    let events = play(&mut scenario, WARDENS, "closed_ranks");
    assert_eq!(gained(&events, WARDENS), (0, 2));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatantRallied { .. }
    )));
    assert!(!asked_card_ability(&scenario));
}

/// «Клятвенный натиск»: два жетона атаки и, в наступлении, свой отряд в строй; латники —
/// противник теряет кубик защиты или духа.
#[test]
fn oath_charge_rallies_an_attacker_and_strips_a_die_of_the_owners_choice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["oath_charge"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.units(CHOIR, "novice", ioskara, 2);
    scenario.script_dice("oo");
    scenario.script_dice("dm");
    scenario.advance(WARDENS, ioskara, &[guard]);
    scenario.state_mut().pieces.unit_mut(guard).unwrap().routed = true;
    let events = play(&mut scenario, WARDENS, "oath_charge");
    assert_eq!(gained(&events, WARDENS), (2, 0));
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: WARDENS,
        target: unit(guard),
        area: ioskara
    }));
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, WARDENS);
    assert_eq!(options, [alternative(0), alternative(1)]);
    let events = kinds(&scenario.play(WARDENS, alternative(1)));
    assert!(events.contains(&EventKind::DiceLost {
        seat: CHOIR,
        face: Face::Morale,
        count: 1,
        spent: false
    }));
}

#[test]
fn oath_charge_does_not_rally_a_defender() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["oath_charge"], &[]);
    scenario.unit(WARDENS, "plated_guard", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("oo");
    scenario.advance(CHOIR, osselun, &[novice]);
    // У Хора только кубик защиты: выбирать нечего, он теряет его сразу.
    let events = play(&mut scenario, WARDENS, "oath_charge");
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatantRallied { .. }
    )));
    assert!(events.contains(&EventKind::DiceLost {
        seat: CHOIR,
        face: Face::Defence,
        count: 1,
        spent: false
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Нерушимый обет»: до конца раунда исполнения свои отряды не дрожат; латники — можно
/// потратить кубик духа и вернуть в строй всех.
#[test]
fn unbroken_vow_rallies_everyone_for_a_morale_die() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["unbroken_vow"], &[]);
    scenario.unit(WARDENS, "plated_guard", osselun);
    let routed = scenario.units(WARDENS, "watcher", osselun, 2);
    for &watcher in &routed {
        scenario.rout(watcher);
    }
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("dm");
    scenario.advance(CHOIR, osselun, &[novice]);
    play(&mut scenario, WARDENS, "unbroken_vow");
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(WARDENS, Command::Execute));
    for watcher in routed {
        assert!(events.contains(&EventKind::CombatantRallied {
            owner: WARDENS,
            target: unit(watcher),
            area: osselun
        }));
    }
}

#[test]
fn unbroken_vow_keeps_a_damaged_unit_standing() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["unbroken_vow"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let cantors = scenario.units(CHOIR, "blade_cantor", ioskara, 2);
    scenario.script_dice("oooooo");
    scenario.script_dice("dd");
    scenario.advance(CHOIR, osselun, &cantors);
    // Кубика духа нет: вопроса о сборе нет. Шесть атаки против четырёх защиты: два урона
    // латнику со здоровьем 3, но он не дрожит.
    let events = first_round(&play(&mut scenario, WARDENS, "unbroken_vow"));
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: WARDENS,
        offence: 6,
        defence: 4,
        damage: 2
    }));
    assert_eq!(routed_count(&events, WARDENS), 0);
    assert!(has(&events, |e| matches!(
        e,
        EventKind::DamageSuffered { target, damage: 2, .. } if *target == unit(guard)
    )));
}

/// «Осадный молот»: брошенный кубик; ковчег — шаг урона повторяется.
#[test]
fn siege_hammer_repeats_the_damage_step() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["siege_hammer"], &[]);
    let ark = scenario.unit(WARDENS, "siege_ark", osselun);
    scenario.unit(CHOIR, "rift_voice", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("dddd");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[ark]);
    let events = first_round(&play(&mut scenario, WARDENS, "siege_hammer"));
    let assessed = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                EventKind::DamageAssessed {
                    seat: CHOIR,
                    damage: 2,
                    ..
                }
            )
        })
        .count();
    assert_eq!(assessed, 2);
    assert!(events.contains(&EventKind::DamageStepRepeated { round: 1 }));
}

#[test]
fn siege_hammer_does_not_repeat_without_an_ark() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["siege_hammer"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.unit(CHOIR, "rift_voice", ioskara);
    scenario.script_dice("oo");
    scenario.script_dice("dddd");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[guard]);
    let events = first_round(&play(&mut scenario, WARDENS, "siege_hammer"));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::DamageStepRepeated { .. }
    )));
}

/// «Нисхождение по лучу»: брошенный кубик; латники — можно потратить кубик духа и
/// перенести в бой дозорных или латников с другого мира.
#[test]
fn beam_descent_brings_a_unit_from_another_world() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["beam_descent"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(WARDENS, "siege_ark", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("mm");
    scenario.script_dice("d");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[guard]);
    play(&mut scenario, WARDENS, "beam_descent");
    // Ковчег не подходит по виду: перенести можно только дозорного, и после траты он
    // переходит сам.
    let bring = Command::MoveUnit {
        unit: watcher,
        to: ioskara,
    };
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [bring.clone(), Command::Done]);
    let events = kinds(&scenario.play(WARDENS, bring));
    assert!(events.contains(&EventKind::DiceLost {
        seat: WARDENS,
        face: Face::Morale,
        count: 1,
        spent: true
    }));
    assert!(events.contains(&EventKind::UnitMoved {
        unit: watcher,
        from: osselun,
        to: ioskara,
        via: vec![]
    }));
    assert_eq!(
        scenario.state().pieces().unit(watcher).unwrap().area,
        ioskara
    );
}

#[test]
fn beam_descent_asks_nothing_without_a_unit_to_bring() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["beam_descent"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("mm");
    scenario.script_dice("d");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[guard]);
    play(&mut scenario, WARDENS, "beam_descent");
    assert!(!asked_card_ability(&scenario));
}

/// «Таранная колонна»: до трёх кубиков духа на кубики атаки или защиты; ковчег —
/// противник сбрасывает сыгранную карту.
#[test]
fn ram_column_trades_morale_dice_and_discards_the_opponents_card() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["ram_column"], &["throng_masks"]);
    scenario.unit(WARDENS, "siege_ark", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("mmm");
    scenario.script_dice("o" /* кубик карты Хора */);
    scenario.advance(CHOIR, osselun, &[novice]);
    play(&mut scenario, CHOIR, "throng_masks");
    play(&mut scenario, WARDENS, "ram_column");
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [spend(Face::Morale), Command::Done]);
    scenario.play(WARDENS, spend(Face::Morale));
    let events = kinds(&scenario.play(WARDENS, alternative(0)));
    assert!(events.contains(&EventKind::DieGained {
        seat: WARDENS,
        face: Face::Offence,
        rolled: false
    }));
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    // Сыгранная карта у Хора одна: он сбрасывает её без выбора, и её значки уходят.
    assert!(events.contains(&EventKind::CombatCardDiscarded {
        seat: CHOIR,
        card: card("throng_masks")
    }));
    assert!(
        scenario
            .state()
            .combat()
            .is_none_or(|c| c.attacker.played.is_empty())
    );
}

#[test]
fn ram_column_trades_at_most_three_dice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["ram_column"], &[]);
    scenario.unit(WARDENS, "siege_ark", osselun);
    scenario.unit(WARDENS, "watcher", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("mmmm");
    scenario.advance(CHOIR, osselun, &[novice]);
    play(&mut scenario, WARDENS, "ram_column");
    for index in [0, 1, 0] {
        scenario.play(WARDENS, spend(Face::Morale));
        scenario.play(WARDENS, alternative(index));
    }
    // Третий обмен последний; карт у Хора на столе нет, сбрасывать нечего.
    assert!(!asked_card_ability(&scenario));
}

// ------------------------------------------------------------------ Багровый Хор

/// «Единый голос»: противник приводит отряд в дрожь, иначе Хор берёт кубик по выбору;
/// послушники — перенести в бой отряд не выше числа своих послушников в системе.
#[test]
fn one_voice_gives_a_die_and_brings_a_unit_counted_by_novices() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        jurmund,
    } = field(&[], &["one_voice"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "novice", ioskara);
    let far_novice = scenario.unit(CHOIR, "novice", jurmund);
    let cantor = scenario.unit(CHOIR, "blade_cantor", jurmund);
    scenario.unit(CHOIR, "bone_reaper", jurmund);
    scenario.script_dice("ddd");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "one_voice");
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            Command::RoutUnit {
                target: unit(attackers[0])
            },
            Command::RoutUnit {
                target: unit(attackers[1])
            },
            Command::Done
        ]
    );
    scenario.play(WARDENS, Command::Done);
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(options, [alternative(0), alternative(1), alternative(2)]);
    scenario.play(CHOIR, alternative(2));
    // Послушников в системе двое: жнец (уровень 2) подходит, а с одним послушником —
    // только послушник и певец.
    let (_, _, options) = ability(&scenario, CHOIR);
    assert!(options.contains(&Command::MoveUnit {
        unit: far_novice,
        to: ioskara
    }));
    assert!(options.contains(&Command::MoveUnit {
        unit: cantor,
        to: ioskara
    }));
    assert_eq!(options.len(), 3);
    let events = kinds(&scenario.play(
        CHOIR,
        Command::MoveUnit {
            unit: cantor,
            to: ioskara,
        },
    ));
    assert!(events.contains(&EventKind::UnitMoved {
        unit: cantor,
        from: jurmund,
        to: ioskara,
        via: vec![]
    }));
}

#[test]
fn one_voice_is_refused_by_a_rout_and_brings_nothing_above_the_novice_count() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        jurmund,
    } = field(&[], &["one_voice"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.unit(CHOIR, "bone_reaper", jurmund);
    scenario.script_dice("ddd");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "one_voice");
    let events = kinds(&scenario.play(
        WARDENS,
        Command::RoutUnit {
            target: unit(attackers[0]),
        },
    ));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::DieGained { seat: CHOIR, .. }
    )));
    assert!(!asked_card_ability(&scenario));
}

/// «Костяная десятина»: кубик атаки или духа; жнец — можно уничтожить свой отряд ради
/// четырёх жетонов атаки.
#[test]
fn bone_tithe_sacrifices_a_unit_for_four_offence_tokens() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["bone_tithe"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "bone_reaper", ioskara);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("dddd");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    play(&mut scenario, CHOIR, "bone_tithe");
    scenario.play(CHOIR, alternative(0));
    let (_, _, options) = ability(&scenario, CHOIR);
    assert!(options.contains(&Command::DestroyOwn {
        target: unit(novice)
    }));
    assert_eq!(options.last(), Some(&Command::Done));
    let events = kinds(&scenario.play(
        CHOIR,
        Command::DestroyOwn {
            target: unit(novice),
        },
    ));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { owner: CHOIR, unit, .. } if *unit == novice
    )));
    assert_eq!(gained(&events, CHOIR), (4, 0));
}

#[test]
fn bone_tithe_only_gives_a_die_without_a_reaper() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["bone_tithe"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    play(&mut scenario, CHOIR, "bone_tithe");
    let events = kinds(&scenario.play(CHOIR, alternative(1)));
    assert!(events.contains(&EventKind::DieGained {
        seat: CHOIR,
        face: Face::Morale,
        rolled: false
    }));
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: CHOIR,
        card: card("bone_tithe"),
        active: false
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Медная шкура»: кубик защиты или духа; жнец — четыре жетона защиты, если противник
/// не уничтожит свой отряд.
#[test]
fn copper_hide_gives_four_defence_tokens_when_the_opponent_keeps_its_units() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["copper_hide"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "bone_reaper", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("ddd");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "copper_hide");
    scenario.play(CHOIR, alternative(0));
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            Command::DestroyOwn {
                target: unit(attackers[0])
            },
            Command::DestroyOwn {
                target: unit(attackers[1])
            },
            Command::Done
        ]
    );
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert_eq!(gained(&events, CHOIR), (0, 4));
}

#[test]
fn copper_hide_is_refused_by_destroying_a_unit() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["copper_hide"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "bone_reaper", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("ddd");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "copper_hide");
    scenario.play(CHOIR, alternative(1));
    let events = kinds(&scenario.play(
        WARDENS,
        Command::DestroyOwn {
            target: unit(attackers[0]),
        },
    ));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { owner: WARDENS, .. }
    )));
    assert_eq!(gained(&events, CHOIR), (0, 0));
}

/// «Печать восторга»: брошенный кубик; если кубиков духа больше — противник приводит отряд
/// в дрожь; певцы — если у противника есть дрогнувший, поставить послушника в бой.
#[test]
fn seal_of_rapture_routs_an_enemy_and_places_a_novice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_rapture"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ddd");
    scenario.script_dice("mmm");
    scenario.script_dice("m");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "seal_of_rapture");
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            Command::RoutUnit {
                target: unit(attackers[0])
            },
            Command::RoutUnit {
                target: unit(attackers[1])
            },
        ]
    );
    // Дрогнувший у Стражей теперь есть: послушник встаёт в бой без вопроса.
    let events = kinds(&scenario.play(
        WARDENS,
        Command::RoutUnit {
            target: unit(attackers[1]),
        },
    ));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitPlaced { seat: CHOIR, kind, area, .. } if kind == "novice" && *area == ioskara
    )));
}

#[test]
fn seal_of_rapture_needs_more_morale_dice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_rapture"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("m");
    scenario.script_dice("ooo");
    scenario.script_dice("m");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "seal_of_rapture");
    assert_eq!(routed_count(&events, WARDENS), 0);
    assert!(!asked_card_ability(&scenario));
}

/// «Реквием»: два кубика атаки или духа; каждый потраченный кубик духа уничтожает отряд
/// противника нулевого уровня; голос разлома — при перевесе духа уничтожить дрогнувший.
#[test]
fn requiem_spends_morale_to_destroy_level_zero_enemies() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["requiem"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "rift_voice", ioskara);
    scenario.script_dice("dddd");
    scenario.script_dice("oooo");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "requiem");
    scenario.play(CHOIR, alternative(1));
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(options, [spend(Face::Morale), Command::Done]);
    // Латники второго уровня не подходят: цель одна, дозорный.
    let events = kinds(&scenario.play(CHOIR, spend(Face::Morale)));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { owner: WARDENS, kind, .. } if kind == "watcher"
    )));
    scenario.play(CHOIR, Command::Done);
    assert_eq!(scenario.state().pieces().unit_count(WARDENS, ioskara), 2);
}

#[test]
fn requiem_destroys_a_routed_enemy_when_ahead_on_morale() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["requiem"]);
    scenario.unit(WARDENS, "plated_guard", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let voice = scenario.unit(CHOIR, "rift_voice", ioskara);
    scenario.script_dice("oooo");
    scenario.script_dice("dd");
    scenario.advance(CHOIR, osselun, &[voice]);
    play(&mut scenario, CHOIR, "requiem");
    scenario.play(CHOIR, alternative(1));
    let events = kinds(&scenario.play(CHOIR, Command::Done));
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: CHOIR,
        card: card("requiem"),
        active: true
    }));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { owner: WARDENS, unit, .. } if *unit == routed
    )));
}

/// «Крещендо разлома»: два брошенных кубика; при перевесе духа все отряды противника
/// нулевого уровня дрожат; голос разлома — отряд противника по выбору дрожит.
#[test]
fn rift_crescendo_routs_all_level_zero_enemies_and_one_more() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["rift_crescendo"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "rift_voice", ioskara);
    scenario.script_dice("dddd");
    scenario.script_dice("oooo");
    scenario.script_dice("mm");
    scenario.advance(WARDENS, ioskara, &attackers);
    let events = play(&mut scenario, CHOIR, "rift_crescendo");
    // Два дозорных дрогнули сами, латников выбирать не из кого: дрожь без вопроса.
    assert_eq!(routed_count(&events, WARDENS), 3);
    assert!(!asked_card_ability(&scenario));
}

#[test]
fn rift_crescendo_routs_nothing_without_more_morale_or_a_rift_voice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["rift_crescendo"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("m");
    scenario.script_dice("o");
    scenario.script_dice("oo");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "rift_crescendo");
    assert_eq!(routed_count(&events, WARDENS), 0);
    assert!(!asked_card_ability(&scenario));
}

/// «Печать прозрения»: кубик духа; при перевесе духа послушник в бою становится певцом;
/// певцы — до двух кубиков духа на кубики атаки или защиты.
#[test]
fn seal_of_insight_promotes_a_novice_and_trades_morale() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_insight"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("oooo");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "seal_of_insight");
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitReplaced { seat: CHOIR, old, kind, .. }
            if *old == novice && kind == "blade_cantor"
    )));
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(options, [spend(Face::Morale), Command::Done]);
    scenario.play(CHOIR, spend(Face::Morale));
    let events = kinds(&scenario.play(CHOIR, alternative(1)));
    assert!(events.contains(&EventKind::DieGained {
        seat: CHOIR,
        face: Face::Defence,
        rolled: false
    }));
    assert!(!asked_card_ability(&scenario));
}

#[test]
fn seal_of_insight_promotes_a_routed_novice_into_a_standing_cantor() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_insight"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    let routed = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(routed);
    scenario.script_dice("d");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    play(&mut scenario, CHOIR, "seal_of_insight");
    let (_, _, options) = ability(&scenario, CHOIR);
    let promote = Command::ReplaceUnit {
        unit: routed,
        with: "blade_cantor".into(),
    };
    assert_eq!(options.len(), 2);
    assert!(options.contains(&promote));
    let events = kinds(&scenario.play(CHOIR, promote));
    let cantor = events
        .iter()
        .find_map(|e| match e {
            EventKind::UnitReplaced { unit, .. } => Some(*unit),
            _ => None,
        })
        .unwrap();
    assert!(!scenario.state().pieces().unit(cantor).unwrap().routed);
}

/// «Печать стойкости»: можно потратить кубик защиты или духа ради трёх жетонов защиты;
/// певцы — два жетона защиты, если противник не уничтожит дрогнувший отряд.
#[test]
fn seal_of_endurance_trades_a_die_for_three_tokens_and_adds_two_more() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_endurance"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("dmo");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    play(&mut scenario, CHOIR, "seal_of_endurance");
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(options, [alternative(0), alternative(1), Command::Done]);
    // У Стражей нет дрогнувших: заплатить нечем, два жетона приходят сразу.
    let events = kinds(&scenario.play(CHOIR, alternative(0)));
    assert_eq!(gained(&events, CHOIR), (0, 5));
}

#[test]
fn seal_of_endurance_is_refused_by_destroying_a_routed_unit() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_endurance"]);
    scenario.unit(WARDENS, "watcher", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("o");
    scenario.advance(CHOIR, osselun, &[cantor]);
    // Тратить нечего: общая способность молчит, Стражей спрашивают сразу.
    play(&mut scenario, CHOIR, "seal_of_endurance");
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            Command::DestroyOwn {
                target: unit(routed)
            },
            Command::Done
        ]
    );
    let events = kinds(&scenario.play(
        WARDENS,
        Command::DestroyOwn {
            target: unit(routed),
        },
    ));
    assert_eq!(gained(&events, CHOIR), (0, 0));
    assert!(scenario.state().pieces().unit(routed).is_none());
}

/// «Печать гнева»: можно потратить кубик атаки или духа ради трёх жетонов атаки; певцы —
/// противник уничтожает дрогнувший отряд, если не потратит кубик защиты.
#[test]
fn seal_of_wrath_trades_a_die_and_the_opponent_spends_defence_to_save_a_unit() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_wrath"]);
    scenario.unit(WARDENS, "watcher", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("d");
    scenario.advance(CHOIR, osselun, &[cantor]);
    play(&mut scenario, CHOIR, "seal_of_wrath");
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(options, [alternative(0), Command::Done]);
    let events = kinds(&scenario.play(CHOIR, alternative(0)));
    assert_eq!(gained(&events, CHOIR), (3, 0));
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            spend(Face::Defence),
            Command::DestroyOwn {
                target: unit(routed)
            }
        ]
    );
    let events = kinds(&scenario.play(WARDENS, spend(Face::Defence)));
    let before_damage: Vec<_> = events
        .iter()
        .take_while(|e| !matches!(e, EventKind::DamageAssessed { .. }))
        .collect();
    assert!(before_damage.contains(&&EventKind::DiceLost {
        seat: WARDENS,
        face: Face::Defence,
        count: 1,
        spent: true
    }));
    assert!(
        !before_damage
            .iter()
            .any(|e| matches!(e, EventKind::UnitDestroyed { .. }))
    );
}

#[test]
fn seal_of_wrath_forces_the_loss_without_a_defence_die() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["seal_of_wrath"]);
    scenario.unit(WARDENS, "watcher", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let cantor = scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ddd");
    scenario.script_dice("m");
    scenario.advance(CHOIR, osselun, &[cantor]);
    let events = play(&mut scenario, CHOIR, "seal_of_wrath");
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { owner: WARDENS, unit, .. } if *unit == routed
    )));
    assert!(!asked_card_ability(&scenario));
}
