//! Фаза обновления: цели, снабжение, восстановление, карты событий, штормы, конец раунда.

use crate::board::Border;
use crate::content::EventCardId;
use crate::decision::{Bounty, Command, DecisionKind, Pending};
use crate::event::EventKind;
use crate::modifiers::{Duration, Effect, Modifier, Source};
use crate::orders::OrderKind;
use crate::round::Phase;
use crate::storm::{self, Direction};
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};
use crate::victory::EndReason;

fn card(id: &str) -> EventCardId {
    EventCardId(id.into())
}

const EAST_STORM: Border = Border::Vertical { x: 2, y: 0 };
const WEST_STORM: Border = Border::Vertical { x: 1, y: 1 };

#[test]
fn objectives_are_collected_from_own_friendly_worlds_only() {
    let mut scenario = Scenario::duel();
    let wyndral = scenario.world("wyndral");
    let praxum = scenario.world("praxum");
    let jurmund = scenario.world("jurmund");
    scenario.unit(WARDENS, "watcher", wyndral);
    // Чужая цель на своём мире не собирается, своя на вражеском тоже.
    scenario.unit(WARDENS, "watcher", jurmund);
    scenario.unit(CHOIR, "novice", praxum);
    let events = scenario.start_refresh();
    let collected: Vec<_> = kinds(&events)
        .into_iter()
        .filter(|e| matches!(e, EventKind::ObjectiveCollected { .. }))
        .collect();
    assert_eq!(
        collected,
        [EventKind::ObjectiveCollected {
            seat: WARDENS,
            area: wyndral,
            total: 1
        }]
    );
    let state = scenario.state();
    assert_eq!(state.player(WARDENS).objectives_collected, 1);
    assert!(state.objectives().iter().all(|t| t.area != wyndral));
    assert_eq!(state.objectives().len(), 3);
}

#[test]
fn collecting_as_many_objectives_as_players_wins_at_once() {
    let mut scenario = Scenario::duel();
    scenario
        .state_mut()
        .player_mut(WARDENS)
        .objectives_collected = 1;
    let wyndral = scenario.world("wyndral");
    scenario.unit(WARDENS, "watcher", wyndral);
    let materiel = scenario.state().player(WARDENS).materiel;
    let events = scenario.start_refresh();
    assert_eq!(scenario.pending(), Pending::GameOver);
    let result = scenario.game.result().unwrap();
    assert_eq!(result.winners, [WARDENS]);
    assert_eq!(result.reason, EndReason::Objectives);
    // Партия кончилась на первом шаге: снабжение уже не пришло.
    assert_eq!(scenario.state().player(WARDENS).materiel, materiel);
    assert!(
        !kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::MaterielGained { .. }))
    );
}

#[test]
fn simultaneous_winners_are_split_by_worlds_then_units_then_share() {
    let mut scenario = Scenario::duel();
    for seat in [WARDENS, CHOIR] {
        scenario.state_mut().player_mut(seat).objectives_collected = 1;
    }
    let wyndral = scenario.world("wyndral");
    let umbrath = scenario.world("umbrath");
    scenario.unit(WARDENS, "watcher", wyndral);
    scenario.unit(CHOIR, "novice", umbrath);
    let mut tied = Scenario {
        game: scenario.game.clone(),
    };
    // По два собранных и по три своих мира; у Стражей семь отрядов, у Хора шесть.
    scenario.start_refresh();
    assert_eq!(scenario.game.result().unwrap().winners, [WARDENS]);

    let saphrax = tied.world("saphrax");
    tied.unit(CHOIR, "novice", saphrax);
    tied.start_refresh();
    let result = tied.game.result().unwrap();
    assert_eq!(result.winners, [WARDENS, CHOIR], "a shared victory");
    assert_eq!(result.reason, EndReason::Objectives);
}

#[test]
fn materiel_comes_from_friendly_worlds_and_is_capped() {
    let mut scenario = Scenario::duel();
    scenario.set_materiel(WARDENS, 13);
    let events = scenario.start_refresh();
    // Варнкет 1 и Осселун 2; Тиррем ничей.
    assert!(kinds(&events).contains(&EventKind::MaterielGained {
        seat: WARDENS,
        amount: 3,
        gained: 1
    }));
    assert!(kinds(&events).contains(&EventKind::MaterielGained {
        seat: CHOIR,
        amount: 3,
        gained: 3
    }));
    assert_eq!(scenario.state().player(WARDENS).materiel.amount(), 14);
    assert_eq!(scenario.state().player(CHOIR).materiel.amount(), 9);
}

#[test]
fn routed_units_rally() {
    let mut scenario = Scenario::duel();
    let varnketh = scenario.world("varnketh");
    let unit = scenario.unit(WARDENS, "plated_guard", varnketh);
    scenario.rout(unit);
    let events = scenario.start_refresh();
    assert!(!scenario.state().pieces().unit(unit).unwrap().routed);
    assert!(kinds(&events).contains(&EventKind::UnitsRallied {
        seat: WARDENS,
        units: vec![unit]
    }));
}

#[test]
fn without_order_tokens_the_top_card_only_moves_a_storm() {
    let mut scenario = Scenario::duel();
    scenario.stack_event_deck(WARDENS, &["garrison_call"]);
    let events = scenario.start_refresh();
    assert!(kinds(&events).contains(&EventKind::EventCardRevealed {
        seat: WARDENS,
        card: card("garrison_call")
    }));
    let request = scenario.request(WARDENS);
    assert!(
        matches!(&request.kind, DecisionKind::MoveStorm { card: c, .. } if *c == card("garrison_call"))
    );
    // Север и юг: западный шторм уходит на север, восточный на юг (на севере у него
    // край поля).
    assert_eq!(
        request.options,
        [
            Command::MoveStorm {
                storm: WEST_STORM,
                direction: Direction::North
            },
            Command::MoveStorm {
                storm: EAST_STORM,
                direction: Direction::South
            },
        ]
    );
    // Запрос называет и границу, куда встанет шторм: ходы идут в порядке вариантов.
    let DecisionKind::MoveStorm { moves, .. } = &request.kind else {
        unreachable!("checked above");
    };
    let shown: Vec<Command> = moves
        .iter()
        .map(|m| Command::MoveStorm {
            storm: m.storm,
            direction: m.direction,
        })
        .collect();
    assert_eq!(shown, request.options);
    assert_eq!(moves[1].to, Border::Vertical { x: 2, y: 1 });
    let events = scenario.play(
        WARDENS,
        Command::MoveStorm {
            storm: EAST_STORM,
            direction: Direction::South,
        },
    );
    assert!(kinds(&events).contains(&EventKind::StormMoved {
        seat: WARDENS,
        from: EAST_STORM,
        to: Border::Vertical { x: 2, y: 1 },
        direction: Direction::South
    }));
    let state = scenario.state();
    assert!(state.board().has_storm(Border::Vertical { x: 2, y: 1 }));
    assert!(!state.board().has_storm(EAST_STORM));
    // Способность карты не применяется: дальше событие Хора.
    assert!(scenario.pending().for_seat(WARDENS).is_none());
    assert_eq!(scenario.state().player(WARDENS).event_deck_size(), 8);
}

#[test]
fn players_draw_a_card_per_order_token_and_keep_one() {
    let mut scenario = Scenario::duel();
    scenario.defer_tokens(WARDENS, &[OrderKind::Strategize, OrderKind::Advance]);
    scenario.stack_event_deck(WARDENS, &["garrison_call", "tithe"]);
    let in_hand = scenario.state().player(WARDENS).orders_in_hand.clone();
    let events = scenario.start_refresh();
    assert!(kinds(&events).contains(&EventKind::OrdersReturned {
        seat: WARDENS,
        count: 2
    }));
    assert!(kinds(&events).contains(&EventKind::EventCardsDrawn {
        seat: WARDENS,
        count: 2
    }));
    // Взятые карты видит только сам игрок.
    let private = events
        .iter()
        .find(|e| matches!(e.kind, EventKind::OwnEventCardsDrawn { .. }))
        .unwrap();
    assert!(!private.is_visible_to(CHOIR));
    let player = scenario.state().player(WARDENS);
    assert!(player.event_deck_orders.is_empty());
    assert_eq!(
        player.orders_in_hand[&OrderKind::Strategize],
        in_hand[&OrderKind::Strategize] + 1
    );
    let request = scenario.request(WARDENS);
    assert_eq!(request.kind, DecisionKind::ChooseEventCard { drawn: 2 });
    assert_eq!(
        request.options,
        [
            Command::ChooseEventCard {
                card: card("garrison_call")
            },
            Command::ChooseEventCard {
                card: card("tithe")
            },
        ]
    );
    let events = scenario.play(
        WARDENS,
        Command::ChooseEventCard {
            card: card("tithe"),
        },
    );
    assert!(kinds(&events).contains(&EventKind::EventCardChosen {
        seat: WARDENS,
        card: card("tithe")
    }));
    // У «Десятины» северо-восток и юго-запад: диагональ поворачивает шторм на соседнюю
    // сторону. Восточный шторм ложится на северный край поля.
    assert!(matches!(
        &scenario.request(WARDENS).kind,
        DecisionKind::MoveStorm { card: c, .. } if *c == card("tithe")
    ));
    let events = scenario.play(
        WARDENS,
        Command::MoveStorm {
            storm: EAST_STORM,
            direction: Direction::NorthEast,
        },
    );
    assert!(kinds(&events).contains(&EventKind::StormMoved {
        seat: WARDENS,
        from: EAST_STORM,
        to: Border::Horizontal { x: 2, y: 0 },
        direction: Direction::NorthEast
    }));
    let osselun = scenario.world("osselun");
    assert!(matches!(
        scenario.request(WARDENS).kind,
        DecisionKind::ResolveEvent { .. }
    ));
    scenario.play(
        WARDENS,
        Command::WorldBounty {
            world: osselun,
            take: Bounty::Materiel,
        },
    );
    // Все карты вернулись в колоду.
    assert_eq!(scenario.state().player(WARDENS).event_deck_size(), 8);
}

#[test]
fn a_single_drawn_card_is_kept_without_asking() {
    let mut scenario = Scenario::duel();
    scenario.defer_tokens(WARDENS, &[OrderKind::Deploy]);
    scenario.stack_event_deck(WARDENS, &["signal_fire"]);
    let events = scenario.start_refresh();
    assert!(kinds(&events).contains(&EventKind::EventCardChosen {
        seat: WARDENS,
        card: card("signal_fire")
    }));
    assert!(matches!(
        &scenario.request(WARDENS).kind,
        DecisionKind::MoveStorm { card: c, .. } if *c == card("signal_fire")
    ));
}

#[test]
fn storm_moves_respect_edges_other_storms_and_one_move_per_phase() {
    let mut scenario = Scenario::duel();
    let state = scenario.state_mut();
    // Шторм не уходит за край поля: на севере у восточного шторма края сетки нет.
    assert_eq!(
        storm::legal_moves(state, &[Direction::North]),
        [(WEST_STORM, Direction::North)]
    );
    // Диагональ поворачивает шторм на соседнюю сторону: оба шторма могут повернуть на
    // северо-восток, восточный — на внешний край поля.
    assert_eq!(
        storm::legal_moves(state, &[Direction::NorthEast]),
        [
            (WEST_STORM, Direction::NorthEast),
            (EAST_STORM, Direction::NorthEast)
        ]
    );
    // Повернуть на сторону, занятую другим штормом, нельзя.
    state.board.place_storm(Border::Horizontal { x: 1, y: 1 });
    assert!(
        !storm::legal_moves(state, &[Direction::NorthEast])
            .contains(&(WEST_STORM, Direction::NorthEast))
    );
    state.board.remove_storm(Border::Horizontal { x: 1, y: 1 });
    // И за край поля тоже: шторм на восточном крае не поворачивает на восток.
    let edge = Border::Vertical { x: 3, y: 0 };
    state.board.place_storm(edge);
    let moves = storm::legal_moves(
        state,
        &[
            Direction::NorthEast,
            Direction::SouthEast,
            Direction::NorthWest,
        ],
    );
    assert!(!moves.contains(&(edge, Direction::NorthEast)));
    assert!(!moves.contains(&(edge, Direction::SouthEast)));
    assert!(moves.contains(&(edge, Direction::NorthWest)));
    state.board.remove_storm(edge);
    // Шторм не встаёт на сторону, занятую другим штормом.
    state.board.place_storm(Border::Vertical { x: 1, y: 0 });
    let moves = storm::legal_moves(state, &[Direction::East]);
    assert!(!moves.contains(&(Border::Vertical { x: 1, y: 0 }, Direction::East)));
    assert!(moves.contains(&(EAST_STORM, Direction::East)));
    // Передвинутый в этой фазе шторм больше не двигается.
    state.moved_storms.insert(EAST_STORM);
    let moves = storm::legal_moves(state, &[Direction::East]);
    assert!(!moves.iter().any(|&(storm, _)| storm == EAST_STORM));
}

#[test]
fn when_no_storm_can_move_the_card_moves_nothing() {
    let mut scenario = Scenario::duel();
    // Север и юг: оба шторма упираются в край поля или друг в друга.
    let board = &mut scenario.state_mut().board;
    board.remove_storm(WEST_STORM);
    board.place_storm(Border::Vertical { x: 2, y: 1 });
    scenario.stack_event_deck(WARDENS, &["forged_aegis"]);
    let events = scenario.start_refresh();
    assert!(kinds(&events).contains(&EventKind::StormStayed {
        seat: WARDENS,
        card: card("forged_aegis")
    }));
    assert!(scenario.pending().for_seat(WARDENS).is_none());
    assert!(scenario.state().board().has_storm(EAST_STORM));
}

#[test]
fn round_end_passes_first_player_resets_storms_and_round_effects() {
    let mut scenario = Scenario::duel();
    let varnketh = scenario.world("varnketh");
    // Три дозорных на мире вместимостью 2: лишний уничтожается в конце раунда.
    scenario.unit(WARDENS, "watcher", varnketh);
    for duration in [Duration::Round, Duration::Permanent] {
        scenario.state_mut().modifiers.add(Modifier {
            owner: WARDENS,
            source: Source::Card("test".into()),
            duration,
            effect: Effect::DeployLimit { delta: 1 },
        });
    }
    let mut events = scenario.start_refresh();
    events.extend(scenario.finish_refresh());
    assert!(kinds(&events).contains(&EventKind::RoundEnded { round: 1 }));
    assert!(kinds(&events).contains(&EventKind::FirstPlayerPassed { seat: CHOIR }));
    assert!(
        kinds(&events)
            .iter()
            .any(|e| matches!(e, EventKind::StormMoved { .. }))
    );
    let state = scenario.state();
    assert_eq!(state.round().round(), 2);
    assert_eq!(state.round().first_player(), CHOIR);
    assert_eq!(state.phase(), Phase::Planning);
    assert!(state.moved_storms().is_empty());
    assert_eq!(state.modifiers().iter().count(), 1);
    assert_eq!(state.pieces().unit_count(WARDENS, varnketh), 2);
}

#[test]
fn after_round_eight_most_objectives_win() {
    let mut scenario = Scenario::duel();
    scenario.state_mut().round.set_round(8);
    scenario.state_mut().player_mut(CHOIR).objectives_collected = 1;
    scenario.start_refresh();
    scenario.finish_refresh();
    assert_eq!(scenario.pending(), Pending::GameOver);
    let result = scenario.game.result().unwrap();
    assert_eq!(result.winners, [CHOIR]);
    assert_eq!(result.reason, EndReason::RoundLimit);
    assert_eq!(result.round, 8);
}

#[test]
fn after_round_eight_ties_go_to_worlds_then_units_then_share() {
    let mut scenario = Scenario::duel();
    scenario.state_mut().round.set_round(8);
    let mut by_units = Scenario {
        game: scenario.game.clone(),
    };
    let tirrem = scenario.world("tirrem");
    scenario.unit(WARDENS, "watcher", tirrem);
    scenario.start_refresh();
    scenario.finish_refresh();
    assert_eq!(scenario.game.result().unwrap().winners, [WARDENS]);

    // По два своих мира; у Стражей шесть отрядов, у Хора пять.
    let mut shared = Scenario {
        game: by_units.game.clone(),
    };
    by_units.start_refresh();
    by_units.finish_refresh();
    assert_eq!(by_units.game.result().unwrap().winners, [WARDENS]);

    let saphrax = shared.world("saphrax");
    shared.unit(CHOIR, "novice", saphrax);
    shared.start_refresh();
    shared.finish_refresh();
    assert_eq!(shared.game.result().unwrap().winners, [WARDENS, CHOIR]);
}
