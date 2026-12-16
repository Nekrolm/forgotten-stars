//! Консольный запуск ядра без графики: партия ботов, прогон многих партий, проверка
//! сохранения повтором. Правил здесь нет: всё решает ядро, консоль только печатает.

mod format;
mod net;
mod tournament;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::Arc;

use stars_ai::BotKind;
use stars_core::content::Content;
use stars_core::dice::{DicePool, DieSpec};
use stars_core::event::EventKind;
use stars_core::invariants;
use stars_core::player::Seat;
use stars_core::rng::Rng;
use stars_core::session::{Controller, Progress, SaveGame, Session, replay};
use stars_core::victory::{EndReason, GameResult};
use stars_core::{GameConfig, SetupMode};

const USAGE: &str = "\
usage:
  stars version | --version
  stars roll <seed> <count>
  stars play [--seed N] [--players N] [--bots A,B,..] [--factions A,B,..] [--setup preset|full]
             [--save FILE] [--quiet]
  stars batch [--games N] [--seed N] [--players N] [--bots A,B,..] [--factions A,B,..]
              [--setup preset|full] [--check]
  stars replay FILE
  stars serve [--port N] [--bind ADDR] [--players N] [--seats open,open,normal,..] [--setup preset|full]
              [--seed N] [--password P] [--timer SECS] [--reserve SECS] [--grace SECS]
              [--takeover BOT] [--save FILE] [--resume FILE] [--bot-pace MS]
  stars join ADDRESS:PORT [--name N] [--password P] [--token T] [--seat N] [--faction F]
             [--bot BOT] [--quiet]
  stars tournament [--seeds N] [--seed N] [--players N] [--bots A,B,..] [--factions A,B,..]
                   [--setup preset|full|both] [--csv FILE] [--json FILE] [--check] [--quiet]

players: 2 to 4 (default 2, or as many as --factions names)
bots: easy, normal, hard (difficulty levels of the heuristic bot) or the test bots random
(default for play and batch) and aggressive, one name for every seat or one per seat
tournament: every pair of the --bots kinds (default easy,normal,hard) plays --seeds seeds
(default 2) from both seats; with 3 or 4 players the bot list is shifted round the seats.
Factions rotate through every ordered set of the --factions pool (default all four).
The table goes to stdout, one CSV row per game and seat to --csv, a JSON summary to --json
factions: different names out of wardens, choir, remnant, clans by seats from 0; by default
the first N of them in this order
setup: preset (a ready-made layout, default) or full (players build the board)
serve: a dedicated server (default port 7777, all networks); open seats wait for players,
the game starts when every seat is taken and everyone is ready; exits after the game.
Traffic is not encrypted. replay also takes a network save of serve --save.
join: a client whose seat is played by a bot (default random)";

const FACTIONS: [&str; 4] = ["wardens", "choir", "remnant", "clans"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.split_first() {
        Some((&("version" | "--version" | "-V"), [])) => {
            println!("{}", stars_core::VERSION);
            Ok(())
        }
        Some((&"roll", [seed, count])) => roll(seed, count),
        Some((&"play", rest)) => Options::parse(rest).and_then(|o| play(&o)),
        Some((&"batch", rest)) => Options::parse(rest).and_then(|o| batch(&o)),
        Some((&"replay", [file])) => replay_file(file),
        Some((&"tournament", rest)) => run_tournament(rest),
        Some((&"serve", rest)) => content().and_then(|content| net::serve(rest, content)),
        Some((&"join", rest)) => content().and_then(|content| net::join(rest, &content)),
        _ => Err(String::new()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            if !message.is_empty() {
                eprintln!("error: {message}");
            }
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn roll(seed: &str, count: &str) -> Result<(), String> {
    let (Ok(seed), Ok(count)) = (seed.parse::<u64>(), count.parse::<usize>()) else {
        return Err("seed and count must be non-negative integers".into());
    };
    let pool = DicePool::roll(count, &DieSpec::standard(), &mut Rng::from_seed(seed));
    println!(
        "{}",
        serde_json::to_string(pool.dice()).expect("faces always serialize")
    );
    Ok(())
}

#[derive(Debug)]
struct Options {
    seed: u64,
    games: u64,
    bots: Vec<BotKind>,
    factions: Vec<String>,
    mode: SetupMode,
    save: Option<String>,
    quiet: bool,
    check: bool,
}

impl Options {
    fn parse(args: &[&str]) -> Result<Self, String> {
        let mut options = Options {
            seed: 1,
            games: 1000,
            bots: Vec::new(),
            factions: Vec::new(),
            mode: SetupMode::Preset,
            save: None,
            quiet: false,
            check: false,
        };
        let mut players: Option<usize> = None;
        let mut rest = args.iter();
        while let Some(&flag) = rest.next() {
            let mut value = || {
                rest.next()
                    .copied()
                    .ok_or_else(|| format!("{flag} needs a value"))
            };
            match flag {
                "--seed" => options.seed = value()?.parse().map_err(|_| "bad --seed")?,
                "--games" => options.games = value()?.parse().map_err(|_| "bad --games")?,
                "--bots" => {
                    options.bots = value()?
                        .split(',')
                        .map(str::parse)
                        .collect::<Result<_, _>>()?;
                }
                "--factions" => {
                    options.factions = value()?.split(',').map(str::to_owned).collect();
                }
                "--players" => {
                    players = Some(value()?.parse().map_err(|_| "bad --players")?);
                }
                "--setup" => {
                    options.mode = match value()? {
                        "preset" => SetupMode::Preset,
                        "full" => SetupMode::Full,
                        other => return Err(format!("unknown setup {other}")),
                    };
                }
                "--save" => options.save = Some(value()?.to_owned()),
                "--quiet" => options.quiet = true,
                "--check" => options.check = true,
                other => return Err(format!("unknown option {other}")),
            }
        }
        let players = players.unwrap_or(if options.factions.is_empty() {
            2
        } else {
            options.factions.len()
        });
        if !(2..=4).contains(&players) {
            return Err("--players takes 2 to 4".into());
        }
        if options.factions.is_empty() {
            options.factions = FACTIONS[..players].iter().map(|&f| f.to_owned()).collect();
        }
        if options.factions.len() != players {
            return Err(format!(
                "{} factions for {players} players",
                options.factions.len()
            ));
        }
        options.bots = match options.bots.as_slice() {
            [] => vec![BotKind::Random; players],
            [one] => vec![*one; players],
            many if many.len() == players => many.to_vec(),
            _ => return Err("--bots takes one name or one per seat".into()),
        };
        Ok(options)
    }

    /// Состав партии для заголовка: фракция и бот каждого места.
    fn table(&self) -> String {
        self.factions
            .iter()
            .zip(&self.bots)
            .map(|(faction, bot)| format!("{faction} ({bot})"))
            .collect::<Vec<_>>()
            .join(" vs ")
    }
}

fn content() -> Result<Arc<Content>, String> {
    Content::builtin()
        .map(Arc::new)
        .map_err(|error| error.to_string())
}

fn session(content: &Arc<Content>, seed: u64, options: &Options) -> Result<Session, String> {
    let factions: Vec<&str> = options.factions.iter().map(String::as_str).collect();
    let config = GameConfig {
        mode: options.mode,
        ..GameConfig::preset(seed, &factions)
    };
    let controllers = options
        .bots
        .iter()
        .enumerate()
        .map(|(seat, bot)| {
            Controller::Agent(bot.create(content, seed, u8::try_from(seat).expect("few seats")))
        })
        .collect();
    Session::start(content.clone(), config, controllers).map_err(|error| error.to_string())
}

fn faction(session: &Session, seat: Seat) -> &str {
    &session.config().factions[seat.index()]
}

fn describe_result(session: &Session, result: &GameResult) -> String {
    let winners: Vec<&str> = result
        .winners
        .iter()
        .map(|&seat| faction(session, seat))
        .collect();
    let standings: Vec<String> = result
        .standings
        .iter()
        .map(|s| {
            format!(
                "{}: {} objectives, {} worlds, {} units{}",
                faction(session, s.seat),
                s.objectives,
                s.worlds,
                s.units,
                if s.eliminated { ", eliminated" } else { "" }
            )
        })
        .collect();
    format!(
        "winner: {} ({:?}, round {})\n  {}",
        winners.join(" and "),
        result.reason,
        result.round,
        standings.join("\n  ")
    )
}

fn play(options: &Options) -> Result<(), String> {
    let content = content()?;
    let mut session = session(&content, options.seed, options)?;
    println!(
        "seed {}, {:?} setup: {}",
        options.seed,
        options.mode,
        options.table()
    );
    loop {
        let progress = session.step().map_err(|error| error.to_string())?;
        if !options.quiet {
            let board = session.game().state().board().clone();
            for event in session.take_public_events() {
                if let Some(line) = format::event(&board, &session, &event.kind) {
                    println!("{line}");
                }
            }
        }
        match progress {
            Progress::Applied { .. } => {}
            Progress::GameOver => break,
            Progress::WaitingForExternal(_) => unreachable!("only bots play"),
        }
    }
    let result = session.result().expect("finished game has a result");
    println!("{}", describe_result(&session, result));
    println!("{} commands", session.log().len());
    if let Some(path) = &options.save {
        let json = serde_json::to_string_pretty(&session.save()).expect("saves serialize");
        std::fs::write(path, json + "\n").map_err(|error| format!("{path}: {error}"))?;
        println!("saved to {path}");
    }
    Ok(())
}

#[derive(Debug, Default)]
struct Stats {
    games: u64,
    failures: Vec<(u64, String)>,
    wins: BTreeMap<String, u64>,
    shared: u64,
    rounds: u64,
    combats: u64,
    strikes: u64,
    eliminations: u64,
    commands: u64,
    reasons: BTreeMap<String, u64>,
}

/// Одна партия для прогона: итог, число боёв, ударов, выбываний и команд.
fn batch_game(
    content: &Arc<Content>,
    seed: u64,
    options: &Options,
) -> Result<(GameResult, Session, [u64; 3]), String> {
    let mut session = session(content, seed, options)?;
    let mut counts = [0u64; 3];
    loop {
        if options.check
            && let Err(errors) = invariants::check(session.game())
        {
            return Err(format!("invariants: {errors:?}"));
        }
        match session.step().map_err(|error| error.to_string())? {
            Progress::Applied { events, .. } => {
                for event in events {
                    match event.kind {
                        EventKind::CombatStarted { .. } => counts[0] += 1,
                        EventKind::OrbitalStrikeEnded { .. } => counts[1] += 1,
                        EventKind::PlayerEliminated { .. } => counts[2] += 1,
                        _ => {}
                    }
                }
            }
            Progress::GameOver => break,
            Progress::WaitingForExternal(_) => unreachable!("only bots play"),
        }
    }
    let result = session.result().cloned().ok_or("no result")?;
    Ok((result, session, counts))
}

fn per_game(total: u64, games: u64) -> String {
    if games == 0 {
        return "0".into();
    }
    // Целочисленно, с двумя знаками после запятой.
    let hundredths = total * 100 / games;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

fn batch(options: &Options) -> Result<(), String> {
    let content = content()?;
    let mut stats = Stats::default();
    for seed in options.seed..options.seed + options.games {
        let outcome = catch_unwind(AssertUnwindSafe(|| batch_game(&content, seed, options)))
            .unwrap_or_else(|panic| {
                let message = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                    .unwrap_or_default();
                Err(format!("panic: {message}"))
            });
        stats.games += 1;
        match outcome {
            Ok((result, session, [combats, strikes, eliminations])) => {
                if let [winner] = result.winners.as_slice() {
                    *stats
                        .wins
                        .entry(faction(&session, *winner).to_owned())
                        .or_default() += 1;
                } else {
                    stats.shared += 1;
                }
                let reason = match result.reason {
                    EndReason::Objectives => "objectives",
                    EndReason::LastStanding => "elimination of the opponents",
                    EndReason::Elimination => "all lost their worlds at once",
                    EndReason::RoundLimit => "after round 8",
                };
                *stats.reasons.entry(reason.into()).or_default() += 1;
                stats.rounds += u64::from(result.round);
                stats.combats += combats;
                stats.strikes += strikes;
                stats.eliminations += eliminations;
                stats.commands += session.log().len() as u64;
            }
            Err(error) => stats.failures.push((seed, error)),
        }
    }
    let finished = stats.games - stats.failures.len() as u64;
    println!(
        "{} games, seeds {}..{}, {:?} setup: {}",
        stats.games,
        options.seed,
        options.seed + options.games,
        options.mode,
        options.table()
    );
    println!("wins:");
    for name in &options.factions {
        let wins = stats.wins.get(name.as_str()).copied().unwrap_or(0);
        println!("  {name}: {wins} ({}%)", per_game(wins * 100, finished));
    }
    println!("  shared: {}", stats.shared);
    println!("game ends:");
    for (reason, count) in &stats.reasons {
        println!("  {reason}: {count}");
    }
    println!("average rounds: {}", per_game(stats.rounds, finished));
    println!("combats per game: {}", per_game(stats.combats, finished));
    println!(
        "orbital strikes per game: {}",
        per_game(stats.strikes, finished)
    );
    println!("eliminations: {}", stats.eliminations);
    println!("commands per game: {}", per_game(stats.commands, finished));
    println!("failures: {}", stats.failures.len());
    for (seed, error) in stats.failures.iter().take(10) {
        println!("  seed {seed}: {error}");
    }
    if stats.failures.is_empty() {
        Ok(())
    } else {
        Err(format!("{} games failed", stats.failures.len()))
    }
}

fn replay_file(path: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    // Сохранение сетевой партии (`stars serve --save`) несёт сохранение ядра в поле `game`.
    let mut value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))?;
    if value.get("game").is_some_and(serde_json::Value::is_object) {
        value = value["game"].take();
    }
    let save: SaveGame =
        serde_json::from_value(value).map_err(|error| format!("{path}: {error}"))?;
    if save.core_version != stars_core::VERSION {
        println!(
            "note: saved by core {}, this is {}",
            save.core_version,
            stars_core::VERSION
        );
    }
    let game = replay(content()?, &save).map_err(|error| error.to_string())?;
    println!(
        "replayed {} commands, state hash {} matches",
        save.commands.len(),
        save.state_hash
    );
    match game.result() {
        Some(result) => {
            let winners: Vec<&str> = result
                .winners
                .iter()
                .map(|seat| save.config.factions[seat.index()].as_str())
                .collect();
            println!(
                "finished: {} ({:?}, round {})",
                winners.join(" and "),
                result.reason,
                result.round
            );
        }
        None => println!("the game is still in progress"),
    }
    Ok(())
}

fn run_tournament(args: &[&str]) -> Result<(), String> {
    let mut config = tournament::Tournament {
        seed: 1,
        seeds: 2,
        players: 2,
        bots: BotKind::LEVELS.to_vec(),
        factions: FACTIONS.iter().map(|&f| f.to_owned()).collect(),
        modes: vec![SetupMode::Preset],
        check: false,
    };
    let mut csv_path = None;
    let mut json_path = None;
    let mut quiet = false;
    let mut rest = args.iter();
    while let Some(&flag) = rest.next() {
        let mut value = || {
            rest.next()
                .copied()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--seed" => config.seed = value()?.parse().map_err(|_| "bad --seed")?,
            "--seeds" => config.seeds = value()?.parse().map_err(|_| "bad --seeds")?,
            "--players" => config.players = value()?.parse().map_err(|_| "bad --players")?,
            "--bots" => {
                config.bots = value()?
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()?;
            }
            "--factions" => {
                config.factions = value()?.split(',').map(str::to_owned).collect();
            }
            "--setup" => {
                config.modes = match value()? {
                    "preset" => vec![SetupMode::Preset],
                    "full" => vec![SetupMode::Full],
                    "both" => vec![SetupMode::Preset, SetupMode::Full],
                    other => return Err(format!("unknown setup {other}")),
                };
            }
            "--csv" => csv_path = Some(value()?.to_owned()),
            "--json" => json_path = Some(value()?.to_owned()),
            "--check" => config.check = true,
            "--quiet" => quiet = true,
            other => return Err(format!("unknown option {other}")),
        }
    }
    if !(2..=4).contains(&config.players) {
        return Err("--players takes 2 to 4".into());
    }
    if config.factions.len() < config.players {
        return Err("--factions names fewer factions than players".into());
    }
    if config.bots.is_empty() {
        return Err("--bots names no bots".into());
    }
    let content = content()?;
    let total = config.games();
    eprintln!("tournament: {total} games");
    let mut done = 0;
    let records = config.run(&content, |record| {
        done += 1;
        if !quiet {
            let line = match &record.outcome {
                Ok(o) => {
                    let winners: Vec<String> = o
                        .winners
                        .iter()
                        .map(|s| {
                            format!(
                                "{} ({})",
                                record.bots[s.index()],
                                record.factions[s.index()]
                            )
                        })
                        .collect();
                    format!("won by {} in round {}", winners.join(" and "), o.round)
                }
                Err(error) => format!("FAILED: {error}"),
            };
            eprintln!("[{done}/{total}] seed {}: {line}", record.seed);
        }
    });
    let summary = tournament::Summary::new(&records);
    print!("{}", summary.text());
    if let Some(path) = csv_path {
        std::fs::write(&path, tournament::csv(&records)).map_err(|e| format!("{path}: {e}"))?;
    }
    if let Some(path) = json_path {
        let text = serde_json::to_string_pretty(&summary.json()).expect("summary serializes");
        std::fs::write(&path, text + "\n").map_err(|e| format!("{path}: {e}"))?;
    }
    if summary.failures() == 0 {
        Ok(())
    } else {
        Err(format!("{} games failed", summary.failures()))
    }
}
