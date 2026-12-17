//! Отмена своих действий по одному: выкладка при подготовке поля, перемещения и покупки
//! приказа. Отменить можно, пока партия ждёт того же игрока в том же круге шагов;
//! действие, после которого отменять нечего, сессия называет заранее.

use std::sync::Arc;

use stars_core::content::Content;
use stars_core::player::Seat;
use stars_core::rng::Rng;
use stars_core::session::{Controller, Participant, Session, SessionError, state_hash};
use stars_core::view::GameView;
use stars_core::{Command, DecisionKind, DecisionRequest, EventKind, GameConfig, Pending};

fn content() -> Arc<Content> {
    Arc::new(Content::builtin().expect("builtin content"))
}

fn duel(seed: u64) -> Session {
    Session::start(
        content(),
        GameConfig::new(seed, "duel", &["wardens", "choir"]),
        vec![Controller::External, Controller::External],
    )
    .expect("duel starts")
}

fn full(seed: u64) -> Session {
    Session::start(
        content(),
        GameConfig::full(seed, &["wardens", "choir"]),
        vec![Controller::External, Controller::External],
    )
    .expect("full setup starts")
}

fn first_request(session: &Session) -> Option<DecisionRequest> {
    match session.game().pending() {
        Pending::Decisions(requests) => requests.first().cloned(),
        Pending::GameOver => None,
    }
}

fn is_order_step(request: &DecisionRequest) -> bool {
    matches!(
        request.kind,
        DecisionKind::MoveShips { .. }
            | DecisionKind::MoveGroundUnits { .. }
            | DecisionKind::DeployUnits { .. }
            | DecisionKind::DeployStructure { .. }
    )
}

fn is_setup_step(request: &DecisionRequest) -> bool {
    matches!(
        request.kind,
        DecisionKind::SetupTile { .. }
            | DecisionKind::SetupCell { .. }
            | DecisionKind::SetupOrientation { .. }
            | DecisionKind::SetupForces { .. }
            | DecisionKind::SetupObjective { .. }
            | DecisionKind::SetupStorm
    )
}

/// Играть случайными вариантами, всегда исполняя приказы, пока запрос не подойдёт.
fn play_until(
    session: &mut Session,
    rng: &mut Rng,
    wanted: impl Fn(&DecisionRequest) -> bool,
) -> Option<DecisionRequest> {
    for _ in 0..5000 {
        let request = first_request(session)?;
        if wanted(&request) {
            return Some(request);
        }
        let command = if request.options.contains(&Command::Execute) {
            Command::Execute
        } else {
            let index = rng.below(u32::try_from(request.options.len()).unwrap());
            request.options[index as usize].clone()
        };
        session.submit(request.seat, command).unwrap();
    }
    None
}

/// Первый вариант, кроме «готово», если такой есть.
fn action(request: &DecisionRequest) -> Option<Command> {
    request
        .options
        .iter()
        .find(|c| **c != Command::Done)
        .cloned()
}

#[test]
fn moves_and_purchases_are_undone_one_at_a_time() {
    let mut undone = 0;
    let mut deepest = 0;
    for seed in 0..6 {
        let mut session = duel(seed);
        let mut rng = Rng::from_seed(seed);
        while let Some(start) = play_until(&mut session, &mut rng, is_order_step) {
            let seat = start.seat;
            assert!(!session.can_undo(seat), "nothing was done by this order");
            // Действия приказа одно за другим: помним положение перед каждым.
            let mut trail = Vec::new();
            while let Some(request) =
                first_request(&session).filter(|r| r.seat == seat && is_order_step(r))
            {
                let Some(command) = action(&request) else {
                    break;
                };
                if session
                    .final_options(seat)
                    .contains(&request.options.iter().position(|c| *c == command).unwrap())
                    || trail.len() >= 4
                {
                    break;
                }
                trail.push((
                    state_hash(session.game().state()),
                    session.log().len(),
                    request,
                ));
                session.submit(seat, command).unwrap();
                assert!(session.can_undo(seat));
                assert!(!session.can_undo(Seat(1 - seat.0)));
            }
            deepest = deepest.max(trail.len());
            // И обратно, по одному шагу.
            while let Some((hash, log_len, request)) = trail.pop() {
                let events = session.undo(seat).unwrap();
                assert!(matches!(
                    events[..],
                    [ref event] if event.kind == EventKind::StepUndone { seat }
                ));
                assert_eq!(state_hash(session.game().state()), hash);
                assert_eq!(session.log().len(), log_len);
                assert_eq!(first_request(&session), Some(request));
                undone += 1;
            }
            assert!(!session.can_undo(seat));
            assert_eq!(session.undo(seat).unwrap_err(), SessionError::NothingToUndo);
            // Сохранение после отмен продолжается в то же положение.
            let resumed = Session::resume(
                content(),
                &session.save(),
                vec![Controller::External, Controller::External],
            )
            .unwrap();
            assert_eq!(
                state_hash(resumed.game().state()),
                state_hash(session.game().state())
            );
            // Приказ заканчивается без покупок и перемещений.
            while first_request(&session).is_some_and(|r| r.seat == seat && is_order_step(&r)) {
                session.submit(seat, Command::Done).unwrap();
            }
        }
        assert!(session.is_finished());
    }
    assert!(undone > 20, "only {undone} actions were undone");
    assert!(deepest >= 3, "the longest trail was {deepest}");
}

#[test]
fn a_setup_turn_is_undone_back_to_the_choice_of_the_system() {
    let mut session = full(4);
    let start = first_request(&session).unwrap();
    let seat = start.seat;
    assert!(matches!(start.kind, DecisionKind::SetupTile { number: 1 }));
    let start_hash = state_hash(session.game().state());
    // Выложить систему и выставить всё, что предлагают, пока ход не станет последним.
    let mut steps = 0;
    let mut kinds = Vec::new();
    loop {
        let request = first_request(&session).unwrap();
        assert_eq!(request.seat, seat);
        assert!(is_setup_step(&request));
        let last = request.options.len() - 1;
        let pick = if matches!(request.kind, DecisionKind::SetupForces { .. }) {
            0
        } else {
            last.min(1)
        };
        if session.final_options(seat).contains(&pick) || request.options[pick] == Command::Done {
            break;
        }
        kinds.push(request.kind.clone());
        session.submit(seat, request.options[pick].clone()).unwrap();
        steps += 1;
        assert!(session.can_undo(seat));
    }
    // Система, клетка не спрашивается (первая), сторона, фигуры стартовых сил.
    assert!(steps >= 4, "only {steps} steps: {kinds:?}");
    assert!(!session.game().state().board().systems().is_empty());
    for _ in 0..steps {
        session.undo(seat).unwrap();
    }
    assert!(!session.can_undo(seat));
    assert_eq!(state_hash(session.game().state()), start_hash);
    assert!(session.log().is_empty());
    assert_eq!(first_request(&session), Some(start));
    // Передумал: теперь другая система с руки.
    let request = first_request(&session).unwrap();
    session.submit(seat, request.options[2].clone()).unwrap();
    assert!(session.can_undo(seat));
}

#[test]
fn the_action_that_passes_the_turn_is_named_in_advance_and_cannot_be_undone() {
    let mut checked = 0;
    for seed in 0..4 {
        let mut session = full(seed);
        let mut rng = Rng::from_seed(seed);
        for _ in 0..400 {
            let Some(request) = first_request(&session) else {
                break;
            };
            let seat = request.seat;
            let finals = session.final_options(seat);
            if !is_setup_step(&request) && !is_order_step(&request) {
                assert!(finals.is_empty(), "{:?}", request.kind);
            }
            let index = rng.below(u32::try_from(request.options.len()).unwrap()) as usize;
            let command = request.options[index].clone();
            session.submit(seat, command.clone()).unwrap();
            if finals.contains(&index) {
                assert_ne!(command, Command::Done);
                assert!(!session.can_undo(seat), "{:?} was final", request.kind);
                checked += 1;
            } else if (is_setup_step(&request) || is_order_step(&request))
                && command != Command::Done
            {
                assert!(session.can_undo(seat), "{:?} was not final", request.kind);
            }
        }
    }
    assert!(checked > 10, "only {checked} final actions were met");
}

/// Отвечает первым вариантом.
struct First;

impl Participant for First {
    fn decide(&mut self, request: &DecisionRequest, _view: &GameView) -> Command {
        request.options[0].clone()
    }
}

#[test]
fn bots_have_nothing_to_undo_and_their_moves_close_the_players_trail() {
    let mut session = Session::start(
        content(),
        GameConfig::full(2, &["wardens", "choir"]),
        vec![Controller::External, Controller::Agent(Box::new(First))],
    )
    .unwrap();
    for _ in 0..200 {
        session.run().unwrap();
        let Some(request) = session.request(Seat(0)) else {
            break;
        };
        assert!(!session.can_undo(Seat(1)));
        assert!(session.final_options(Seat(1)).is_empty());
        // Отменить можно только своё и только посреди планового решения: если отмена
        // доступна, человек продолжает ход подготовки или приказ.
        if session.can_undo(Seat(0)) {
            assert!(is_setup_step(&request) || is_order_step(&request));
        }
        session.submit(Seat(0), request.options[0].clone()).unwrap();
        if session.request(Seat(0)).is_none() {
            assert!(!session.can_undo(Seat(0)));
        }
    }
}

#[test]
fn nothing_to_undo_at_the_start() {
    let mut session = duel(3);
    let request = first_request(&session).unwrap();
    assert!(!session.can_undo(request.seat));
    assert!(session.final_options(request.seat).is_empty());
    assert_eq!(
        session.undo(request.seat).unwrap_err(),
        SessionError::NothingToUndo
    );
}
