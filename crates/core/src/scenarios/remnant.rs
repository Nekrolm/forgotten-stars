//! Наследие Ашар: боевые карты, улучшения приказов, события и способность фракции.
//!
//! Партия по раскладке дуэли для пары «Наследие — Ржавые кланы»: Наследие на месте 0,
//! кланы на месте 1. Поле пустое, бой идёт на мире Уркен (домашняя система кланов);
//! атакующий приходит с соседнего Ксерита из соседней системы, а отступать защитник может
//! на Залет и Тессин той же системы.

use super::cards::{ability, asked_card_ability, card, gained, has, play, tokens, unit};
use crate::board::AreaId;
use crate::combat::Role;
use crate::decision::Command;
use crate::dice::Face;
use crate::event::EventKind;
use crate::pieces::UnitId;
use crate::player::Seat;
use crate::testkit::{Scenario, kinds};

pub(super) const REMNANT: Seat = Seat(0);
pub(super) const CLANS: Seat = Seat(1);

pub(super) struct Arena {
    pub scenario: Scenario,
    /// Поле боя: мир в домашней системе кланов.
    pub urquen: AreaId,
    /// Соседний мир в соседней системе: отсюда приходит атакующий.
    pub xerith: AreaId,
    /// Соседи Уркена в той же системе.
    pub zhaleth: AreaId,
    pub thessin: AreaId,
}

pub(super) fn arena(remnant: &[&str], clans: &[&str]) -> Arena {
    let mut scenario = Scenario::empty_pair("remnant", "clans");
    scenario.combat_deck(REMNANT, remnant);
    scenario.combat_deck(CLANS, clans);
    // Жетоны подкрепления со старта кланов спрашивали бы о вводе в каждый бой.
    for seat in [REMNANT, CLANS] {
        scenario.state_mut().player_mut(seat).assets = Default::default();
    }
    Arena {
        urquen: scenario.world("urquen"),
        xerith: scenario.world("xerith"),
        zhaleth: scenario.world("zhaleth"),
        thessin: scenario.world("thessin"),
        scenario,
    }
}

/// Кубики стороны: (атака, защита, дух).
pub(super) fn dice(scenario: &Scenario, seat: Seat) -> (usize, usize, usize) {
    let combat = scenario.state().combat().expect("combat is under way");
    let pool = &combat.side(combat.role_of(seat).unwrap()).dice;
    (
        pool.count(Face::Offence),
        pool.count(Face::Defence),
        pool.count(Face::Morale),
    )
}

pub(super) fn hand(scenario: &Scenario, seat: Seat) -> Vec<crate::combat::CombatCardId> {
    let combat = scenario.state().combat().expect("combat is under way");
    combat.side(combat.role_of(seat).unwrap()).hand.clone()
}

pub(super) fn side_mut(scenario: &mut Scenario, role: Role) -> &mut crate::combat::CombatSide {
    scenario
        .state_mut()
        .combat
        .as_mut()
        .expect("combat is under way")
        .side_mut(role)
}

pub(super) fn alternative(index: u8) -> Command {
    Command::ChooseAlternative { index }
}

pub(super) fn spend(face: Face) -> Command {
    Command::SpendDie { face }
}

pub(super) fn discard(id: &str) -> Command {
    Command::DiscardCard { card: card(id) }
}

fn active(events: &[EventKind], seat: Seat, id: &str, on: bool) -> bool {
    events.contains(&EventKind::CardUnitAbility {
        seat,
        card: card(id),
        active: on,
    })
}

/// Наследие атакует Уркен с Ксерита отрядами `units`.
fn remnant_attacks(arena: &mut Arena, units: &[UnitId]) -> Vec<EventKind> {
    let urquen = arena.urquen;
    kinds(&arena.scenario.advance(REMNANT, urquen, units))
}

/// Кланы атакуют Уркен с Ксерита отрядами `units`.
fn clans_attack(arena: &mut Arena, units: &[UnitId]) -> Vec<EventKind> {
    let urquen = arena.urquen;
    kinds(&arena.scenario.advance(CLANS, urquen, units))
}

// ------------------------------------------------------------------ базовые карты

/// «Эхо света»: в строй или кубик духа, затем карта из руки ради значков.
#[test]
fn echo_of_light_rallies_and_plays_a_card_for_its_icons() {
    let mut a = arena(&["needle_light", "glass_veil", "echo_of_light"], &[]);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    let routed = a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.rout(routed);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, REMNANT, "echo_of_light");
    let (_, owner, options) = ability(&a.scenario, REMNANT);
    assert_eq!(owner, REMNANT);
    assert_eq!(options, [alternative(0), alternative(1)]);
    let events = kinds(&a.scenario.play(REMNANT, alternative(0)));
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: REMNANT,
        target: unit(routed),
        area: a.urquen
    }));
    let (_, _, options) = ability(&a.scenario, REMNANT);
    assert_eq!(options, [discard("glass_veil"), discard("needle_light")]);
    let events = kinds(&a.scenario.play(REMNANT, discard("glass_veil")));
    assert!(events.contains(&EventKind::CombatCardPlayedForIcons {
        seat: REMNANT,
        card: card("glass_veil")
    }));
    assert!(!hand(&a.scenario, REMNANT).contains(&card("glass_veil")));
}

#[test]
fn echo_of_light_gains_morale_without_routed_units_or_a_hand() {
    let mut a = arena(&["echo_of_light"], &[]);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, REMNANT, "echo_of_light");
    assert!(events.contains(&EventKind::DieGained {
        seat: REMNANT,
        face: Face::Morale,
        rolled: false
    }));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatCardPlayedForIcons { .. }
    )));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Стеклянная завеса»: брошенный кубик; оболочки — противник теряет кубик на выбор.
#[test]
fn glass_veil_makes_the_opponent_lose_a_die_of_their_choice() {
    let mut a = arena(&["glass_veil"], &[]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("od");
    a.scenario.script_dice("m");
    remnant_attacks(&mut a, &[husk]);
    let events = play(&mut a.scenario, REMNANT, "glass_veil");
    assert!(events.contains(&EventKind::DieGained {
        seat: REMNANT,
        face: Face::Morale,
        rolled: true
    }));
    let (_, owner, options) = ability(&a.scenario, CLANS);
    assert_eq!(owner, REMNANT);
    assert_eq!(
        options,
        [
            Command::LoseDie {
                face: Face::Offence
            },
            Command::LoseDie {
                face: Face::Defence
            }
        ]
    );
    let events = kinds(&a.scenario.play(
        CLANS,
        Command::LoseDie {
            face: Face::Defence,
        },
    ));
    assert!(events.contains(&EventKind::DiceLost {
        seat: CLANS,
        face: Face::Defence,
        count: 1,
        spent: false
    }));
}

#[test]
fn glass_veil_only_rolls_without_a_husk_or_skiff() {
    let mut a = arena(&["glass_veil"], &[]);
    let bearer = a.scenario.unit(REMNANT, "lightbearer", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("od");
    a.scenario.script_dice("m");
    remnant_attacks(&mut a, &[bearer]);
    let events = play(&mut a.scenario, REMNANT, "glass_veil");
    assert!(active(&events, REMNANT, "glass_veil", false));
    assert!(!asked_card_ability(&a.scenario));
    assert_eq!(dice(&a.scenario, CLANS), (1, 1, 0));
}

/// «Тающий шаг»: атакующему жетоны атаки и защиты, защитник может отвести отряд.
#[test]
fn fading_step_gives_tokens_to_the_attacker() {
    let mut a = arena(&["fading_step"], &[]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    remnant_attacks(&mut a, &[husk]);
    let events = play(&mut a.scenario, REMNANT, "fading_step");
    assert_eq!(gained(&events, REMNANT), (1, 1));
    assert!(!asked_card_ability(&a.scenario));
}

#[test]
fn fading_step_lets_the_defender_retreat_a_unit() {
    let mut a = arena(&["fading_step"], &[]);
    let husks = a.scenario.units(REMNANT, "glass_husk", a.urquen, 2);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dddd");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, REMNANT, "fading_step");
    assert_eq!(gained(&events, REMNANT), (0, 0));
    let (_, _, options) = ability(&a.scenario, REMNANT);
    // Одинаковые отряды взаимозаменяемы: предлагается один из них.
    assert_eq!(
        options,
        [Command::RetreatUnit { unit: husks[0] }, Command::Done]
    );
    a.scenario
        .play(REMNANT, Command::RetreatUnit { unit: husks[0] });
    assert_eq!(
        a.scenario.options(REMNANT),
        [
            Command::Retreat { to: a.zhaleth },
            Command::Retreat { to: a.thessin }
        ]
    );
    let events = kinds(&a.scenario.play(REMNANT, Command::Retreat { to: a.thessin }));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitsRetreated { seat: REMNANT, units, .. } if units == &[husks[0]]
    )));
}

/// «Игла света»: брошенный кубик; оболочки — дух на то, чтобы у противника дрогнул отряд.
#[test]
fn needle_light_spends_morale_to_rout_an_enemy() {
    let mut a = arena(&["needle_light"], &[]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("m");
    remnant_attacks(&mut a, &[husk]);
    play(&mut a.scenario, REMNANT, "needle_light");
    let (_, _, options) = ability(&a.scenario, REMNANT);
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&a.scenario.play(REMNANT, Command::Execute));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitRouted { owner: CLANS, .. }
    )));
    assert_eq!(dice(&a.scenario, REMNANT).2, 0);
}

#[test]
fn needle_light_asks_nothing_without_a_morale_die() {
    let mut a = arena(&["needle_light"], &[]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("o");
    remnant_attacks(&mut a, &[husk]);
    let events = play(&mut a.scenario, REMNANT, "needle_light");
    assert!(active(&events, REMNANT, "needle_light", true));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Дрейфующие осколки»: два жетона атаки; оболочки — дух на вывод отряда из боя.
#[test]
fn drifting_shards_moves_a_unit_out_of_combat() {
    let mut a = arena(&["drifting_shards"], &[]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("mm");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, REMNANT, "drifting_shards");
    assert_eq!(gained(&events, REMNANT), (2, 0));
    let (_, _, options) = ability(&a.scenario, REMNANT);
    assert_eq!(
        options,
        [
            Command::MoveUnit {
                unit: husk,
                to: a.xerith
            },
            Command::MoveUnit {
                unit: husk,
                to: a.zhaleth
            },
            Command::MoveUnit {
                unit: husk,
                to: a.thessin
            },
            Command::Done
        ]
    );
    let events = kinds(&a.scenario.play(
        REMNANT,
        Command::MoveUnit {
            unit: husk,
            to: a.thessin,
        },
    ));
    assert!(events.contains(&EventKind::DiceLost {
        seat: REMNANT,
        face: Face::Morale,
        count: 1,
        spent: true
    }));
    assert!(events.contains(&EventKind::UnitMoved {
        unit: husk,
        from: a.urquen,
        to: a.thessin
    }));
}

#[test]
fn drifting_shards_keeps_enemy_areas_closed() {
    let mut a = arena(&["drifting_shards"], &[]);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.unit(CLANS, "scrapper", a.zhaleth);
    a.scenario.unit(CLANS, "scrapper", a.thessin);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("mm");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, REMNANT, "drifting_shards");
    // Ксерит опустел после наступления: туда можно, к врагу нельзя.
    let (_, _, options) = ability(&a.scenario, REMNANT);
    assert!(options.iter().all(|c| matches!(
        c,
        Command::MoveUnit { to, .. } if *to == a.xerith
    ) || *c == Command::Done));
}

// ------------------------------------------------------------------ боевые улучшения

fn deferred_at(scenario: &Scenario, area: AreaId) -> bool {
    scenario.state().deferred_combats().any(|c| c.area == area)
}

/// «Светлый прилив»: брошенный кубик и три жетона защиты, если противник не отдаст кубик
/// духа; ходок — дух на вывод любого числа отрядов нулевого и первого уровня в одну
/// область, хоть к врагу.
#[test]
fn lucent_tide_moves_light_units_even_into_enemy_areas() {
    let mut a = arena(&["lucent_tide"], &[]);
    a.scenario.unit(REMNANT, "mirror_strider", a.urquen);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.unit(CLANS, "scrapper", a.thessin);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("mo");
    a.scenario.script_dice("mmddd");
    a.scenario.script_dice("d");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, REMNANT, "lucent_tide");
    let (_, owner, options) = ability(&a.scenario, CLANS);
    assert_eq!(owner, REMNANT);
    assert_eq!(options, [spend(Face::Morale), Command::Done]);
    let events = kinds(&a.scenario.play(CLANS, spend(Face::Morale)));
    assert_eq!(gained(&events, REMNANT), (0, 0));
    let (_, _, options) = ability(&a.scenario, REMNANT);
    assert_eq!(
        options,
        [
            Command::MoveUnit {
                unit: husk,
                to: a.xerith
            },
            Command::MoveUnit {
                unit: husk,
                to: a.zhaleth
            },
            Command::MoveUnit {
                unit: husk,
                to: a.thessin
            },
            Command::Done
        ]
    );
    let events = kinds(&a.scenario.play(
        REMNANT,
        Command::MoveUnit {
            unit: husk,
            to: a.thessin,
        },
    ));
    assert!(events.contains(&EventKind::AreaContested {
        area: a.thessin,
        by_advance: false
    }));
    let thessin = a.thessin;
    assert!(
        deferred_at(&a.scenario, thessin)
            || has(
                &events,
                |e| matches!(e, EventKind::CombatStarted { area, .. } if *area == thessin)
            )
    );
}

#[test]
fn lucent_tide_gives_defence_when_the_opponent_cannot_pay() {
    let mut a = arena(&["lucent_tide"], &[]);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("mm");
    a.scenario.script_dice("d");
    clans_attack(&mut a, &[scrapper]);
    let events = play(&mut a.scenario, REMNANT, "lucent_tide");
    assert_eq!(gained(&events, REMNANT), (0, 3));
    assert!(active(&events, REMNANT, "lucent_tide", false));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Расколотое зеркало»: кубики духа в атаку; ходок — в атаке два жетона атаки.
#[test]
fn shattered_mirror_turns_morale_into_offence_and_adds_tokens_in_attack() {
    let mut a = arena(&["shattered_mirror"], &[]);
    let strider = a.scenario.unit(REMNANT, "mirror_strider", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("mmo");
    a.scenario.script_dice("dd");
    remnant_attacks(&mut a, &[strider]);
    play(&mut a.scenario, REMNANT, "shattered_mirror");
    let (_, _, options) = ability(&a.scenario, REMNANT);
    let convert = Command::ConvertDie { from: Face::Morale };
    assert_eq!(options, [convert.clone(), Command::Done]);
    a.scenario.play(REMNANT, convert.clone());
    assert_eq!(dice(&a.scenario, REMNANT), (2, 0, 1));
    let events = kinds(&a.scenario.play(REMNANT, convert));
    assert_eq!(gained(&events, REMNANT), (2, 0));
}

#[test]
fn shattered_mirror_strips_defence_tokens_when_defending() {
    let mut a = arena(&["shattered_mirror"], &[]);
    a.scenario.unit(REMNANT, "mirror_strider", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("ddd");
    clans_attack(&mut a, &[scrapper]);
    side_mut(&mut a.scenario, Role::Attacker).tokens.defence = 2;
    let events = play(&mut a.scenario, REMNANT, "shattered_mirror");
    assert!(events.contains(&EventKind::CombatTokensLost {
        seat: CLANS,
        face: Face::Defence,
        count: 2
    }));
    assert_eq!(gained(&events, REMNANT), (0, 0));
}

/// «Зов владыки»: брошенный кубик и карта из колоды; владыка — карта из руки ради значков.
#[test]
fn sovereign_recall_draws_and_plays_another_card_for_icons() {
    let mut a = arena(
        &[
            "blinding_flare",
            "mirror_guard",
            "keen_edge",
            "pale_ward",
            "needle_light",
            "sovereign_recall",
        ],
        &[],
    );
    let sovereign = a.scenario.unit(REMNANT, "hollow_sovereign", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oooo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("o");
    remnant_attacks(&mut a, &[sovereign]);
    assert!(!hand(&a.scenario, REMNANT).contains(&card("blinding_flare")));
    let events = play(&mut a.scenario, REMNANT, "sovereign_recall");
    assert!(events.contains(&EventKind::CombatCardsDrawn {
        seat: REMNANT,
        count: 1
    }));
    let (_, _, options) = ability(&a.scenario, REMNANT);
    assert!(options.contains(&discard("blinding_flare")));
    assert_eq!(options.len(), 5);
    let events = kinds(&a.scenario.play(REMNANT, discard("blinding_flare")));
    assert!(events.contains(&EventKind::CombatCardPlayedForIcons {
        seat: REMNANT,
        card: card("blinding_flare")
    }));
}

#[test]
fn sovereign_recall_draws_nothing_from_an_empty_deck() {
    let mut a = arena(&["sovereign_recall"], &[]);
    let bearer = a.scenario.unit(REMNANT, "lightbearer", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("o");
    remnant_attacks(&mut a, &[bearer]);
    let events = play(&mut a.scenario, REMNANT, "sovereign_recall");
    assert!(!events.contains(&EventKind::CombatCardsDrawn {
        seat: REMNANT,
        count: 1
    }));
    assert!(active(&events, REMNANT, "sovereign_recall", false));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Пустой приговор»: противник сбрасывает случайную карту из руки; владыка — четыре
/// жетона атаки, если противник не отдаст свою открытую карту.
#[test]
fn hollow_verdict_discards_at_random_and_takes_a_played_card_as_payment() {
    let mut a = arena(&["hollow_verdict"], &["rust_tide", "wreckers_due"]);
    a.scenario.unit(REMNANT, "hollow_sovereign", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dddd");
    a.scenario.script_dice("o");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, CLANS, "wreckers_due");
    let events = play(&mut a.scenario, REMNANT, "hollow_verdict");
    assert!(events.contains(&EventKind::CombatCardDiscarded {
        seat: CLANS,
        card: card("rust_tide")
    }));
    let (_, owner, options) = ability(&a.scenario, CLANS);
    assert_eq!(owner, REMNANT);
    assert_eq!(options, [Command::AllowDiscard, Command::Done]);
    let events = kinds(&a.scenario.play(CLANS, Command::AllowDiscard));
    assert!(events.contains(&EventKind::CombatCardDiscarded {
        seat: CLANS,
        card: card("wreckers_due")
    }));
    assert_eq!(gained(&events, REMNANT), (0, 0));
}

/// Атакующий раскрывает карту первым: у защитника ещё нет открытой карты, расплатиться
/// нечем, и жетоны атаки приходят сразу.
#[test]
fn hollow_verdict_gives_offence_when_the_opponent_has_nothing_to_give() {
    let mut a = arena(&["hollow_verdict"], &["wreckers_due"]);
    let sovereign = a.scenario.unit(REMNANT, "hollow_sovereign", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oooo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("o");
    remnant_attacks(&mut a, &[sovereign]);
    play(&mut a.scenario, CLANS, "wreckers_due");
    let events = play(&mut a.scenario, REMNANT, "hollow_verdict");
    // Рука противника пуста: сбрасывать нечего.
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatCardDiscarded { .. }
    )));
    assert_eq!(gained(&events, REMNANT), (4, 0));
}

/// «Застывший миг»: кубик духа; можно дать дрогнуть своему отряду, и до конца раунда
/// исполнения урона не получает никто.
#[test]
fn still_moment_routs_own_unit_to_prevent_all_damage() {
    let mut a = arena(&["still_moment"], &[]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.unit(REMNANT, "lightbearer", a.urquen);
    let scrappers = a.scenario.units(CLANS, "scrapper", a.xerith, 2);
    a.scenario.script_dice("oooo");
    a.scenario.script_dice("oooo");
    clans_attack(&mut a, &scrappers);
    let events = play(&mut a.scenario, REMNANT, "still_moment");
    assert!(events.contains(&EventKind::DieGained {
        seat: REMNANT,
        face: Face::Morale,
        rolled: false
    }));
    let (_, _, options) = ability(&a.scenario, REMNANT);
    assert_eq!(options.last(), Some(&Command::Done));
    let rout = Command::RoutUnit { target: unit(husk) };
    assert!(options.contains(&rout));
    let events = kinds(&a.scenario.play(REMNANT, rout));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: REMNANT,
        target: unit(husk),
        area: a.urquen
    }));
    let first = first_round(&events);
    assert!(!has(&first, |e| matches!(
        e,
        EventKind::UnitDestroyed { .. }
    )));
}

#[test]
fn still_moment_declined_leaves_damage_in_place() {
    let mut a = arena(&["still_moment"], &[]);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    let scrappers = a.scenario.units(CLANS, "scrapper", a.xerith, 2);
    a.scenario.script_dice("oooo");
    a.scenario.script_dice("mm");
    clans_attack(&mut a, &scrappers);
    play(&mut a.scenario, REMNANT, "still_moment");
    let events = kinds(&a.scenario.play(REMNANT, Command::Done));
    assert!(events.contains(&EventKind::CardAbilityDeclined {
        seat: REMNANT,
        card: card("still_moment")
    }));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed { owner: REMNANT, .. }
    )));
}

fn first_round(events: &[EventKind]) -> Vec<EventKind> {
    events
        .iter()
        .take_while(|e| !matches!(e, EventKind::ExecutionRoundStarted { round: 2 }))
        .cloned()
        .collect()
}

/// «Бледный заслон»: кубик на выбор, до двух кубиков атаки в защиту; светоносцы — дух на
/// возвращение дрогнувшего в строй.
#[test]
fn pale_ward_shifts_offence_to_defence_and_rallies_for_morale() {
    let mut a = arena(&["pale_ward"], &[]);
    a.scenario.unit(REMNANT, "lightbearer", a.urquen);
    let routed = a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    a.scenario.rout(routed);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("dd");
    a.scenario.script_dice("oo");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, REMNANT, "pale_ward");
    assert_eq!(
        ability(&a.scenario, REMNANT).2,
        [alternative(0), alternative(1)]
    );
    a.scenario.play(REMNANT, alternative(1));
    let convert = Command::ConvertDie {
        from: Face::Offence,
    };
    assert_eq!(
        ability(&a.scenario, REMNANT).2,
        [convert.clone(), Command::Done]
    );
    a.scenario.play(REMNANT, convert.clone());
    a.scenario.play(REMNANT, convert);
    assert_eq!(dice(&a.scenario, REMNANT), (0, 2, 1));
    let rally = Command::RallyUnit {
        target: unit(routed),
    };
    assert_eq!(
        ability(&a.scenario, REMNANT).2,
        [rally.clone(), Command::Done]
    );
    let events = kinds(&a.scenario.play(REMNANT, rally));
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: REMNANT,
        target: unit(routed),
        area: a.urquen
    }));
}

#[test]
fn pale_ward_without_offence_or_routed_units_only_adds_a_die() {
    let mut a = arena(&["pale_ward"], &[]);
    a.scenario.unit(REMNANT, "lightbearer", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("dd");
    a.scenario.script_dice("dm");
    a.scenario.script_dice("d");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, REMNANT, "pale_ward");
    let events = kinds(&a.scenario.play(REMNANT, alternative(0)));
    assert!(events.contains(&EventKind::DieGained {
        seat: REMNANT,
        face: Face::Defence,
        rolled: true
    }));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Острая грань»: кубик на выбор, до двух кубиков защиты в атаку; светоносцы — у
/// противника дрогнет отряд, если он не отдаст кубик духа.
#[test]
fn keen_edge_lets_the_opponent_choose_between_morale_and_a_routed_unit() {
    let mut a = arena(&["keen_edge"], &[]);
    let bearer = a.scenario.unit(REMNANT, "lightbearer", a.xerith);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("dd");
    a.scenario.script_dice("md");
    a.scenario.script_dice("o");
    remnant_attacks(&mut a, &[bearer]);
    play(&mut a.scenario, REMNANT, "keen_edge");
    a.scenario.play(REMNANT, alternative(0));
    let convert = Command::ConvertDie {
        from: Face::Defence,
    };
    a.scenario.play(REMNANT, convert.clone());
    a.scenario.play(REMNANT, convert);
    assert_eq!(dice(&a.scenario, REMNANT), (3, 0, 0));
    let (_, owner, options) = ability(&a.scenario, CLANS);
    assert_eq!(owner, REMNANT);
    let rout = Command::RoutUnit {
        target: unit(scrapper),
    };
    assert_eq!(options, [spend(Face::Morale), rout.clone()]);
    let events = kinds(&a.scenario.play(CLANS, rout));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: CLANS,
        target: unit(scrapper),
        area: a.urquen
    }));
}

#[test]
fn keen_edge_routs_at_once_when_the_opponent_has_no_morale() {
    let mut a = arena(&["keen_edge"], &[]);
    let bearer = a.scenario.unit(REMNANT, "lightbearer", a.xerith);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    a.scenario.script_dice("o");
    remnant_attacks(&mut a, &[bearer]);
    play(&mut a.scenario, REMNANT, "keen_edge");
    let events = kinds(&a.scenario.play(REMNANT, alternative(0)));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: CLANS,
        target: unit(scrapper),
        area: a.urquen
    }));
}

/// «Зеркальный щит»: в защите противник теряет три жетона атаки; оболочки — дух на два
/// жетона атаки.
#[test]
fn mirror_guard_strips_offence_tokens_and_buys_offence_with_morale() {
    let mut a = arena(&["mirror_guard"], &[]);
    a.scenario.unit(REMNANT, "glass_husk", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("md");
    clans_attack(&mut a, &[scrapper]);
    side_mut(&mut a.scenario, Role::Attacker).tokens.offence = 4;
    let events = play(&mut a.scenario, REMNANT, "mirror_guard");
    assert!(events.contains(&EventKind::CombatTokensLost {
        seat: CLANS,
        face: Face::Offence,
        count: 3
    }));
    assert_eq!(tokens(&a.scenario, CLANS), (1, 0));
    assert_eq!(
        ability(&a.scenario, REMNANT).2,
        [Command::Execute, Command::Done]
    );
    let events = kinds(&a.scenario.play(REMNANT, Command::Execute));
    assert_eq!(gained(&events, REMNANT), (2, 0));
}

#[test]
fn mirror_guard_does_nothing_in_attack_without_morale() {
    let mut a = arena(&["mirror_guard"], &[]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    remnant_attacks(&mut a, &[husk]);
    side_mut(&mut a.scenario, Role::Defender).tokens.offence = 2;
    let events = play(&mut a.scenario, REMNANT, "mirror_guard");
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatTokensLost { .. }
    )));
    assert!(!asked_card_ability(&a.scenario));
}

/// «Слепящая вспышка»: в атаке противник не получает жетонов защиты до конца раунда;
/// оболочки — два жетона защиты.
#[test]
fn blinding_flare_forbids_enemy_defence_tokens_in_attack() {
    let mut a = arena(&["blinding_flare"], &["dirty_trick"]);
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    remnant_attacks(&mut a, &[husk]);
    play(&mut a.scenario, CLANS, "dirty_trick");
    let mut events = play(&mut a.scenario, REMNANT, "blinding_flare");
    while asked_card_ability(&a.scenario) {
        let request = a.scenario.pending().requests()[0].clone();
        events.extend(kinds(
            &a.scenario.play(request.seat, request.options[0].clone()),
        ));
    }
    assert_eq!(gained(&events, REMNANT), (0, 2));
    assert_eq!(gained(&events, CLANS), (1, 0));
}

#[test]
fn blinding_flare_forbids_nothing_in_defence() {
    let mut a = arena(&["blinding_flare"], &["dirty_trick"]);
    a.scenario.unit(REMNANT, "lightbearer", a.urquen);
    let scrapper = a.scenario.unit(CLANS, "scrapper", a.xerith);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("dd");
    clans_attack(&mut a, &[scrapper]);
    play(&mut a.scenario, CLANS, "dirty_trick");
    let mut events = play(&mut a.scenario, REMNANT, "blinding_flare");
    while asked_card_ability(&a.scenario) {
        let request = a.scenario.pending().requests()[0].clone();
        events.extend(kinds(
            &a.scenario.play(request.seat, request.options[0].clone()),
        ));
    }
    assert_eq!(gained(&events, REMNANT), (0, 0));
    assert_eq!(gained(&events, CLANS), (1, 1));
}

/// Пустота у Тессина и соседняя с ней пустота через границу систем.
pub(super) fn voids(scenario: &Scenario, thessin: AreaId) -> (AreaId, AreaId) {
    let board = &scenario.state().board;
    let near = board
        .links(thessin)
        .iter()
        .map(|link| link.to)
        .find(|&area| board.area(area).is_void())
        .expect("void beside the world");
    let across = board
        .links(near)
        .iter()
        .find(|link| link.border.is_some() && board.area(link.to).is_void())
        .expect("void across the border")
        .to;
    (near, across)
}

// ------------------------------------------------------------------ улучшения приказов

use super::order_upgrades::{give_upgrade, is_used, skip, upgrade_request, used};
use crate::decision::DecisionKind;
use crate::orders::OrderKind;
use crate::pieces::StructureKind;

/// Орбитальный удар: корабль `ship` игрока `seat` в пустоте у Тессина, на Тессине отряды
/// противника. Наступление раскрыто и исполнено, движение пропущено: ждём выбора удара.
pub(super) struct Strike {
    pub scenario: Scenario,
    pub void: AreaId,
    pub thessin: AreaId,
    pub ship: UnitId,
    pub targets: Vec<UnitId>,
}

pub(super) fn strike_field(seat: Seat, upgrade: &str, ship: &str, targets: &[&str]) -> Strike {
    let Arena {
        mut scenario,
        thessin,
        ..
    } = arena(&[], &[]);
    give_upgrade(&mut scenario, seat, upgrade);
    let other = if seat == REMNANT { CLANS } else { REMNANT };
    let (void, _) = voids(&scenario, thessin);
    let ship = scenario.unit(seat, ship, void);
    let targets = targets
        .iter()
        .map(|kind| scenario.unit(other, kind, thessin))
        .collect();
    let system = scenario.state().board.area(thessin).system;
    scenario.reveal(seat, system, OrderKind::Advance);
    scenario.play(seat, Command::Execute);
    skip(&mut scenario, seat, |k| {
        matches!(
            k,
            DecisionKind::MoveShips { .. } | DecisionKind::MoveGroundUnits { .. }
        )
    });
    Strike {
        scenario,
        void,
        thessin,
        ship,
        targets,
    }
}

impl Strike {
    pub(super) fn strike(&mut self, seat: Seat) -> Vec<EventKind> {
        let command = Command::OrbitalStrike {
            from: self.void,
            target: self.thessin,
        };
        kinds(&self.scenario.play(seat, command))
    }
}

/// «Скрытый уход»: после удара два кубика защиты уводят корабли в пустоту соседней
/// системы.
#[test]
fn veiled_withdrawal_moves_ships_away_for_two_defence_dice() {
    let mut s = strike_field(REMNANT, "veiled_withdrawal", "shard_skiff", &["scrapper"]);
    s.scenario.script_dice("ddo");
    s.strike(REMNANT);
    let (_, options) = upgrade_request(&s.scenario, REMNANT).expect("withdrawal offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&s.scenario.play(REMNANT, Command::Execute));
    assert!(events.contains(&EventKind::DiceLost {
        seat: REMNANT,
        face: Face::Defence,
        count: 2,
        spent: true
    }));
    // Первый корабль уводится обязательно: кубики уже потрачены.
    let (_, options) = upgrade_request(&s.scenario, REMNANT).expect("where to go");
    assert!(!options.contains(&Command::Done));
    let Command::MoveUnit { unit, to } = options[0].clone() else {
        panic!("a ship move: {options:?}");
    };
    assert_eq!(unit, s.ship);
    let events = kinds(&s.scenario.play(REMNANT, options[0].clone()));
    assert!(events.contains(&EventKind::UnitMoved {
        unit: s.ship,
        from: s.void,
        to
    }));
    assert!(is_used(&s.scenario, REMNANT, "veiled_withdrawal"));
}

#[test]
fn veiled_withdrawal_needs_two_defence_dice() {
    let mut s = strike_field(REMNANT, "veiled_withdrawal", "shard_skiff", &["scrapper"]);
    s.scenario.script_dice("dmo");
    let events = s.strike(REMNANT);
    assert!(upgrade_request(&s.scenario, REMNANT).is_none());
    assert!(!used(&events, REMNANT, "veiled_withdrawal"));
}

/// «Наведённое копьё»: кубик духа выбирает отряд, который получит урон удара первым.
#[test]
fn guided_lance_aims_the_strike_at_a_chosen_unit() {
    let mut s = strike_field(
        REMNANT,
        "guided_lance",
        "shard_skiff",
        &["scrapper", "welder"],
    );
    let (scrapper, welder) = (s.targets[0], s.targets[1]);
    s.scenario.script_dice("oom");
    s.strike(REMNANT);
    let (_, options) = upgrade_request(&s.scenario, REMNANT).expect("aim offered");
    let aim = Command::TargetEnemy {
        target: unit(welder),
    };
    assert_eq!(
        options,
        [
            Command::TargetEnemy {
                target: unit(scrapper)
            },
            aim.clone(),
            Command::Done
        ]
    );
    let events = kinds(&s.scenario.play(REMNANT, aim));
    assert!(events.contains(&EventKind::StrikeAimed {
        seat: REMNANT,
        unit: welder
    }));
    // Сварщик выдержал два урона, и на этом распределение кончилось.
    assert!(s.scenario.state().pieces().unit(scrapper).is_some());
    assert!(s.scenario.state().pieces().unit(welder).is_some());
}

#[test]
fn guided_lance_needs_a_morale_die() {
    let mut s = strike_field(REMNANT, "guided_lance", "shard_skiff", &["scrapper"]);
    let scrapper = s.targets[0];
    s.scenario.script_dice("ooo");
    s.strike(REMNANT);
    assert!(upgrade_request(&s.scenario, REMNANT).is_none());
    assert!(s.scenario.state().pieces().unit(scrapper).is_none());
}

/// «Послесвечение»: после боя наступления корабли ещё могут нанести орбитальный удар.
fn afterglow(with_target: bool) -> Arena {
    let mut a = arena(&[], &[]);
    give_upgrade(&mut a.scenario, REMNANT, "afterglow_strike");
    let (void, _) = voids(&a.scenario, a.thessin);
    a.scenario.unit(REMNANT, "shard_skiff", void);
    if with_target {
        a.scenario.unit(CLANS, "scrapper", a.thessin);
    }
    let husk = a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    a.scenario.unit(CLANS, "scrapper", a.urquen);
    a.scenario.script_dice("oo");
    a.scenario.script_dice("mm");
    let urquen = a.urquen;
    a.scenario.advance(REMNANT, urquen, &[husk]);
    a
}

#[test]
fn afterglow_strike_allows_a_strike_after_the_combat() {
    let mut a = afterglow(true);
    let (_, options) = upgrade_request(&a.scenario, REMNANT).expect("afterglow offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&a.scenario.play(REMNANT, Command::Execute));
    assert!(used(&events, REMNANT, "afterglow_strike"));
    assert!(
        a.scenario
            .awaits(REMNANT, |k| matches!(k, DecisionKind::OrbitalStrike { .. }))
    );
}

#[test]
fn afterglow_strike_is_not_offered_without_a_target() {
    let a = afterglow(false);
    assert!(upgrade_request(&a.scenario, REMNANT).is_none());
    assert!(
        !a.scenario
            .awaits(REMNANT, |k| matches!(k, DecisionKind::OrbitalStrike { .. }))
    );
}

/// «Дальний совет»: стратегия в системе без своих фигур всё равно открывает лавку.
#[test]
fn distant_counsel_opens_the_shop_where_the_faction_is_absent() {
    let mut a = arena(&[], &[]);
    give_upgrade(&mut a.scenario, REMNANT, "distant_counsel");
    a.scenario.unit(REMNANT, "glass_husk", a.xerith);
    let system = a.scenario.state().board.area(a.urquen).system;
    a.scenario.reveal(REMNANT, system, OrderKind::Strategize);
    let (_, options) = upgrade_request(&a.scenario, REMNANT).expect("counsel offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&a.scenario.play(REMNANT, Command::Execute));
    assert!(used(&events, REMNANT, "distant_counsel"));
    assert!(
        a.scenario
            .awaits(REMNANT, |k| matches!(k, DecisionKind::BuyUpgrades { .. }))
    );
}

#[test]
fn distant_counsel_is_not_needed_where_the_faction_is_present() {
    let mut a = arena(&[], &[]);
    give_upgrade(&mut a.scenario, REMNANT, "distant_counsel");
    a.scenario.unit(REMNANT, "glass_husk", a.zhaleth);
    let system = a.scenario.state().board.area(a.urquen).system;
    a.scenario.reveal(REMNANT, system, OrderKind::Strategize);
    assert!(upgrade_request(&a.scenario, REMNANT).is_none());
    assert!(
        a.scenario
            .awaits(REMNANT, |k| matches!(k, DecisionKind::BuyUpgrades { .. }))
    );
}

/// «Двойной фундамент»: на мире с одной своей постройкой можно поставить вторую.
fn twin(structures: usize) -> Arena {
    let mut a = arena(&[], &[]);
    give_upgrade(&mut a.scenario, REMNANT, "twin_foundations");
    a.scenario.unit(REMNANT, "glass_husk", a.thessin);
    if structures > 0 {
        a.scenario
            .structure(REMNANT, StructureKind::Factory, a.thessin);
    }
    a.scenario.set_materiel(REMNANT, 10);
    let system = a.scenario.state().board.area(a.thessin).system;
    a.scenario.reveal(REMNANT, system, OrderKind::Deploy);
    a.scenario.play(REMNANT, Command::Execute);
    a
}

#[test]
fn twin_foundations_allows_a_second_structure_on_a_world() {
    let mut a = twin(1);
    let (_, options) = upgrade_request(&a.scenario, REMNANT).expect("twin offered");
    assert_eq!(options, [Command::Execute, Command::Done]);
    a.scenario.play(REMNANT, Command::Execute);
    skip(&mut a.scenario, REMNANT, |k| {
        matches!(k, DecisionKind::DeployUnits { .. })
    });
    let thessin = a.thessin;
    assert!(a.scenario.options(REMNANT).iter().any(|o| matches!(
        o,
        Command::BuyStructure { area, .. } if *area == thessin
    )));
}

#[test]
fn twin_foundations_is_not_offered_without_a_built_world() {
    let mut a = twin(0);
    assert!(upgrade_request(&a.scenario, REMNANT).is_none());
    skip(&mut a.scenario, REMNANT, |k| {
        matches!(k, DecisionKind::DeployUnits { .. })
    });
    // Без постройки мир и так свободен: одна постройка без улучшения.
    let thessin = a.thessin;
    assert!(a.scenario.options(REMNANT).iter().any(|o| matches!(
        o,
        Command::BuyStructure { area, .. } if *area == thessin
    )));
}
