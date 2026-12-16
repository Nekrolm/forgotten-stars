//! Дымовые прогоны эвристического бота: партии на двоих, троих и четверых, по готовой
//! раскладке и с полной подготовкой. После каждой команды проверяются инварианты ядра,
//! каждая партия обязана закончиться не позже восьмого раунда. Прогон маленький:
//! массовые турниры запускаются отдельно (`stars tournament`), а настройка весов
//! отложена до поздних этапов.

use std::sync::Arc;
use std::time::{Duration, Instant};

use stars_ai::BotKind;
use stars_core::content::Content;
use stars_core::invariants;
use stars_core::session::{Controller, Progress, Session};
use stars_core::victory::GameResult;
use stars_core::{GameConfig, Pending, SetupMode};

/// Предохранитель: столько команд в одной партии не бывает.
const COMMAND_LIMIT: usize = 50_000;

fn play(content: &Arc<Content>, config: GameConfig, bots: &[BotKind]) -> GameResult {
    let seed = config.seed;
    let controllers = bots
        .iter()
        .enumerate()
        .map(|(seat, bot)| Controller::Agent(bot.create(content, seed, seat as u8)))
        .collect();
    let mut session = Session::start(content.clone(), config, controllers).expect("game starts");
    let mut commands = 0;
    loop {
        if let Err(errors) = invariants::check(session.game()) {
            panic!("seed {seed}, bots {bots:?}, after {commands} commands: {errors:#?}");
        }
        match session.step() {
            Ok(Progress::Applied { .. }) => {}
            Ok(Progress::GameOver) => break,
            Ok(Progress::WaitingForExternal(seats)) => panic!("only bots play, asked {seats:?}"),
            Err(error) => panic!("seed {seed}, bots {bots:?}: {error}"),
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
    result
}

#[test]
fn every_level_finishes_duels_against_every_other() {
    let content = Arc::new(Content::builtin().unwrap());
    let pairs = [
        (BotKind::Easy, BotKind::Normal, ["wardens", "choir"]),
        (BotKind::Normal, BotKind::Hard, ["remnant", "clans"]),
        (BotKind::Hard, BotKind::Easy, ["clans", "wardens"]),
        (BotKind::Aggressive, BotKind::Hard, ["choir", "remnant"]),
    ];
    for (seed, (a, b, factions)) in pairs.into_iter().enumerate() {
        play(
            &content,
            GameConfig::preset(seed as u64, &factions),
            &[a, b],
        );
    }
}

#[test]
fn three_and_four_player_games_finish_in_both_setup_modes() {
    let content = Arc::new(Content::builtin().unwrap());
    let tables: [&[&str]; 2] = [
        &["wardens", "choir", "remnant"],
        &["remnant", "clans", "wardens", "choir"],
    ];
    for factions in tables {
        for mode in [SetupMode::Preset, SetupMode::Full] {
            let bots: Vec<BotKind> = (0..factions.len())
                .map(|seat| BotKind::LEVELS[seat % 3])
                .collect();
            let config = GameConfig {
                mode,
                ..GameConfig::preset(5, factions)
            };
            play(&content, config, &bots);
        }
    }
}

#[test]
fn the_normal_bot_beats_the_random_one() {
    let content = Arc::new(Content::builtin().unwrap());
    let mut wins = 0;
    for seed in 0..6u64 {
        // Бот садится то на первое, то на второе место.
        let normal_seat = (seed % 2) as usize;
        let mut bots = [BotKind::Random, BotKind::Random];
        bots[normal_seat] = BotKind::Normal;
        let result = play(
            &content,
            GameConfig::preset(100 + seed, &["wardens", "choir"]),
            &bots,
        );
        if result.winners.iter().any(|s| s.index() == normal_seat) {
            wins += 1;
        }
    }
    assert!(wins >= 5, "normal won {wins} of 6");
}

/// Решение бота быстрое: партия на четверых сложных ботов укладывается в несколько секунд
/// даже в отладочной сборке.
#[test]
fn a_four_player_game_of_hard_bots_is_quick() {
    let content = Arc::new(Content::builtin().unwrap());
    let started = Instant::now();
    play(
        &content,
        GameConfig::preset(9, &["wardens", "choir", "remnant", "clans"]),
        &[BotKind::Hard; 4],
    );
    let spent = started.elapsed();
    assert!(spent < Duration::from_secs(10), "took {spent:?}");
}
