//! Боевые карты: колода и рука, тайна выбора и по тесту на каждую из десяти базовых карт,
//! в типичной и в граничной ситуации.
//!
//! Позиции собираются на пустом поле. Стражи держат Оссэлун (домашняя система,
//! северо-восток), Хор — Иоскару (n01, северо-запад): это соседние миры через границу
//! систем. Тот, кто наступает, входит с одного мира на другой. Колоды складываются
//! под тест; колода из одной карты даёт руку из одной карты, и следующие раунды идут без
//! карт.

use crate::board::AreaId;
use crate::combat::{CombatCardId, Combatant};
use crate::decision::{Command, DecisionKind};
use crate::dice::Face;
use crate::economy::AssetKind;
use crate::engine::Game;
use crate::event::{DestroyCause, Event, EventKind, PlacementSource, Visibility};
use crate::player::Seat;
use crate::state::GameState;
use crate::testkit::{CHOIR, Scenario, WARDENS, content, kinds};

pub(super) struct Field {
    pub scenario: Scenario,
    pub osselun: AreaId,
    pub ioskara: AreaId,
    pub jurmund: AreaId,
}

/// Пустое поле с колодами, сложенными под тест (последняя карта сверху).
pub(super) fn field(wardens: &[&str], choir: &[&str]) -> Field {
    let mut scenario = Scenario::empty();
    scenario.combat_deck(WARDENS, wardens);
    scenario.combat_deck(CHOIR, choir);
    Field {
        osselun: scenario.world("osselun"),
        ioskara: scenario.world("ioskara"),
        jurmund: scenario.world("jurmund"),
        scenario,
    }
}

pub(super) fn card(id: &str) -> CombatCardId {
    CombatCardId(id.into())
}

pub(super) fn play(scenario: &mut Scenario, seat: Seat, id: &str) -> Vec<EventKind> {
    kinds(&scenario.play(seat, Command::PlayCombatCard { card: card(id) }))
}

/// Запрос способности карты к игроку: чья карта и варианты ответа.
pub(super) fn ability(scenario: &Scenario, seat: Seat) -> (CombatCardId, Seat, Vec<Command>) {
    let request = scenario.request(seat);
    match request.kind {
        DecisionKind::CardAbility { card, owner, .. } => (card, owner, request.options),
        other => panic!("{seat:?} is asked {other:?}, not a card ability"),
    }
}

pub(super) fn asked_card_ability(scenario: &Scenario) -> bool {
    scenario
        .pending()
        .requests()
        .iter()
        .any(|r| matches!(r.kind, DecisionKind::CardAbility { .. }))
}

pub(super) fn has(events: &[EventKind], test: impl Fn(&EventKind) -> bool) -> bool {
    events.iter().any(test)
}

pub(super) fn unit(unit: crate::pieces::UnitId) -> Combatant {
    Combatant::Unit { unit }
}

pub(super) fn tokens(scenario: &Scenario, seat: Seat) -> (u8, u8) {
    let combat = scenario.state().combat().expect("combat is under way");
    let side = combat.side(combat.role_of(seat).unwrap());
    (side.tokens.offence, side.tokens.defence)
}

/// Сколько жетонов атаки и защиты игрок получил по событиям.
pub(super) fn gained(events: &[EventKind], seat: Seat) -> (usize, usize) {
    let count = |face: Face| {
        events
            .iter()
            .filter(|e| matches!(e, EventKind::CombatTokenGained { seat: s, face: f, .. } if *s == seat && *f == face))
            .count()
    };
    (count(Face::Offence), count(Face::Defence))
}

// ------------------------------------------------------------------ колода и рука

#[test]
fn each_side_draws_five_cards_and_everything_returns_to_the_deck_after_combat() {
    let mut scenario = Scenario::duel();
    let osselun = scenario.world("osselun");
    let ioskara = scenario.world("ioskara");
    let watcher = scenario
        .state()
        .pieces()
        .units_in(osselun)
        .find(|u| u.kind == "watcher")
        .unwrap()
        .id;
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("d");
    let events = scenario.advance(WARDENS, ioskara, &[watcher]);
    let conserved = |scenario: &Scenario, seat: Seat| {
        let state = scenario.state();
        state.player(seat).combat_deck_size()
            + state
                .combat()
                .map_or(0, |combat| combat.cards_of(seat).len())
    };
    assert_eq!(
        (conserved(&scenario, WARDENS), conserved(&scenario, CHOIR)),
        (10, 10)
    );
    for seat in [WARDENS, CHOIR] {
        let other = Seat(1 - seat.0);
        assert!(events.contains(&Event {
            visibility: Visibility::Public,
            kind: EventKind::CombatCardsDrawn { seat, count: 5 },
        }));
        let own = crate::event::visible_to(&events, seat);
        let drawn = own
            .iter()
            .find_map(|e| match &e.kind {
                EventKind::OwnCombatCardsDrawn { cards } => Some(cards.clone()),
                _ => None,
            })
            .expect("own cards are shown to the owner");
        let view = scenario.game.view(seat);
        let combat = view.combat.as_ref().unwrap();
        let mine = if seat == WARDENS {
            &combat.attacker
        } else {
            &combat.defender
        };
        assert_eq!(mine.hand.as_ref(), Some(&drawn));
        assert_eq!(view.players[seat.index()].combat_deck_size, 5);
        // Чужие карты не видны ни в событиях, ни в виде партии, ни в запросе.
        let theirs = if seat == WARDENS {
            &combat.defender
        } else {
            &combat.attacker
        };
        assert_eq!((theirs.hand.as_ref(), theirs.hand_size), (None, 5));
        assert!(
            crate::event::visible_to(&events, other)
                .iter()
                .filter(|e| matches!(e.kind, EventKind::OwnCombatCardsDrawn { .. }))
                .count()
                == 1
        );
        assert_eq!(scenario.game.view(other).waiting_for.len(), 2);
        let request = scenario.request(seat);
        assert!(matches!(
            request.kind,
            DecisionKind::ChooseCombatCard { round: 1, .. }
        ));
        assert!(request.options.iter().all(|c| match c {
            Command::PlayCombatCard { card } => drawn.contains(card),
            _ => false,
        }));
    }
    // Доиграть бой первыми вариантами; после уборки все десять карт снова в колоде.
    let mut events = Vec::new();
    while scenario.state().combat().is_some() {
        let request = scenario.pending().requests()[0].clone();
        let command = if request.options.contains(&Command::Done) {
            Command::Done
        } else {
            request.options[0].clone()
        };
        events.extend(kinds(&scenario.play(request.seat, command)));
        assert_eq!(
            (conserved(&scenario, WARDENS), conserved(&scenario, CHOIR)),
            (10, 10)
        );
    }
    for seat in [WARDENS, CHOIR] {
        assert_eq!(scenario.state().player(seat).combat_deck_size(), 10);
        assert!(events.contains(&EventKind::CombatDeckShuffled { seat }));
    }
}

#[test]
fn a_saved_card_question_resumes_identically() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["enamel_bulwark"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("om");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[guard]);
    play(&mut scenario, WARDENS, "enamel_bulwark");
    assert!(asked_card_ability(&scenario));
    let json = serde_json::to_string(scenario.state()).unwrap();
    let restored: GameState = serde_json::from_str(&json).unwrap();
    let mut copy = Game::resume(content(), restored);
    assert_eq!(copy.pending(), scenario.pending());
    let command = Command::ConvertDie {
        from: Face::Offence,
    };
    let original = scenario.play(WARDENS, command.clone());
    let resumed = copy.apply(WARDENS, command).unwrap();
    assert_eq!(original, resumed);
}

// ------------------------------------------------------------------ Конклав Стражей

/// «Неугасимый фонарь»: кубик с броском; отряд — вернуть в строй или кубик духа.
#[test]
fn undying_lantern_rallies_a_routed_defender_or_gives_a_morale_die() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["undying_lantern"], &[]);
    scenario.unit(WARDENS, "watcher", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d" /* Хор */);
    scenario.script_dice("d" /* Стражи */);
    scenario.script_dice("m" /* кубик карты */);
    scenario.advance(CHOIR, osselun, &[novice]);
    // Карта есть только у Стражей: спрашивают только их.
    assert_eq!(scenario.pending().requests().len(), 1);
    let events = play(&mut scenario, WARDENS, "undying_lantern");
    assert!(events.contains(&EventKind::DieGained {
        seat: WARDENS,
        face: Face::Morale,
        rolled: true
    }));
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: WARDENS,
        card: card("undying_lantern"),
        active: true
    }));
    let (asked, owner, options) = ability(&scenario, WARDENS);
    assert_eq!((asked, owner), (card("undying_lantern"), WARDENS));
    assert_eq!(
        options,
        [
            Command::ChooseAlternative { index: 0 },
            Command::ChooseAlternative { index: 1 }
        ]
    );
    let events = kinds(&scenario.play(WARDENS, Command::ChooseAlternative { index: 0 }));
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: WARDENS,
        target: unit(routed),
        area: osselun
    }));
    let played = &scenario.state().combat().map(|c| c.defender.played.clone());
    if let Some(played) = played {
        assert_eq!(played[0].icons.morale, 1);
    }
}

#[test]
fn undying_lantern_does_nothing_and_asks_nothing_at_eight_dice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["undying_lantern"], &[]);
    let attackers = [
        scenario.unit(WARDENS, "siege_ark", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "watcher", osselun),
    ];
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("dddddddd");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &attackers);
    let events = play(&mut scenario, WARDENS, "undying_lantern");
    // Кубиков восемь, дрогнувших нет: ни кубика, ни вопроса, хотя способность отряда действует.
    assert!(!has(&events, |e| matches!(e, EventKind::DieGained { .. })));
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: WARDENS,
        card: card("undying_lantern"),
        active: true
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Эмалевый заслон»: два жетона защиты; отряд — перевернуть до двух кубиков на защиту.
#[test]
fn enamel_bulwark_gives_defence_tokens_and_flips_up_to_two_dice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["enamel_bulwark"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("om");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[guard]);
    let events = play(&mut scenario, WARDENS, "enamel_bulwark");
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(
                e,
                EventKind::CombatTokenGained {
                    face: Face::Defence,
                    ..
                }
            ))
            .count(),
        2
    );
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(
        options,
        [
            Command::ConvertDie {
                from: Face::Offence
            },
            Command::ConvertDie { from: Face::Morale },
            Command::Done
        ]
    );
    scenario.play(
        WARDENS,
        Command::ConvertDie {
            from: Face::Offence,
        },
    );
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(
        options,
        [Command::ConvertDie { from: Face::Morale }, Command::Done]
    );
    let events = kinds(&scenario.play(WARDENS, Command::ConvertDie { from: Face::Morale }));
    // Два кубика защиты, два жетона и значок карты против одной атаки.
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: WARDENS,
        offence: 1,
        defence: 5,
        damage: 0
    }));
}

#[test]
fn enamel_bulwark_counts_a_bastion_as_requisite_and_skips_flipping_pure_defence() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["enamel_bulwark"], &[]);
    scenario.structure(WARDENS, crate::pieces::StructureKind::Bastion, osselun);
    scenario.unit(WARDENS, "watcher", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("ddd");
    scenario.advance(CHOIR, osselun, &[novice]);
    let events = play(&mut scenario, WARDENS, "enamel_bulwark");
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: WARDENS,
        card: card("enamel_bulwark"),
        active: true
    }));
    assert!(!asked_card_ability(&scenario));

    // Без латников, фрегата и бастиона способность отряда не действует.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["enamel_bulwark"], &[]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, WARDENS, "enamel_bulwark");
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: WARDENS,
        card: card("enamel_bulwark"),
        active: false
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Слепящий луч»: противник перебрасывает кубик защиты, затем можно перебросить свой;
/// отряд — противник теряет кубик защиты или два жетона защиты по выбору владельца.
#[test]
fn blinding_beam_rerolls_defence_and_strips_a_defence_die() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["blinding_beam"], &[]);
    let guard = scenario.unit(WARDENS, "plated_guard", osselun);
    scenario.units(CHOIR, "novice", ioskara, 2);
    scenario.script_dice("dd");
    scenario.script_dice("dd");
    scenario.script_dice("o" /* переброс противника */);
    scenario.script_dice("o" /* свой переброс */);
    scenario.advance(WARDENS, ioskara, &[guard]);
    let events = play(&mut scenario, WARDENS, "blinding_beam");
    assert!(events.contains(&EventKind::DieRerolled {
        seat: CHOIR,
        from: Face::Defence,
        to: Face::Offence
    }));
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(WARDENS, Command::Execute));
    assert!(events.contains(&EventKind::DieRerolled {
        seat: WARDENS,
        from: Face::Defence,
        to: Face::Offence
    }));
    // Жетонов у Хора нет: остаётся только потеря кубика, и выбирать не из чего.
    assert!(events.contains(&EventKind::DiceLost {
        seat: CHOIR,
        face: Face::Defence,
        count: 1,
        spent: false
    }));
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: CHOIR,
        offence: 2,
        defence: 0,
        damage: 2
    }));
}

#[test]
fn blinding_beam_lets_the_owner_pick_dice_or_tokens_and_skips_what_is_missing() {
    // Стражи защищаются: Хор успел взять два жетона защиты своей картой.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["blinding_beam"], &["call_to_the_choir"]);
    scenario.unit(WARDENS, "plated_guard", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d" /* Хор */);
    scenario.script_dice("oo" /* Стражи */);
    scenario.script_dice("d" /* переброс кубика Хора */);
    scenario.advance(CHOIR, osselun, &[novice]);
    play(&mut scenario, CHOIR, "call_to_the_choir");
    play(&mut scenario, WARDENS, "blinding_beam");
    // Общая способность Хора: Стражи не приводят отряд в дрожь, Хор не ставит отряд.
    scenario.play(WARDENS, Command::Done);
    scenario.play(CHOIR, Command::Done);
    scenario.play(CHOIR, Command::ChooseAlternative { index: 1 });
    assert_eq!(tokens(&scenario, CHOIR), (0, 2));
    // Своих кубиков защиты у Стражей нет: свой переброс не предлагается.
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(
        options,
        [
            Command::ChooseAlternative { index: 0 },
            Command::ChooseAlternative { index: 1 }
        ]
    );
    let events = kinds(&scenario.play(WARDENS, Command::ChooseAlternative { index: 1 }));
    assert!(events.contains(&EventKind::CombatTokensLost {
        seat: CHOIR,
        face: Face::Defence,
        count: 2
    }));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::DiceLost { seat: CHOIR, .. }
    )));
}

/// «Тихий капкан»: два жетона атаки; отряд — до конца раунда дрогнувший отряд противника
/// уничтожается, если тот не потратит кубик духа.
#[test]
fn silent_snare_destroys_a_routed_enemy_unless_a_morale_die_is_spent() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["silent_snare"], &[]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    let novices = scenario.units(CHOIR, "novice", ioskara, 2);
    scenario.script_dice("d");
    scenario.script_dice("mm");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    // Значок карты и два жетона атаки: 3 урона Хору при двух послушниках со здоровьем 2.
    let events = play(&mut scenario, WARDENS, "silent_snare");
    assert!(events.contains(&EventKind::DamageAssessed {
        seat: CHOIR,
        offence: 3,
        defence: 0,
        damage: 3
    }));
    // Первый послушник уничтожен, на второго урона не хватило: он дрогнул, и сработал
    // капкан.
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitRouted { owner: CHOIR, .. }
    )));
    let (asked, owner, options) = ability(&scenario, CHOIR);
    assert_eq!((asked, owner), (card("silent_snare"), WARDENS));
    assert_eq!(
        options,
        [Command::SpendDie { face: Face::Morale }, Command::Done]
    );
    let events = kinds(&scenario.play(CHOIR, Command::Done));
    let destroyed = events.iter().find_map(|e| match e {
        EventKind::UnitDestroyed {
            unit,
            cause: DestroyCause::CombatCard,
            ..
        } => Some(*unit),
        _ => None,
    });
    assert!(destroyed.is_some_and(|u| novices.contains(&u)));
}

#[test]
fn silent_snare_is_paid_off_with_a_morale_die_and_ends_with_the_round() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["silent_snare"], &[]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.units(CHOIR, "novice", ioskara, 2);
    scenario.script_dice("d");
    scenario.script_dice("mm");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    play(&mut scenario, WARDENS, "silent_snare");
    let events = kinds(&scenario.play(CHOIR, Command::SpendDie { face: Face::Morale }));
    assert!(events.contains(&EventKind::DiceLost {
        seat: CHOIR,
        face: Face::Morale,
        count: 1,
        spent: true
    }));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed {
            cause: DestroyCause::CombatCard,
            ..
        }
    )));
    assert!(events.contains(&EventKind::ExecutionRoundEnded { round: 1 }));
    // Раунд исполнения кончился: капкан снят.
    assert!(scenario.state().triggers.iter().next().is_none());

    // Без кубика духа платить нечем: отряд уничтожается без вопроса.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["silent_snare"], &[]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.units(CHOIR, "novice", ioskara, 2);
    scenario.script_dice("d");
    scenario.script_dice("oo");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, WARDENS, "silent_snare");
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitDestroyed {
            owner: CHOIR,
            cause: DestroyCause::CombatCard,
            ..
        }
    )));
    assert!(!asked_card_ability(&scenario));
}

/// «Дальний дозор»: атакующий подсматривает карту противника; два жетона атаки или
/// защиты; отряд — потратить кубик духа и отступить одним отрядом.
#[test]
fn far_watch_peeks_at_the_hidden_card_and_retreats_a_watcher() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["far_watch"], &["throng_masks"]);
    let watchers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "watcher", osselun),
    ];
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("mo");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &watchers);
    play(&mut scenario, CHOIR, "throng_masks");
    let events = scenario.play(
        WARDENS,
        Command::PlayCombatCard {
            card: card("far_watch"),
        },
    );
    let seen = EventKind::FaceDownCardSeen {
        seat: CHOIR,
        card: card("throng_masks"),
    };
    assert!(events.contains(&Event {
        visibility: Visibility::Private(WARDENS),
        kind: seen.clone(),
    }));
    assert!(
        !crate::event::visible_to(&events, CHOIR)
            .iter()
            .any(|e| e.kind == seen)
    );
    // Пока Стражи выбирают жетоны, они видят карту Хора, а Хор и зритель — нет.
    let seen_by = |seat: Seat| scenario.game.view(seat).combat.unwrap().defender.seen_card;
    assert_eq!(seen_by(WARDENS), Some(card("throng_masks")));
    assert_eq!(seen_by(CHOIR), None);
    assert_eq!(seen_by(Seat(2)), None);
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(
        options,
        [
            Command::ChooseAlternative { index: 0 },
            Command::ChooseAlternative { index: 1 }
        ]
    );
    scenario.play(WARDENS, Command::ChooseAlternative { index: 0 });
    assert_eq!(tokens(&scenario, WARDENS), (2, 0));
    // Два одинаковых дозорных: один вариант отступления и отказ.
    let (_, _, options) = ability(&scenario, WARDENS);
    assert_eq!(
        options,
        [Command::RetreatUnit { unit: watchers[0] }, Command::Done]
    );
    let events = kinds(&scenario.play(WARDENS, Command::RetreatUnit { unit: watchers[0] }));
    assert!(events.contains(&EventKind::DiceLost {
        seat: WARDENS,
        face: Face::Morale,
        count: 1,
        spent: true
    }));
    // Атакующий отступает туда, откуда пришёл, и уходит дрогнувшим.
    assert!(events.contains(&EventKind::UnitsRetreated {
        seat: WARDENS,
        units: vec![watchers[0]],
        from: ioskara,
        to: osselun
    }));
    let retreated = scenario.state().pieces().unit(watchers[0]).unwrap();
    assert_eq!((retreated.area, retreated.routed), (osselun, true));
}

#[test]
fn far_watch_does_not_peek_for_a_defender_and_needs_a_morale_die_to_retreat() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&["far_watch"], &["throng_masks"]);
    scenario.unit(WARDENS, "watcher", osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("d");
    scenario.script_dice("o" /* кубик карты Хора */);
    scenario.advance(CHOIR, osselun, &[novice]);
    play(&mut scenario, CHOIR, "throng_masks");
    let events = scenario.play(
        WARDENS,
        Command::PlayCombatCard {
            card: card("far_watch"),
        },
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e.kind, EventKind::FaceDownCardSeen { .. }))
    );
    let events = kinds(&scenario.play(WARDENS, Command::ChooseAlternative { index: 1 }));
    assert_eq!(gained(&events, WARDENS), (0, 2));
    // Кубика духа нет: об отступлении не спрашивают, бой идёт дальше без вопросов.
    assert!(!asked_card_ability(&scenario));
}

// ------------------------------------------------------------------ Багровый Хор

/// «Зов в хор»: противник приводит отряд в дрожь ради кубика, иначе Хор ставит отряд
/// в область боя; отряд — два жетона атаки или защиты.
#[test]
fn call_to_the_choir_places_a_novice_into_the_fight_when_the_opponent_refuses() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["call_to_the_choir"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("ddd");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "call_to_the_choir");
    let (asked, owner, options) = ability(&scenario, WARDENS);
    assert_eq!((asked, owner), (card("call_to_the_choir"), CHOIR));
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
    // Бой на мире: корвет сюда не встанет, только послушники.
    let (_, _, options) = ability(&scenario, CHOIR);
    let place = Command::PlaceUnits {
        unit: "novice".into(),
        area: ioskara,
        count: 1,
    };
    assert_eq!(options, [place.clone(), Command::Done]);
    let events = kinds(&scenario.play(CHOIR, place));
    assert!(has(&events, |e| matches!(
        e,
        EventKind::UnitPlaced {
            seat: CHOIR,
            area,
            source: PlacementSource::CombatCard(_),
            ..
        } if *area == ioskara
    )));
    assert_eq!(scenario.state().pieces().unit_count(CHOIR, ioskara), 2);
    let events = kinds(&scenario.play(CHOIR, Command::ChooseAlternative { index: 0 }));
    assert_eq!(gained(&events, CHOIR), (2, 0));
}

#[test]
fn call_to_the_choir_rewards_the_routing_opponent_and_skips_an_opponent_who_cannot_pay() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["call_to_the_choir"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("ddd");
    scenario.script_dice("d");
    scenario.script_dice("o" /* кубик за дрожь */);
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "call_to_the_choir");
    let events = kinds(&scenario.play(
        WARDENS,
        Command::RoutUnit {
            target: unit(attackers[1]),
        },
    ));
    assert!(events.contains(&EventKind::DieGained {
        seat: WARDENS,
        face: Face::Offence,
        rolled: true
    }));
    assert!(scenario.state().pieces().unit(attackers[1]).unwrap().routed);
    assert!(!has(&events, |e| matches!(e, EventKind::UnitPlaced { .. })));

    // У защитника только дрогнувший отряд и бастион: платить нечем, Хор сразу ставит отряд.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["call_to_the_choir"]);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    scenario.structure(WARDENS, crate::pieces::StructureKind::Bastion, osselun);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("dd");
    scenario.advance(CHOIR, osselun, &[novice]);
    play(&mut scenario, CHOIR, "call_to_the_choir");
    let (_, owner, options) = ability(&scenario, CHOIR);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            Command::PlaceUnits {
                unit: "novice".into(),
                area: osselun,
                count: 1
            },
            Command::Done
        ]
    );
    // Отказ Хора от постановки не возвращает вопрос: дальше способность отряда.
    let events = kinds(&scenario.play(CHOIR, Command::Done));
    assert!(events.contains(&EventKind::CardAbilityDeclined {
        seat: CHOIR,
        card: card("call_to_the_choir")
    }));
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(
        options,
        [
            Command::ChooseAlternative { index: 0 },
            Command::ChooseAlternative { index: 1 }
        ]
    );
}

/// «Режущая нота»: потратить кубик атаки ради трёх жетонов атаки; отряд — противник
/// приводит отряд в дрожь или тратит кубик защиты.
#[test]
fn cutting_note_trades_a_die_for_tokens_and_the_opponent_spends_defence_to_avoid_a_rout() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["cutting_note"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("dod");
    scenario.script_dice("ooo");
    scenario.advance(WARDENS, ioskara, &attackers);
    play(&mut scenario, CHOIR, "cutting_note");
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(options, [Command::Execute, Command::Done]);
    let events = kinds(&scenario.play(CHOIR, Command::Execute));
    assert!(events.contains(&EventKind::DiceLost {
        seat: CHOIR,
        face: Face::Offence,
        count: 1,
        spent: true
    }));
    assert_eq!(tokens(&scenario, CHOIR), (3, 0));
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            Command::SpendDie {
                face: Face::Defence
            },
            Command::RoutUnit {
                target: unit(attackers[0])
            },
            Command::RoutUnit {
                target: unit(attackers[1])
            },
        ]
    );
    let events = kinds(&scenario.play(
        WARDENS,
        Command::SpendDie {
            face: Face::Defence,
        },
    ));
    assert!(events.contains(&EventKind::DiceLost {
        seat: WARDENS,
        face: Face::Defence,
        count: 1,
        spent: true
    }));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::UnitRouted { owner: WARDENS, .. }
    )));
}

#[test]
fn cutting_note_forces_a_rout_without_defence_dice_and_asks_nothing_with_one_unit() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["cutting_note"]);
    let attackers = [
        scenario.unit(WARDENS, "watcher", osselun),
        scenario.unit(WARDENS, "plated_guard", osselun),
    ];
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("ooo");
    scenario.script_dice("ddd");
    scenario.advance(WARDENS, ioskara, &attackers);
    // Кубиков атаки у Хора нет: тратить нечего, вопроса нет.
    play(&mut scenario, CHOIR, "cutting_note");
    let (_, _, options) = ability(&scenario, WARDENS);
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
    scenario.play(
        WARDENS,
        Command::RoutUnit {
            target: unit(attackers[1]),
        },
    );
    assert!(scenario.state().pieces().unit(attackers[1]).unwrap().routed);

    // Один отряд и ни одного кубика защиты: дрожь без вопроса.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["cutting_note"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "blade_cantor", ioskara);
    scenario.script_dice("m");
    scenario.script_dice("ddd");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "cutting_note");
    assert!(events.contains(&EventKind::UnitRouted {
        owner: WARDENS,
        target: unit(watcher),
        area: ioskara
    }));
    assert!(!asked_card_ability(&scenario));
}

/// «Маски толпы»: кубик с броском; отряд — если у противника есть дрогнувший, жетон
/// защиты за каждого недрогнувшего послушника или корвет, жетоны подкрепления включая.
#[test]
fn throng_masks_counts_standing_novices_and_reinforcements_against_a_routed_enemy() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["throng_masks"]);
    scenario.unit(WARDENS, "watcher", osselun);
    let routed = scenario.unit(WARDENS, "watcher", osselun);
    scenario.rout(routed);
    let novice = scenario.unit(CHOIR, "novice", ioskara);
    scenario.give(CHOIR, AssetKind::Reinforcement, 1);
    scenario.script_dice("o");
    scenario.script_dice("o");
    scenario.script_dice("m" /* кубик карты */);
    scenario.advance(CHOIR, osselun, &[novice]);
    scenario.play(CHOIR, Command::Reinforce { count: 1 });
    let events = play(&mut scenario, CHOIR, "throng_masks");
    assert!(events.contains(&EventKind::DieGained {
        seat: CHOIR,
        face: Face::Morale,
        rolled: true
    }));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(
                e,
                EventKind::CombatTokenGained {
                    seat: CHOIR,
                    face: Face::Defence,
                    ..
                }
            ))
            .count(),
        2
    );
}

#[test]
fn throng_masks_gives_nothing_while_no_enemy_is_routed() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["throng_masks"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.units(CHOIR, "novice", ioskara, 2);
    scenario.script_dice("o");
    scenario.script_dice("oo");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "throng_masks");
    assert!(events.contains(&EventKind::CardUnitAbility {
        seat: CHOIR,
        card: card("throng_masks"),
        active: true
    }));
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatTokenGained { seat: CHOIR, .. }
    )));
}

/// «Расходящийся напев»: кубик духа; отряд — если кубиков духа больше, чем у противника,
/// поставить послушников на другой свой или ничей мир системы.
#[test]
fn spreading_chant_places_a_novice_on_another_world_when_ahead_on_morale_dice() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        jurmund,
    } = field(&[], &["spreading_chant"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "spreading_chant");
    assert!(events.contains(&EventKind::DieGained {
        seat: CHOIR,
        face: Face::Morale,
        rolled: false
    }));
    let place = Command::PlaceUnits {
        unit: "novice".into(),
        area: jurmund,
        count: 1,
    };
    let (_, _, options) = ability(&scenario, CHOIR);
    assert_eq!(options, [place.clone(), Command::Done]);
    scenario.play(CHOIR, place);
    assert_eq!(scenario.state().pieces().unit_count(CHOIR, jurmund), 1);
}

#[test]
fn spreading_chant_needs_more_morale_dice_and_a_free_world() {
    // Кубиков духа поровну: способность отряда ничего не даёт.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["spreading_chant"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("m");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    play(&mut scenario, CHOIR, "spreading_chant");
    assert!(!asked_card_ability(&scenario));

    // Второй мир системы вражеский: ставить некуда.
    let Field {
        mut scenario,
        osselun,
        ioskara,
        jurmund,
    } = field(&[], &["spreading_chant"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(WARDENS, "watcher", jurmund);
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("o");
    scenario.script_dice("o");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    play(&mut scenario, CHOIR, "spreading_chant");
    assert!(!asked_card_ability(&scenario));
}

/// «Неистовый гимн»: значки атаки и защиты; если кубиков духа больше — вернуть отряд
/// в строй; отряд — жетон атаки за каждого недрогнувшего послушника, если противник не
/// приведёт свой отряд в дрожь.
#[test]
fn frenzied_hymn_rallies_and_earns_offence_per_novice_when_the_opponent_holds_firm() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["frenzied_hymn"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    let routed = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(routed);
    scenario.script_dice("o");
    scenario.script_dice("m");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "frenzied_hymn");
    // Дрогнувший послушник один: выбирать не из чего.
    assert!(events.contains(&EventKind::CombatantRallied {
        owner: CHOIR,
        target: unit(routed),
        area: ioskara
    }));
    let (_, owner, options) = ability(&scenario, WARDENS);
    assert_eq!(owner, CHOIR);
    assert_eq!(
        options,
        [
            Command::RoutUnit {
                target: unit(watcher)
            },
            Command::Done
        ]
    );
    let played = &scenario.state().combat().unwrap().defender.played[0];
    assert_eq!((played.icons.offence, played.icons.defence), (1, 1));
    let events = kinds(&scenario.play(WARDENS, Command::Done));
    assert_eq!(gained(&events, CHOIR), (2, 0));
}

#[test]
fn frenzied_hymn_is_stopped_by_a_rout_and_rallies_only_when_ahead() {
    let Field {
        mut scenario,
        osselun,
        ioskara,
        ..
    } = field(&[], &["frenzied_hymn"]);
    let watcher = scenario.unit(WARDENS, "watcher", osselun);
    scenario.unit(CHOIR, "novice", ioskara);
    let routed = scenario.unit(CHOIR, "novice", ioskara);
    scenario.rout(routed);
    // Кубиков духа поровну: в строй никто не возвращается.
    scenario.script_dice("m");
    scenario.script_dice("m");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    let events = play(&mut scenario, CHOIR, "frenzied_hymn");
    assert!(!has(&events, |e| matches!(
        e,
        EventKind::CombatantRallied { .. }
    )));
    let events = kinds(&scenario.play(
        WARDENS,
        Command::RoutUnit {
            target: unit(watcher),
        },
    ));
    assert!(events.contains(&EventKind::UnitRouted {
        owner: WARDENS,
        target: unit(watcher),
        area: ioskara
    }));
    assert_eq!(gained(&events, CHOIR), (0, 0));
}

#[test]
fn the_deck_composition_is_public_and_does_not_change_during_combat() {
    let mut scenario = Scenario::duel();
    let osselun = scenario.world("osselun");
    let ioskara = scenario.world("ioskara");
    let composition = |scenario: &Scenario, viewer: Seat, seat: Seat| {
        scenario.game.view(viewer).players[seat.index()]
            .combat_cards
            .iter()
            .map(|entry| (entry.card.0.clone(), entry.count))
            .collect::<Vec<_>>()
    };
    let before = composition(&scenario, CHOIR, WARDENS);
    let mut expected: Vec<(String, u8)> = content()
        .combat_cards()
        .deck_of("wardens")
        .into_iter()
        .map(|card| (card.0, 2))
        .collect();
    expected.sort();
    expected.dedup();
    assert_eq!(before, expected);
    let watcher = scenario
        .state()
        .pieces()
        .units_in(osselun)
        .find(|u| u.kind == "watcher")
        .unwrap()
        .id;
    scenario.unit(CHOIR, "novice", ioskara);
    scenario.script_dice("d");
    scenario.script_dice("d");
    scenario.advance(WARDENS, ioskara, &[watcher]);
    assert!(scenario.state().combat().is_some());
    // Рука вышла из колоды, но состав тот же и для владельца, и для соперника.
    assert_eq!(composition(&scenario, CHOIR, WARDENS), before);
    assert_eq!(composition(&scenario, WARDENS, WARDENS), before);
}
