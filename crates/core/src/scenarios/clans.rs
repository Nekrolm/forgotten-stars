//! Ржавые кланы: боевые карты, улучшения приказов, события и способность фракции.
//!
//! Поле то же, что в `remnant.rs`: пара «Наследие — кланы», бой на Уркене. Для боя
//! кораблей — пустота у Тессина в домашней системе кланов и соседняя через границу.

use super::cards::{ability, asked_card_ability, card, gained, has, play, unit};
use super::remnant::{Arena, CLANS, REMNANT, arena, spend, voids};
use crate::combat::Role;
use crate::decision::Command;
use crate::dice::Face;
use crate::event::EventKind;
use crate::pieces::UnitId;
use crate::testkit::kinds;

fn clans_attack(a: &mut Arena, units: &[UnitId]) -> Vec<EventKind> {
    let urquen = a.urquen;
    kinds(&a.scenario.advance(CLANS, urquen, units))
}

fn remnant_attacks(a: &mut Arena, units: &[UnitId]) -> Vec<EventKind> {
    let urquen = a.urquen;
    kinds(&a.scenario.advance(REMNANT, urquen, units))
}

fn rerolled(events: &[EventKind], seat: crate::player::Seat) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, EventKind::DieRerolled { seat: s, .. } if *s == seat))
        .count()
}

fn active(events: &[EventKind], seat: crate::player::Seat, id: &str, on: bool) -> bool {
    events.contains(&EventKind::CardUnitAbility {
        seat,
        card: card(id),
        active: on,
    })
}

/// Ответить на все вопросы способностей первым вариантом.
fn settle(a: &mut Arena, events: &mut Vec<EventKind>) {
    while asked_card_ability(&a.scenario) {
        let request = a.scenario.pending().requests()[0].clone();
        events.extend(kinds(
            &a.scenario.play(request.seat, request.options[0].clone()),
        ));
    }
}

// ------------------------------------------------------------------ базовые карты

/// «Перемол»: перебросить свои кубики защиты; ломщики — по кубику защиты противника за
/// каждого.
#[test]
fn grinding_advance_rerolls_own_defence_and_enemy_defence_per_scrapper() {
    let mut a = arena(&[], &["grinding_advance"]);
    let scrappers = a.scenario.units(CLANS, "scrapper", a.xerith, 2);
    a.scenario.unit(REMNANT, "lightbearer", a.urquen);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oodd");
    a.scenario.script_dice("dddd");
    a.scenario.script_dice("oo" /* свои */);
    a.scenario.script_dice("mm" /* чужие */);
    clans_attack(&mut a, &scrappers);
    let events = play(&mut a.scenario, CLANS, "grinding_advance");
    assert_eq!(rerolled(&events, CLANS), 2);
    assert_eq!(rerolled(&events, REMNANT), 2);
    assert!(events.contains(&EventKind::DieRerolled {
        seat: REMNANT,
        from: Face::Defence,
        to: Face::Morale
    }));
}

#[test]
fn grinding_advance_does_nothing_without_defence_or_scrappers() {
    let mut a = arena(&[], &["grinding_advance"]);
    let welder = a.scenario.unit(CLANS, "welder", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[welder]);
    let events = play(&mut a.scenario, CLANS, "grinding_advance");
    assert_eq!(rerolled(&events, CLANS) + rerolled(&events, REMNANT), 0);
    assert!(active(&events, CLANS, "grinding_advance", false));
}

/// «Грязный приём»: жетоны атаки и защиты, переброс одного чужого кубика; плот — можно
/// пожертвовать плотом, и противник уничтожит свой отряд.
#[test]
fn dirty_trick_rerolls_an_enemy_die_and_trades_a_raft_for_a_unit() {
    let mut a = arena(&[], &["dirty_trick"]);
    let (near, across) = voids(&a.scenario, a.thessin);
    let rafts = a.scenario.units(CLANS, "hulk_raft", across, 2);
    let skiff = a.scenario.unit(REMNANT, "shard_skiff", near);
    let spire = a.scenario.unit(REMNANT, "nacre_spire", near);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("ooodddd");
    a.scenario.script_dice("m");
    a.scenario.advance(CLANS, near, &rafts);
    let events = play(&mut a.scenario, CLANS, "dirty_trick");
    assert_eq!(gained(&events, CLANS), (1, 1));
    let (_, _, options) = ability(&a.scenario, CLANS);
    assert_eq!(
        options,
        [
            Command::RerollDie {
                face: Face::Offence
            },
            Command::RerollDie {
                face: Face::Defence
            }
        ]
    );
    let events = kinds(&a.scenario.play(
        CLANS,
        Command::RerollDie {
            face: Face::Offence,
        },
    ));
    assert!(events.contains(&EventKind::DieRerolled {
        seat: REMNANT,
        from: Face::Offence,
        to: Face::Morale
    }));
    let (_, _, options) = ability(&a.scenario, CLANS);
    let sacrifice = Command::DestroyOwn {
        target: unit(rafts[0]),
    };
    assert_eq!(options, [sacrifice.clone(), Command::Done]);
    a.scenario.play(CLANS, sacrifice);
    let (_, owner, options) = ability(&a.scenario, REMNANT);
    assert_eq!(owner, CLANS);
    let lost = Command::DestroyOwn {
        target: unit(spire),
    };
    assert_eq!(
        options,
        [
            Command::DestroyOwn {
                target: unit(skiff)
            },
            lost.clone()
        ]
    );
    let events = kinds(&a.scenario.play(REMNANT, lost));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { unit, .. } if *unit == spire
    )));
}

#[test]
fn dirty_trick_without_a_raft_keeps_the_tokens_and_the_reroll() {
    let mut a = arena(&[], &["dirty_trick"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("m");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, CLANS, "dirty_trick");
    assert_eq!(gained(&events, CLANS), (1, 1));
    // У противника одна грань: выбирать нечего, переброс без вопроса.
    assert!(events.contains(&EventKind::DieRerolled {
        seat: REMNANT,
        from: Face::Defence,
        to: Face::Morale
    }));
    assert!(active(&events, CLANS, "dirty_trick", false));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Вой железа»: перебросить кубики духа у обоих; ломщики — дрогнувший в строй.
#[test]
fn scrap_howl_rerolls_morale_on_both_sides_and_rallies() {
    let mut a = arena(&[], &["scrap_howl"]);
    let scrappers = a.scenario.units(CLANS, "scrapper", a.xerith, 2);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("mmoo");
    a.scenario.script_dice("mo");
    a.scenario.script_dice("oo");
    a.scenario.script_dice("d");
    clans_attack(&mut a, &scrappers);
    a.scenario.rout(scrappers[1]);
    let events = play(&mut a.scenario, CLANS, "scrap_howl");
    assert_eq!(rerolled(&events, CLANS), 2);
    assert_eq!(rerolled(&events, REMNANT), 1);
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: CLANS,
        target: unit(scrappers[1]),
        area: a.urquen
    }));
}

#[test]
fn scrap_howl_needs_morale_and_a_routed_unit() {
    let mut a = arena(&[], &["scrap_howl"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, CLANS, "scrap_howl");
    assert_eq!(rerolled(&events, CLANS) + rerolled(&events, REMNANT), 0);
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatantRallied { .. }
    )));
}

/// «Толчок бронёй»: перебросить свои кубики атаки; ломщики — по кубику атаки противника
/// за каждого.
#[test]
fn plate_shove_rerolls_own_offence_and_enemy_offence_per_scrapper() {
    let mut a = arena(&[], &["plate_shove"]);
    let scrappers = a.scenario.units(CLANS, "scrapper", a.xerith, 2);
    a.scenario.unit(REMNANT, "lightbearer", a.urquen);
    a.scenario.script_dice("oodd");
    a.scenario.script_dice("oood");
    a.scenario.script_dice("mm");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &scrappers);
    let events = play(&mut a.scenario, CLANS, "plate_shove");
    assert_eq!(rerolled(&events, CLANS), 2);
    assert_eq!(rerolled(&events, REMNANT), 2);
}

#[test]
fn plate_shove_rerolls_no_more_enemy_dice_than_they_have() {
    let mut a = arena(&[], &["plate_shove"]);
    let scrappers = a.scenario.units(CLANS, "scrapper", a.xerith, 2);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("dddd");
    a.scenario.script_dice("od");
    a.scenario.script_dice("d");
    clans_attack(&mut a, &scrappers);
    let events = play(&mut a.scenario, CLANS, "plate_shove");
    assert_eq!(rerolled(&events, CLANS), 0);
    assert_eq!(rerolled(&events, REMNANT), 1);
}

/// «Мародёрство»: брошенный кубик; ломщики — значки верхней карты колоды противника до
/// конца раунда.
#[test]
fn loot_the_dead_borrows_icons_from_the_enemy_deck() {
    let mut a = arena(
        &[
            "shattered_mirror",
            "glass_veil",
            "glass_veil",
            "needle_light",
            "needle_light",
            "fading_step",
        ],
        &["loot_the_dead"],
    );
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("m");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, CLANS, "loot_the_dead");
    // Защитник раскрывает карту после атакующего; его вопрос об отступлении держит бой.
    let events = play(&mut a.scenario, REMNANT, "fading_step");
    assert!(events.contains(&EventKind::CombatIconsBorrowed {
        seat: REMNANT,
        card: card("shattered_mirror"),
        to: CLANS
    }));
    let combat = a.scenario.state().combat().unwrap();
    let side = combat.side(Role::Attacker);
    assert_eq!((side.borrowed.offence, side.borrowed.defence), (2, 1));
    // Карта вернулась в колоду противника.
    assert_eq!(a.scenario.state().player(REMNANT).combat_deck_size(), 1);
}

#[test]
fn loot_the_dead_finds_nothing_in_an_empty_deck() {
    let mut a = arena(&["glass_veil"], &["loot_the_dead"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("m");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, CLANS, "loot_the_dead");
    let events = play(&mut a.scenario, REMNANT, "glass_veil");
    assert!(active(&events, CLANS, "loot_the_dead", true));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatIconsBorrowed { .. }
    )));
}

// ------------------------------------------------------------------ боевые улучшения

/// «Доля ломовиков»: шагоход — противник сбрасывает открытую карту на выбор кланов.
#[test]
fn wreckers_due_discards_the_attackers_revealed_card() {
    let mut a = arena(&["mirror_guard"], &["wreckers_due"]);
    a.scenario.unit(CLANS, "furnace_walker", a.urquen);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("ddd");
    remnant_attacks(&mut a, &[husk]);
    play(&mut a.scenario, REMNANT, "mirror_guard");
    let events = play(&mut a.scenario, CLANS, "wreckers_due");
    assert!(events.contains(&EventKind::CombatCardDiscarded {
        seat: REMNANT,
        card: card("mirror_guard")
    }));
}

#[test]
fn wreckers_due_has_nothing_to_discard_when_attacking() {
    let mut a = arena(&["mirror_guard"], &["wreckers_due"]);
    let walker = a.scenario.unit(CLANS, "furnace_walker", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("ooo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[walker]);
    play(&mut a.scenario, REMNANT, "mirror_guard");
    let events = play(&mut a.scenario, CLANS, "wreckers_due");
    let discarded = events
        .iter()
        .take_while(|e| !matches!(e, EventKind::CombatCardRevealed { seat: REMNANT, .. }))
        .any(|e| matches!(e, EventKind::CombatCardDiscarded { .. }));
    assert!(!discarded);
}

/// «Железная пошлина»: шагоход — выбранный отряд противника уничтожается, если тот не
/// отдаст столько кубиков, каков уровень отряда.
#[test]
fn scrap_toll_destroys_a_unit_unless_dice_equal_to_its_level_are_paid() {
    let mut a = arena(&[], &["scrap_toll"]);
    let walker = a.scenario.unit(CLANS, "furnace_walker", a.xerith);
    let strider = a.scenario.unit(REMNANT, "mirror_strider", a.urquen);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("ooo");
    a.scenario.script_dice("ddmdd");
    clans_attack(&mut a, &[walker]);
    play(&mut a.scenario, CLANS, "scrap_toll");
    // Отряд нулевого уровня не годится: цель одна, вопрос сразу к противнику.
    let (_, owner, options) = ability(&a.scenario, REMNANT);
    assert_eq!(owner, CLANS);
    assert_eq!(
        options,
        [
            Command::PayDice {
                dice: vec![Face::Defence, Face::Morale]
            },
            Command::PayDice {
                dice: vec![Face::Defence, Face::Defence]
            },
            Command::Done
        ]
    );
    let events = kinds(&a.scenario.play(
        REMNANT,
        Command::PayDice {
            dice: vec![Face::Defence, Face::Morale],
        },
    ));
    assert!(events.contains(&EventKind::DiceLost {
        seat: REMNANT,
        face: Face::Morale,
        count: 1,
        spent: true
    }));
    assert!(
        !events
            .iter()
            .take_while(|e| !matches!(e, EventKind::DamageAssessed { .. }))
            .any(|e| matches!(e, EventKind::UnitDestroyed { unit, .. } if *unit == strider))
    );
}

#[test]
fn scrap_toll_destroys_when_refused_and_ignores_level_zero_units() {
    let mut a = arena(&[], &["scrap_toll", "scrap_toll"]);
    let walker = a.scenario.unit(CLANS, "furnace_walker", a.xerith);
    let strider = a.scenario.unit(REMNANT, "mirror_strider", a.urquen);
    a.scenario.script_dice("ooo");
    a.scenario.script_dice("ddd");
    clans_attack(&mut a, &[walker]);
    play(&mut a.scenario, CLANS, "scrap_toll");
    let events = kinds(&a.scenario.play(REMNANT, Command::Done));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { unit, .. } if *unit == strider
    )));

    let mut a = arena(&[], &["scrap_toll"]);
    let walker = a.scenario.unit(CLANS, "furnace_walker", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("ooo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[walker]);
    play(&mut a.scenario, CLANS, "scrap_toll");
    assert!(!asked_card_ability(&a.scenario));
}

/// «Таран»: краулер — три жетона атаки, и противник может отвести отряд.
#[test]
fn ram_charge_gives_offence_and_lets_the_enemy_retreat() {
    let mut a = arena(&[], &["ram_charge"]);
    let crawler = a.scenario.unit(CLANS, "junk_crawler", a.xerith);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("ooo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[crawler]);
    let events = play(&mut a.scenario, CLANS, "ram_charge");
    assert_eq!(gained(&events, CLANS), (3, 0));
    let (_, owner, options) = ability(&a.scenario, REMNANT);
    assert_eq!(owner, CLANS);
    assert_eq!(
        options,
        [Command::RetreatUnit { unit: husk }, Command::Done]
    );
    a.scenario
        .play(REMNANT, Command::RetreatUnit { unit: husk });
    let events = kinds(&a.scenario.play(REMNANT, Command::Retreat { to: a.zhaleth }));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitsRetreated { seat: REMNANT, to, .. } if *to == a.zhaleth
    )));
}

#[test]
fn ram_charge_needs_a_crawler() {
    let mut a = arena(&[], &["ram_charge"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, CLANS, "ram_charge");
    assert_eq!(gained(&events, CLANS), (0, 0));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Стена из лома»: бесплатный жетон подкрепления; краулер — при перевесе в отрядах
/// по два жетона атаки и защиты.
#[test]
fn salvage_wall_places_a_reinforcement_that_makes_the_difference() {
    let mut a = arena(&[], &["salvage_wall"]);
    let crawler = a.scenario.unit(CLANS, "junk_crawler", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("ooo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[crawler]);
    let events = play(&mut a.scenario, CLANS, "salvage_wall");
    assert!(events.contains(&EventKind::ReinforcementPlaced {
        seat: CLANS,
        area: a.urquen
    }));
    assert_eq!(gained(&events, CLANS), (2, 2));
}

#[test]
fn salvage_wall_gives_no_tokens_without_more_units() {
    let mut a = arena(&[], &["salvage_wall"]);
    let crawler = a.scenario.unit(CLANS, "junk_crawler", a.xerith);
    a.scenario.units(REMNANT, "glass_husk", a.urquen, 2);
    a.scenario.script_dice("ooo");
    a.scenario.script_dice("dddd");
    clans_attack(&mut a, &[crawler]);
    let events = play(&mut a.scenario, CLANS, "salvage_wall");
    assert!(events.contains(&EventKind::ReinforcementPlaced {
        seat: CLANS,
        area: a.urquen
    }));
    assert_eq!(gained(&events, CLANS), (0, 0));
}

/// «Ржавый вал»: дрогнувший в строй; ломщики — жетон атаки за каждого ломщика и плот.
#[test]
fn rust_tide_rallies_then_counts_scrappers() {
    let mut a = arena(&[], &["rust_tide"]);
    let scrappers = a.scenario.units(CLANS, "scrapper", a.xerith, 3);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oooooo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &scrappers);
    a.scenario.rout(scrappers[2]);
    let events = play(&mut a.scenario, CLANS, "rust_tide");
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: CLANS,
        target: unit(scrappers[2]),
        area: a.urquen
    }));
    assert_eq!(gained(&events, CLANS), (3, 0));
}

#[test]
fn rust_tide_without_scrappers_gives_only_its_icons() {
    let mut a = arena(&[], &["rust_tide"]);
    let welder = a.scenario.unit(CLANS, "welder", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[welder]);
    let events = play(&mut a.scenario, CLANS, "rust_tide");
    assert_eq!(gained(&events, CLANS), (0, 0));
    assert!(active(&events, CLANS, "rust_tide", false));
}

/// «Грохот моторов»: перебросить все кубики обоих; ломщики — до конца боя каждый жетон,
/// полученный противником, кланы получают тоже.
#[test]
fn din_of_engines_mirrors_enemy_tokens_for_the_whole_combat() {
    let mut a = arena(&["blinding_flare"], &["din_of_engines"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("dd" /* кланы */);
    a.scenario.script_dice("oo" /* Наследие */);
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, CLANS, "din_of_engines");
    let mut events = play(&mut a.scenario, REMNANT, "blinding_flare");
    settle(&mut a, &mut events);
    assert_eq!(rerolled(&events, CLANS), 2);
    assert_eq!(rerolled(&events, REMNANT), 2);
    let mirrored = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                EventKind::CombatTokenGained {
                    seat: CLANS,
                    face: Face::Defence,
                    mirrored: true
                }
            )
        })
        .count();
    assert_eq!(mirrored, 2);
}

#[test]
fn din_of_engines_mirrors_nothing_without_scrappers() {
    let mut a = arena(&["blinding_flare"], &["din_of_engines"]);
    let welder = a.scenario.unit(CLANS, "welder", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("dddd");
    clans_attack(&mut a, &[welder]);
    play(&mut a.scenario, CLANS, "din_of_engines");
    let mut events = play(&mut a.scenario, REMNANT, "blinding_flare");
    settle(&mut a, &mut events);
    assert_eq!(gained(&events, REMNANT), (0, 2));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatTokenGained { mirrored: true, .. }
    )));
}

/// «Куча хлама»: бесплатный жетон подкрепления; при перевесе в отрядах у противника
/// дрогнет отряд, если он не отдаст кубик духа.
#[test]
fn scrap_heap_threatens_a_rout_when_outnumbering() {
    let mut a = arena(&[], &["scrap_heap"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("md");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, CLANS, "scrap_heap");
    let (_, owner, options) = ability(&a.scenario, REMNANT);
    assert_eq!(owner, CLANS);
    assert_eq!(
        options,
        [
            spend(Face::Morale),
            Command::RoutUnit { target: unit(husk) }
        ]
    );
    let events = kinds(&a.scenario.play(REMNANT, spend(Face::Morale)));
    assert!(events.contains(&EventKind::DiceLost {
        seat: REMNANT,
        face: Face::Morale,
        count: 1,
        spent: true
    }));
}

#[test]
fn scrap_heap_threatens_nothing_at_equal_numbers() {
    let mut a = arena(&[], &["scrap_heap"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.units(REMNANT, "glass_husk", a.urquen, 2);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("mmdd");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, CLANS, "scrap_heap");
    assert!(events.contains(&EventKind::ReinforcementPlaced {
        seat: CLANS,
        area: a.urquen
    }));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Встряска»: противник перебрасывает кубики атаки; сварщики — жетон атаки.
#[test]
fn shaking_salvo_rerolls_enemy_offence() {
    let mut a = arena(&[], &["shaking_salvo"]);
    let welder = a.scenario.unit(CLANS, "welder", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("od");
    a.scenario.script_dice("d");
    clans_attack(&mut a, &[welder]);
    let events = play(&mut a.scenario, CLANS, "shaking_salvo");
    assert!(events.contains(&EventKind::DieRerolled {
        seat: REMNANT,
        from: Face::Offence,
        to: Face::Defence
    }));
    assert_eq!(gained(&events, CLANS), (1, 0));
}

#[test]
fn shaking_salvo_without_enemy_offence_only_adds_the_token() {
    let mut a = arena(&[], &["shaking_salvo"]);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, CLANS, "shaking_salvo");
    assert_eq!(rerolled(&events, REMNANT), 0);
    assert_eq!(gained(&events, CLANS), (0, 0));
}

/// «Сотрясающий таран»: противник перебрасывает кубики защиты; сварщики — жетон защиты.
#[test]
fn jolting_ram_rerolls_enemy_defence() {
    let mut a = arena(&[], &["jolting_ram"]);
    let welder = a.scenario.unit(CLANS, "welder", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("mo");
    clans_attack(&mut a, &[welder]);
    let events = play(&mut a.scenario, CLANS, "jolting_ram");
    assert_eq!(rerolled(&events, REMNANT), 2);
    assert_eq!(gained(&events, CLANS), (0, 1));
}

#[test]
fn jolting_ram_without_enemy_defence_only_adds_the_token() {
    let mut a = arena(&[], &["jolting_ram"]);
    let welder = a.scenario.unit(CLANS, "welder", a.xerith);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("om");
    clans_attack(&mut a, &[welder]);
    let events = play(&mut a.scenario, CLANS, "jolting_ram");
    assert_eq!(rerolled(&events, REMNANT), 0);
    assert_eq!(gained(&events, CLANS), (0, 1));
}

// ------------------------------------------------------------------ улучшения приказов

use super::order_upgrades::{give_upgrade, skip, upgrade_request, used};
use super::remnant::strike_field;
use crate::decision::DecisionKind;
use crate::economy::AssetKind;
use crate::orders::OrderKind;
use crate::pieces::StructureKind;

/// «Набег за добычей»: кубик духа удара отнимает у противника жетон ресурса.
#[test]
fn plunder_run_takes_an_asset_for_a_morale_die() {
    let mut s = strike_field(CLANS, "plunder_run", "chain_hulk", &["glass_husk"]);
    s.scenario.give(REMNANT, AssetKind::Forge, 1);
    s.scenario.give(REMNANT, AssetKind::Reinforcement, 1);
    s.scenario.script_dice("mdd");
    s.strike(CLANS);
    let (_, options) = upgrade_request(&s.scenario, CLANS).expect("plunder offered");
    let forge = Command::ChooseAsset {
        kind: AssetKind::Forge,
    };
    assert!(options.contains(&forge));
    assert!(options.contains(&Command::ChooseAsset {
        kind: AssetKind::Reinforcement
    }));
    assert_eq!(options.last(), Some(&Command::Done));
    let events = kinds(&s.scenario.play(CLANS, forge));
    assert!(events.contains(&EventKind::AssetLost {
        seat: REMNANT,
        kind: AssetKind::Forge
    }));
    assert!(events.contains(&EventKind::AssetGained {
        seat: CLANS,
        kind: AssetKind::Forge
    }));
    assert_eq!(
        s.scenario
            .state()
            .player(CLANS)
            .assets
            .count(AssetKind::Forge),
        1
    );
}

#[test]
fn plunder_run_needs_an_asset_to_take_and_a_morale_die() {
    let mut s = strike_field(CLANS, "plunder_run", "chain_hulk", &["glass_husk"]);
    s.scenario.script_dice("mdd");
    s.strike(CLANS);
    assert!(upgrade_request(&s.scenario, CLANS).is_none());

    let mut s = strike_field(CLANS, "plunder_run", "chain_hulk", &["glass_husk"]);
    s.scenario.give(REMNANT, AssetKind::Forge, 1);
    s.scenario.script_dice("odd");
    s.strike(CLANS);
    assert!(upgrade_request(&s.scenario, CLANS).is_none());
}

/// «Снять пенку»: любой кубик удара — снабжение себе и минус снабжение противнику.
#[test]
fn skim_raid_turns_a_strike_die_into_materiel() {
    let mut s = strike_field(CLANS, "skim_raid", "chain_hulk", &["glass_husk"]);
    s.scenario.set_materiel(REMNANT, 3);
    s.scenario.set_materiel(CLANS, 0);
    s.scenario.script_dice("odd");
    s.strike(CLANS);
    let (_, options) = upgrade_request(&s.scenario, CLANS).expect("skim offered");
    assert_eq!(
        options,
        [spend(Face::Offence), spend(Face::Defence), Command::Done]
    );
    let events = kinds(&s.scenario.play(CLANS, spend(Face::Defence)));
    assert!(events.contains(&EventKind::MaterielLost {
        seat: REMNANT,
        amount: 1
    }));
    assert_eq!(s.scenario.state().player(CLANS).materiel.amount(), 1);
    assert_eq!(s.scenario.state().player(REMNANT).materiel.amount(), 2);
}

#[test]
fn skim_raid_still_pays_when_the_victim_is_broke() {
    let mut s = strike_field(CLANS, "skim_raid", "hulk_raft", &["glass_husk"]);
    s.scenario.set_materiel(REMNANT, 0);
    s.scenario.set_materiel(CLANS, 0);
    s.scenario.script_dice("m");
    s.strike(CLANS);
    let events = kinds(&s.scenario.play(CLANS, spend(Face::Morale)));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::MaterielLost { .. }
    )));
    assert_eq!(s.scenario.state().player(CLANS).materiel.amount(), 1);
}

/// «Приказы из лома»: стратегия исполняется как любой другой приказ.
fn scrap_orders() -> Arena {
    let mut a = arena(&[], &[]);
    give_upgrade(&mut a.scenario, CLANS, "scrap_orders");
    a.scenario
        .structure(CLANS, StructureKind::Factory, a.thessin);
    a.scenario.unit(CLANS, "scrapper", a.thessin);
    a.scenario.set_materiel(CLANS, 6);
    let system = a.scenario.state().board.area(a.thessin).system;
    a.scenario.reveal(CLANS, system, OrderKind::Strategize);
    a
}

#[test]
fn scrap_orders_executes_strategize_as_a_deploy() {
    let mut a = scrap_orders();
    let (_, options) = upgrade_request(&a.scenario, CLANS).expect("scrap orders offered");
    let deploy = Command::ExecuteAs {
        kind: OrderKind::Deploy,
    };
    assert_eq!(
        options,
        [
            deploy.clone(),
            Command::ExecuteAs {
                kind: OrderKind::Dominate
            },
            Command::ExecuteAs {
                kind: OrderKind::Advance
            },
            Command::Done
        ]
    );
    let events = kinds(&a.scenario.play(CLANS, deploy));
    assert!(used(&events, CLANS, "scrap_orders"));
    assert!(
        a.scenario
            .awaits(CLANS, |k| matches!(k, DecisionKind::DeployUnits { .. }))
    );
}

#[test]
fn scrap_orders_declined_keeps_the_strategize() {
    let mut a = scrap_orders();
    a.scenario.play(CLANS, Command::Done);
    assert!(
        a.scenario
            .awaits(CLANS, |k| matches!(k, DecisionKind::BuyUpgrades { .. }))
    );
}

/// «Сначала леса»: постройку можно купить ещё до отрядов.
fn scaffold(materiel: u8) -> Arena {
    let mut a = arena(&[], &[]);
    give_upgrade(&mut a.scenario, CLANS, "scaffold_first");
    a.scenario
        .structure(CLANS, StructureKind::Factory, a.thessin);
    a.scenario.unit(CLANS, "scrapper", a.zhaleth);
    a.scenario.set_materiel(CLANS, materiel);
    let system = a.scenario.state().board.area(a.thessin).system;
    a.scenario.reveal(CLANS, system, OrderKind::Deploy);
    a.scenario.play(CLANS, Command::Execute);
    a
}

#[test]
fn scaffold_first_offers_structures_alongside_units() {
    let mut a = scaffold(10);
    let (_, options) = upgrade_request(&a.scenario, CLANS).expect("scaffold offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    a.scenario.play(CLANS, Command::Execute);
    let options = a.scenario.options(CLANS);
    assert!(
        a.scenario
            .awaits(CLANS, |k| matches!(k, DecisionKind::DeployUnits { .. }))
    );
    let zhaleth = a.zhaleth;
    let build = options
        .iter()
        .find(|o| matches!(o, Command::BuyStructure { area, .. } if *area == zhaleth))
        .cloned()
        .expect("a structure before units");
    assert!(options.iter().any(|o| matches!(o, Command::BuyUnit { .. })));
    let events = kinds(&a.scenario.play(CLANS, build));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::StructurePurchased { .. }
    )));
    // Постройка уже куплена: дальше только отряды.
    let options = a.scenario.options(CLANS);
    assert!(
        !options
            .iter()
            .any(|o| matches!(o, Command::BuyStructure { .. }))
    );
}

#[test]
fn scaffold_first_is_not_offered_without_an_affordable_structure() {
    let a = scaffold(0);
    assert!(upgrade_request(&a.scenario, CLANS).is_none());
}

/// «Мост из остовов»: два наземных отряда идут через выбранную пустоту, как по кораблям.
fn bridge(use_it: bool) -> (Arena, AreaId, Vec<UnitId>) {
    let mut a = arena(&[], &[]);
    give_upgrade(&mut a.scenario, CLANS, "hull_bridge");
    let praxum = a.scenario.world("praxum");
    let target = a.scenario.state().board.area(praxum).system;
    let void = {
        let board = &a.scenario.state().board;
        board
            .links(a.zhaleth)
            .iter()
            .map(|link| link.to)
            .find(|&area| board.area(area).is_void() && board.area(area).system == target)
            .expect("a void between the systems")
    };
    // Залет вмещает двоих; третий ломщик идёт с Уркена через Залет.
    let mut scrappers = a.scenario.units(CLANS, "scrapper", a.zhaleth, 2);
    scrappers.push(a.scenario.unit(CLANS, "scrapper", a.urquen));
    // Без фигур на поле Наследие выбыло бы, и партия кончилась бы сразу.
    a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.reveal(CLANS, target, OrderKind::Advance);
    a.scenario.play(CLANS, Command::Execute);
    let (_, options) = upgrade_request(&a.scenario, CLANS).expect("bridge offered");
    assert!(options.contains(&Command::ChooseArea { area: void }));
    if use_it {
        a.scenario.play(CLANS, Command::ChooseArea { area: void });
    } else {
        a.scenario.play(CLANS, Command::Done);
    }
    skip(&mut a.scenario, CLANS, |k| {
        matches!(k, DecisionKind::MoveShips { .. })
    });
    (a, praxum, scrappers)
}

use crate::board::AreaId;
use crate::pieces::UnitId as Unit;

#[test]
fn hull_bridge_carries_two_ground_units_across_a_void() {
    let (mut a, praxum, scrappers) = bridge(true);
    let to_praxum = |unit: Unit| Command::MoveUnit { unit, to: praxum };
    assert!(a.scenario.options(CLANS).contains(&to_praxum(scrappers[0])));
    a.scenario.play(CLANS, to_praxum(scrappers[0]));
    a.scenario.play(CLANS, to_praxum(scrappers[1]));
    // Мост держит двоих: третьему пути нет, и наступление на этом кончилось.
    assert!(
        !a.scenario
            .awaits(CLANS, |k| matches!(k, DecisionKind::MoveGroundUnits { .. }))
    );
    assert_eq!(
        a.scenario.state().pieces().unit(scrappers[2]).unwrap().area,
        a.urquen
    );
}

#[test]
fn hull_bridge_declined_leaves_the_void_impassable() {
    let (a, praxum, scrappers) = bridge(false);
    assert!(
        !a.scenario
            .awaits(CLANS, |k| matches!(k, DecisionKind::MoveGroundUnits { .. }))
    );
    assert!(
        scrappers
            .iter()
            .all(|&u| a.scenario.state().pieces().unit(u).unwrap().area != praxum)
    );
}
