//! Прогоны партий случайных ботов.
//!
//! После каждой команды проверяются инварианты ядра (`stars_core::invariants`). Каждая
//! партия обязана закончиться итогом с победителем не позже восьмого раунда.
//!
//! В обычных проверках это дымовой тест: каждый из трёх составов ботов играет по 20 партий,
//! партии на троих и четверых — по две на состав и способ подготовки.
//! Массовые симуляции, баланс и настройка ботов отложены до поздних этапов. Число партий
//! задаёт переменная `STARS_MASS_GAMES`; тяжёлый прогон на десятки тысяч партий запускается
//! отдельно и вручную: `cargo test -p stars-ai --release -- --ignored`.

use std::sync::Arc;

use stars_ai::BotKind;
use stars_core::content::Content;
use stars_core::event::EventKind;
use stars_core::invariants;
use stars_core::session::{Controller, Progress, Session};
use stars_core::victory::{EndReason, GameResult};
use stars_core::{GameConfig, Pending};

/// Партий на вид ботов в обычном прогоне, если переменная не задана.
const DEFAULT_GAMES: u64 = 20;
/// Партий на вид ботов в тяжёлом прогоне.
const HEAVY_GAMES: u64 = 20_000;
/// Предохранитель: столько команд в одной партии не бывает.
const COMMAND_LIMIT: usize = 50_000;

#[derive(Debug, Default)]
struct Totals {
    games: u64,
    combats: usize,
    strikes: usize,
    eliminations: usize,
    by_reason: [usize; 4],
}

fn play(content: &Arc<Content>, seed: u64, bots: [BotKind; 2], totals: &mut Totals) -> GameResult {
    play_pair(content, seed, bots, ["wardens", "choir"], totals)
}

fn play_pair(
    content: &Arc<Content>,
    seed: u64,
    bots: [BotKind; 2],
    factions: [&str; 2],
    totals: &mut Totals,
) -> GameResult {
    play_config(
        content,
        GameConfig::new(seed, "duel", &factions),
        &bots,
        totals,
    )
}

fn play_config(
    content: &Arc<Content>,
    config: GameConfig,
    bots: &[BotKind],
    totals: &mut Totals,
) -> GameResult {
    let seed = config.seed;
    let controllers = (0..bots.len())
        .map(|seat| {
            let seat = u8::try_from(seat).expect("few seats");
            Controller::Agent(bots[usize::from(seat)].create(content, seed, seat))
        })
        .collect();
    let mut session = Session::start(content.clone(), config, controllers).expect("game starts");
    let mut commands = 0;
    loop {
        if let Err(errors) = invariants::check(session.game()) {
            panic!("seed {seed}, bots {bots:?}, after {commands} commands: {errors:#?}");
        }
        match session.step() {
            Ok(Progress::Applied { events, .. }) => {
                for event in &events {
                    match event.kind {
                        EventKind::CombatStarted { .. } => totals.combats += 1,
                        EventKind::OrbitalStrikeEnded { .. } => totals.strikes += 1,
                        EventKind::PlayerEliminated { .. } => totals.eliminations += 1,
                        _ => {}
                    }
                }
            }
            Ok(Progress::GameOver) => break,
            Ok(Progress::WaitingForExternal(seats)) => panic!("only bots play, asked {seats:?}"),
            Err(error) => panic!("seed {seed}: {error}"),
        }
        commands += 1;
        assert!(
            commands < COMMAND_LIMIT,
            "seed {seed}: the game does not end"
        );
    }
    assert_eq!(session.game().pending(), Pending::GameOver);
    let result = session
        .result()
        .expect("finished game has a result")
        .clone();
    assert!(!result.winners.is_empty(), "seed {seed}");
    assert!(result.round <= 8, "seed {seed}");
    totals.games += 1;
    totals.by_reason[match result.reason {
        EndReason::Objectives => 0,
        EndReason::LastStanding => 1,
        EndReason::Elimination => 2,
        EndReason::RoundLimit => 3,
    }] += 1;
    result
}

fn games() -> u64 {
    std::env::var("STARS_MASS_GAMES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_GAMES)
}

fn run(bots: [BotKind; 2], seeds: std::ops::Range<u64>) -> Totals {
    let content = Arc::new(Content::builtin().expect("builtin content"));
    let mut totals = Totals::default();
    for seed in seeds {
        play(&content, seed, bots, &mut totals);
    }
    totals
}

#[test]
fn random_bots_finish_every_game_and_keep_invariants() {
    let totals = run([BotKind::Random, BotKind::Random], 0..games());
    assert_eq!(totals.games, games());
}

#[test]
fn aggressive_bots_fight_finish_and_keep_invariants() {
    let totals = run([BotKind::Aggressive, BotKind::Aggressive], 0..games());
    // Агрессивные боты действительно проходят через бой, удар и выбывание.
    assert!(totals.combats > totals.games as usize, "{totals:?}");
    assert!(totals.strikes > 0, "{totals:?}");
    // Выбывание редкое: на малом дымовом прогоне его может не случиться. Само правило
    // покрыто сценарными тестами ядра и эталонным повтором.
    if totals.games >= 1000 {
        assert!(totals.eliminations > 0, "{totals:?}");
    }
}

#[test]
fn mixed_bots_finish_every_game_and_keep_invariants() {
    let totals = run([BotKind::Aggressive, BotKind::Random], 0..games() / 2);
    let other = run([BotKind::Random, BotKind::Aggressive], 0..games() / 2);
    assert_eq!(totals.games + other.games, games() / 2 * 2);
}

/// Новые фракции: по две партии агрессивных ботов на каждую пару с ними. Полные прогоны
/// по парам — через `stars batch --factions A,B --check`.
#[test]
fn every_pairing_with_the_new_factions_finishes() {
    let content = Arc::new(Content::builtin().expect("builtin content"));
    let mut totals = Totals::default();
    let pairs = [
        ["remnant", "clans"],
        ["wardens", "remnant"],
        ["remnant", "choir"],
        ["clans", "wardens"],
        ["choir", "clans"],
    ];
    for factions in pairs {
        for seed in 0..2 {
            play_pair(
                &content,
                seed,
                [BotKind::Aggressive, BotKind::Aggressive],
                factions,
                &mut totals,
            );
        }
    }
    assert_eq!(totals.games, 10);
}

/// Партии на троих и четверых, по готовым раскладкам и с полной подготовкой: по нескольку
/// партий на каждый состав. Полные прогоны — через `stars batch --players N --check`.
#[test]
fn three_and_four_player_games_finish() {
    use stars_core::SetupMode;
    let content = Arc::new(Content::builtin().expect("builtin content"));
    let mut totals = Totals::default();
    let tables: [&[&str]; 4] = [
        &["wardens", "choir", "remnant"],
        &["clans", "remnant", "choir"],
        &["wardens", "choir", "remnant", "clans"],
        &["remnant", "clans", "wardens", "choir"],
    ];
    for factions in tables {
        for mode in [SetupMode::Preset, SetupMode::Full] {
            for seed in 0..2 {
                let config = GameConfig {
                    mode,
                    ..GameConfig::preset(seed, factions)
                };
                let bots: Vec<BotKind> = (0..factions.len())
                    .map(|seat| {
                        if (seat + seed as usize).is_multiple_of(2) {
                            BotKind::Aggressive
                        } else {
                            BotKind::Random
                        }
                    })
                    .collect();
                play_config(&content, config, &bots, &mut totals);
            }
        }
    }
    assert_eq!(totals.games, 16);
}

#[test]
#[ignore = "тяжёлый прогон: cargo test -p stars-ai --release -- --ignored"]
fn heavy_mass_run() {
    for bots in [
        [BotKind::Random, BotKind::Random],
        [BotKind::Aggressive, BotKind::Aggressive],
        [BotKind::Aggressive, BotKind::Random],
    ] {
        let totals = run(bots, 1_000_000..1_000_000 + HEAVY_GAMES);
        eprintln!("{bots:?}: {totals:?}");
    }
}
