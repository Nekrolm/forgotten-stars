//! Сохранение и повтор партии.
//!
//! Эталонный повтор: `tests/data/golden-duel.json` — записанная партия ботов на все восемь
//! раундов (бои с боевыми картами и их решениями, подкрепления, отступление, орбитальные
//! удары, способность фракции, карты событий, покупка улучшений боя и приказа). Повтор журнала
//! обязан привести к тому же состоянию, что записано в отпечатке. Если правило меняется
//! намеренно и партия расходится, эталон перезаписывается командой
//! `cargo run -p stars-cli -- play --seed 19 --bots aggressive --quiet --save crates/core/tests/data/golden-duel.json`
//! и изменение объясняется в описании pull request. Если после перезаписи в партии не
//! осталось перечисленного, подбирается другое зерно. Последний раз эталоны перезаписаны,
//! когда диагональный ход шторма стал поворотом (трактовка 6).
//!
//! Второй эталон, `tests/data/golden-remnant-clans.json`, — партия Наследия против кланов
//! (бои с картами, переброс кубиков, жертва отряда, отступление, удары, замыслы, в том
//! числе перекладка приказа). Перезапись:
//! `cargo run -p stars-cli -- play --seed 372 --bots aggressive --factions remnant,clans --quiet --save crates/core/tests/data/golden-remnant-clans.json`
//!
//! Третий эталон, `tests/data/golden-four-full.json`, — партия четверых с полной процедурой
//! подготовки (раздача и выкладка систем, стартовые силы, цели и штормы игроками), боями
//! и выбыванием одного из игроков. Перезапись:
//! `cargo run -p stars-cli -- play --seed 59 --bots aggressive --players 4 --setup full --quiet --save crates/core/tests/data/golden-four-full.json`

use std::sync::Arc;

use stars_core::content::Content;
use stars_core::player::Seat;
use stars_core::session::{
    Controller, ReplayError, SAVE_FORMAT, SaveGame, Session, replay, state_hash,
};
use stars_core::victory::EndReason;
use stars_core::{Command, GameConfig, Pending};

const GOLDEN: &str = include_str!("data/golden-duel.json");
const GOLDEN_NEW_FACTIONS: &str = include_str!("data/golden-remnant-clans.json");
const GOLDEN_FOUR_FULL: &str = include_str!("data/golden-four-full.json");

fn content() -> Arc<Content> {
    Arc::new(Content::builtin().expect("builtin content"))
}

fn golden() -> SaveGame {
    serde_json::from_str(GOLDEN).expect("golden save parses")
}

#[test]
fn golden_replay_reaches_the_recorded_state() {
    let save = golden();
    assert_eq!(save.format, SAVE_FORMAT);
    let game = replay(content(), &save).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(game.pending(), Pending::GameOver);
    let result = game.result().expect("the recorded game is over");
    assert_eq!(result.winners, [Seat(0)]);
    assert_eq!(result.reason, EndReason::RoundLimit);
}

#[test]
fn golden_replay_of_the_new_factions_reaches_the_recorded_state() {
    let save: SaveGame = serde_json::from_str(GOLDEN_NEW_FACTIONS).expect("golden save parses");
    assert_eq!(save.config.factions, ["remnant", "clans"]);
    let game = replay(content(), &save).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(game.pending(), Pending::GameOver);
    let result = game.result().expect("the recorded game is over");
    assert_eq!(result.winners, [Seat(0)]);
    assert_eq!(result.reason, EndReason::RoundLimit);
}

#[test]
fn golden_replay_of_a_four_player_full_setup_reaches_the_recorded_state() {
    let save: SaveGame = serde_json::from_str(GOLDEN_FOUR_FULL).expect("golden save parses");
    assert_eq!(save.config.factions.len(), 4);
    assert_eq!(save.config.mode, stars_core::SetupMode::Full);
    let game = replay(content(), &save).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(game.pending(), Pending::GameOver);
    let result = game.result().expect("the recorded game is over");
    assert_eq!(result.winners, [Seat(3)]);
    assert_eq!(result.reason, EndReason::RoundLimit);
    // Наследие (третье место за столом) выбыло, остальные доиграли.
    let eliminated: Vec<bool> = result.standings.iter().map(|s| s.eliminated).collect();
    assert_eq!(eliminated, [false, false, true, false]);
    assert_eq!(game.state().board().systems().len(), 12);
    assert_eq!(game.state().board().storms().len(), 4);
}

#[test]
fn save_survives_json_round_trip() {
    let save = golden();
    let json = serde_json::to_string(&save).unwrap();
    let back: SaveGame = serde_json::from_str(&json).unwrap();
    assert_eq!(back, save);
}

#[test]
fn changed_hash_or_log_is_detected() {
    let mut save = golden();
    save.state_hash = "0000000000000000".into();
    assert!(matches!(
        replay(content(), &save),
        Err(ReplayError::HashMismatch { .. })
    ));

    let mut save = golden();
    save.commands[0].command = Command::Done;
    assert!(matches!(
        replay(content(), &save),
        Err(ReplayError::IllegalCommand { index: 0, .. })
    ));

    // Повтор с другим зерном расходится с журналом или с отпечатком.
    let mut save = golden();
    save.config.seed += 1;
    assert!(replay(content(), &save).is_err());

    let mut save = golden();
    save.format += 1;
    assert!(matches!(
        replay(content(), &save),
        Err(ReplayError::UnsupportedFormat(_))
    ));
}

#[test]
fn session_saves_mid_game_and_resumes_to_the_same_state() {
    let config = GameConfig::new(4, "duel", &["wardens", "choir"]);
    let mut session = Session::start(
        content(),
        config,
        vec![Controller::External, Controller::External],
    )
    .unwrap();
    // Внешние участники отвечают первым вариантом.
    for _ in 0..60 {
        let request = session.game().pending().requests()[0].clone();
        session
            .submit(request.seat, request.options[0].clone())
            .unwrap();
    }
    let save = session.save();
    assert_eq!(save.commands.len(), 60);
    let resumed = Session::resume(
        content(),
        &save,
        vec![Controller::External, Controller::External],
    )
    .unwrap();
    assert_eq!(
        state_hash(resumed.game().state()),
        state_hash(session.game().state())
    );
    assert_eq!(resumed.game().pending(), session.game().pending());
    assert_eq!(resumed.log(), session.log());
}

#[test]
fn session_distributes_only_visible_events() {
    let config = GameConfig::new(9, "duel", &["wardens", "choir"]);
    let mut session = Session::start(
        content(),
        config,
        vec![Controller::External, Controller::External],
    )
    .unwrap();
    // События подготовки достаются всем.
    let start = session.take_events(Seat(0));
    assert_eq!(start, session.take_events(Seat(1)));
    assert!(!start.is_empty());
    let request = session.game().pending().requests()[0].clone();
    let all = session
        .submit(request.seat, request.options[0].clone())
        .unwrap();
    let own = session.take_events(request.seat);
    let other = session.take_events(Seat(1 - request.seat.0));
    // Своё личное событие о приказе видит только тот, кто его положил.
    assert!(own.len() > other.len());
    assert!(other.iter().all(|e| all.contains(e)));
    assert!(session.take_events(request.seat).is_empty());
    // Внешних участников сессия не торопит.
    assert!(matches!(
        session.step(),
        Ok(stars_core::session::Progress::WaitingForExternal(_))
    ));
}

#[test]
fn session_rejects_wrong_number_of_participants() {
    let config = GameConfig::new(1, "duel", &["wardens", "choir"]);
    assert!(Session::start(content(), config, vec![Controller::External]).is_err());
}

/// Поля команды не совпадают с полями записи журнала: команда с местом-целью
/// (`choose_player`) записывается и читается обратно.
#[test]
fn a_logged_command_with_a_target_seat_round_trips() {
    use stars_core::session::LoggedCommand;
    let logged = LoggedCommand {
        seat: Seat(2),
        command: Command::ChoosePlayer { seat: Seat(3) },
    };
    let json = serde_json::to_string(&logged).unwrap();
    assert_eq!(json, r#"{"seat":2,"command":"choose_player","player":3}"#);
    assert_eq!(
        serde_json::from_str::<LoggedCommand>(&json).unwrap(),
        logged
    );
}
