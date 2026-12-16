//! Партии целиком через открытый интерфейс ядра: запрос решения, команда, события, вид.
//!
//! Игроков заменяет случайный выбор из допустимых вариантов. Массовые прогоны с ботами
//! и проверкой инвариантов после каждой команды лежат в `crates/ai/tests`.

use std::sync::Arc;

use stars_core::content::Content;
use stars_core::event::visible_to;
use stars_core::player::Seat;
use stars_core::rng::Rng;
use stars_core::view::GameView;
use stars_core::{Command, Event, EventKind, Game, GameConfig, Pending};

fn content() -> Arc<Content> {
    Arc::new(Content::builtin().expect("builtin content"))
}

fn config(seed: u64) -> GameConfig {
    GameConfig::new(seed, "duel", &["wardens", "choir"])
}

/// Сыграть партию случайными ходами. Возвращает журнал команд и все события.
fn random_game(seed: u64, check: impl FnMut(&Game)) -> (Vec<(Seat, Command)>, Vec<Event>) {
    play(seed, false, check)
}

/// Как `random_game`, но игроки неохотно заканчивают движение и кладут больше
/// наступлений, поэтому бои случаются часто.
fn aggressive_game(seed: u64, check: impl FnMut(&Game)) -> (Vec<(Seat, Command)>, Vec<Event>) {
    play(seed, true, check)
}

fn choose(chooser: &mut Rng, options: &[Command], aggressive: bool) -> usize {
    if aggressive {
        let preferred: Vec<usize> = (0..options.len())
            .filter(|&i| {
                matches!(
                    options[i],
                    Command::MoveUnit { .. }
                        | Command::OrbitalStrike { .. }
                        | Command::PlaceOrder {
                            kind: stars_core::orders::OrderKind::Advance,
                            ..
                        }
                )
            })
            .collect();
        if !preferred.is_empty() && chooser.below(8) != 0 {
            return preferred[chooser.below(u32::try_from(preferred.len()).unwrap()) as usize];
        }
    }
    chooser.below(u32::try_from(options.len()).unwrap()) as usize
}

fn play(
    seed: u64,
    aggressive: bool,
    check: impl FnMut(&Game),
) -> (Vec<(Seat, Command)>, Vec<Event>) {
    play_with(&config(seed), aggressive, check)
}

fn play_with(
    config: &GameConfig,
    aggressive: bool,
    mut check: impl FnMut(&Game),
) -> (Vec<(Seat, Command)>, Vec<Event>) {
    let seed = config.seed;
    let (mut game, mut events) = Game::start(content(), config).expect("game starts");
    let mut chooser = Rng::from_seed(seed ^ 0x5eed);
    let mut log = Vec::new();
    for _ in 0..20_000 {
        let Pending::Decisions(requests) = game.pending() else {
            return (log, events);
        };
        check(&game);
        // При нескольких запросах отвечает любой из игроков.
        let who = chooser.below(u32::try_from(requests.len()).unwrap()) as usize;
        let request = &requests[who];
        let index = choose(&mut chooser, &request.options, aggressive);
        let command = request.options[index].clone();
        events.extend(
            game.apply(request.seat, command.clone())
                .expect("listed option is legal"),
        );
        log.push((request.seat, command));
    }
    panic!("game did not finish");
}

/// Инварианты ядра после каждой команды.
fn invariants(game: &Game) {
    if let Err(errors) = stars_core::invariants::check(game) {
        panic!("{errors:#?}");
    }
}

#[test]
fn random_games_end_with_a_result_and_keep_invariants() {
    for seed in 0..20 {
        let (log, events) = random_game(seed, invariants);
        assert!(!log.is_empty());
        assert_ends_once(&events, seed);
    }
}

/// Партия заканчивается ровно один раз и не позже восьмого раунда.
fn assert_ends_once(events: &[Event], seed: u64) {
    let rounds = events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::RoundEnded { .. }))
        .count();
    assert!(rounds <= 8, "seed {seed}: {rounds} rounds");
    let ends: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::GameEnded { result } => Some(result),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1, "seed {seed}");
    assert!(!ends[0].winners.is_empty(), "seed {seed}");
    if rounds == 8 {
        assert_eq!(ends[0].reason, stars_core::victory::EndReason::RoundLimit);
    }
}

#[test]
fn aggressive_random_games_fight_finish_and_keep_invariants() {
    let (mut combats, mut strikes) = (0, 0);
    for seed in 0..40 {
        let (log, events) = aggressive_game(seed, invariants);
        assert!(!log.is_empty());
        let count = |test: fn(&EventKind) -> bool| events.iter().filter(|e| test(&e.kind)).count();
        assert_ends_once(&events, seed);
        let started = count(|e| matches!(e, EventKind::CombatStarted { .. }));
        assert_eq!(
            started,
            count(|e| matches!(e, EventKind::CombatEnded { .. })),
            "every combat ends, seed {seed}"
        );
        combats += started;
        strikes += count(|e| matches!(e, EventKind::OrbitalStrikeEnded { .. }));
    }
    // Случайные партии действительно проходят через бой и удар.
    assert!(
        combats > 0 && strikes > 0,
        "{combats} combats, {strikes} strikes"
    );
}

const FACTIONS: [&str; 4] = ["wardens", "choir", "remnant", "clans"];

/// Любая пара из четырёх фракций играет по раскладке дуэли в любом порядке мест.
#[test]
fn every_pair_of_factions_plays_the_duel_to_the_end() {
    for (i, first) in FACTIONS.iter().enumerate() {
        for (j, second) in FACTIONS.iter().enumerate() {
            if i == j {
                continue;
            }
            for seed in 0..2 {
                let config = GameConfig::new(seed, "duel", &[first, second]);
                let (game, _) = Game::start(content(), &config).expect("pair starts");
                let view = game.view(Seat(0));
                assert_eq!(view.players[0].faction, *first);
                assert_eq!(view.players[1].faction, *second);
                invariants(&game);
                let (_, events) = play_with(&config, true, invariants);
                assert_ends_once(&events, seed);
            }
        }
    }
}

#[test]
fn a_faction_cannot_sit_twice() {
    let config = GameConfig::new(1, "duel", &["clans", "clans"]);
    assert!(Game::start(content(), &config).is_err());
}

#[test]
fn same_seed_and_commands_give_the_same_game() {
    let (log_a, events_a) = random_game(7, |_| {});
    let (log_b, events_b) = random_game(7, |_| {});
    assert_eq!(log_a, log_b);
    assert_eq!(events_a, events_b);

    // Повтор журнала команд на новой партии даёт то же состояние.
    let (mut replay, _) = Game::start(content(), &config(7)).unwrap();
    for (seat, command) in &log_a {
        replay.apply(*seat, command.clone()).unwrap();
    }
    assert_eq!(replay.pending(), Pending::GameOver);
}

#[test]
fn protocol_messages_are_json() {
    let (game, events) = Game::start(content(), &config(3)).unwrap();
    let pending = serde_json::to_string(&game.pending()).unwrap();
    let back: Pending = serde_json::from_str(&pending).unwrap();
    assert_eq!(back, game.pending());
    let view = serde_json::to_string(&game.view(Seat(1))).unwrap();
    let _: GameView = serde_json::from_str(&view).unwrap();
    let json = serde_json::to_string(&events).unwrap();
    let back: Vec<Event> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, events);
}

#[test]
fn private_events_reach_only_their_owner() {
    let (mut game, _) = Game::start(content(), &config(5)).unwrap();
    let request = game.pending().requests()[0].clone();
    let events = game
        .apply(request.seat, request.options[0].clone())
        .unwrap();
    let other = Seat(1 - request.seat.0);
    assert_eq!(visible_to(&events, request.seat).len(), events.len());
    assert!(visible_to(&events, other).len() < events.len());
}

/// Партии на троих и четверых по готовым раскладкам: любая тройка фракций и четверо
/// в разном порядке мест.
#[test]
fn three_and_four_player_presets_play_to_the_end() {
    let trios: [[&str; 3]; 4] = [
        ["wardens", "choir", "remnant"],
        ["clans", "wardens", "choir"],
        ["remnant", "clans", "wardens"],
        ["choir", "remnant", "clans"],
    ];
    for (seed, trio) in trios.iter().enumerate() {
        let config = GameConfig::preset(seed as u64, trio);
        let (game, _) = Game::start(content(), &config).expect("trio starts");
        assert_eq!(game.state().board().systems().len(), 9);
        let (_, events) = play_with(&config, true, invariants);
        assert_ends_once(&events, seed as u64);
    }
    for seed in 0..3 {
        let mut four = FACTIONS;
        four.rotate_left(seed);
        let config = GameConfig::preset(seed as u64, &four);
        let (game, _) = Game::start(content(), &config).expect("quartet starts");
        assert_eq!(game.state().board().systems().len(), 12);
        let (_, events) = play_with(&config, true, invariants);
        assert_ends_once(&events, seed as u64);
    }
}

/// Полная процедура подготовки для двоих, троих и четверых: случайные игроки доигрывают
/// партию, инварианты держатся после каждой команды.
#[test]
fn full_setup_games_play_to_the_end() {
    for players in 2..=4 {
        for seed in 0..3 {
            let config = GameConfig::full(seed, &FACTIONS[..players]);
            let (_, events) = play_with(&config, seed % 2 == 0, invariants);
            assert_ends_once(&events, seed);
            let placed = events
                .iter()
                .filter(|e| matches!(e.kind, EventKind::SystemPlaced { .. }))
                .count();
            assert_eq!(placed, 3 * players);
            let storms = events
                .iter()
                .filter(|e| matches!(e.kind, EventKind::StormPlaced { .. }))
                .count();
            assert_eq!(storms, players);
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::SetupFinished))
            );
        }
    }
}
