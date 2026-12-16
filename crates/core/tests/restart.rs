//! Начать приказ заново: перемещения и покупки приказа отменяются, пока приказ не дошёл
//! до боя, удара или конца.

use std::sync::Arc;

use stars_core::content::Content;
use stars_core::rng::Rng;
use stars_core::session::{Controller, Session, SessionError, state_hash};
use stars_core::{Command, DecisionKind, DecisionRequest, EventKind, GameConfig, Pending};

fn content() -> Arc<Content> {
    Arc::new(Content::builtin().expect("builtin content"))
}

fn session(seed: u64) -> Session {
    Session::start(
        content(),
        GameConfig::new(seed, "duel", &["wardens", "choir"]),
        vec![Controller::External, Controller::External],
    )
    .expect("duel starts")
}

fn first_request(session: &Session) -> Option<DecisionRequest> {
    match session.game().pending() {
        Pending::Decisions(requests) => requests.first().cloned(),
        Pending::GameOver => None,
    }
}

fn is_step(request: &DecisionRequest) -> bool {
    matches!(
        request.kind,
        DecisionKind::MoveShips { .. }
            | DecisionKind::MoveGroundUnits { .. }
            | DecisionKind::DeployUnits { .. }
            | DecisionKind::DeployStructure { .. }
    )
}

/// Играть случайными вариантами, всегда исполняя приказы, пока не начнётся шаг
/// перемещения или покупки. Возвращает этот запрос.
fn play_until_step(session: &mut Session, rng: &mut Rng) -> Option<DecisionRequest> {
    for _ in 0..5000 {
        let request = first_request(session)?;
        if is_step(&request) {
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

#[test]
fn moves_and_purchases_of_an_order_can_be_undone() {
    let mut restarted = 0;
    for seed in 0..6 {
        let mut session = session(seed);
        let mut rng = Rng::from_seed(seed);
        while let Some(request) = play_until_step(&mut session, &mut rng) {
            let seat = request.seat;
            // В начале приказа отменять нечего.
            assert!(!session.can_restart_order(seat));
            let start_hash = state_hash(session.game().state());
            let start_log = session.log().len();
            // Ход или покупка, если есть, иначе «готово».
            let command = request.options[0].clone();
            session.submit(seat, command).unwrap();
            let after = first_request(&session);
            let still_in_step = after
                .as_ref()
                .is_some_and(|after| after.seat == seat && is_step(after));
            assert_eq!(session.can_restart_order(seat), still_in_step);
            if still_in_step {
                assert!(!session.can_restart_order(stars_core::player::Seat(1 - seat.0)));
                let events = session.restart_order(seat).unwrap();
                assert!(matches!(
                    events[..],
                    [ref event] if matches!(event.kind, EventKind::OrderRestarted { seat: s, .. } if s == seat)
                ));
                assert_eq!(state_hash(session.game().state()), start_hash);
                assert_eq!(session.log().len(), start_log);
                assert_eq!(first_request(&session), Some(request.clone()));
                // Сохранение после отмены продолжается в то же положение.
                let save = session.save();
                let resumed = Session::resume(
                    content(),
                    &save,
                    vec![Controller::External, Controller::External],
                )
                .unwrap();
                assert_eq!(state_hash(resumed.game().state()), start_hash);
                restarted += 1;
            }
            // Дальше приказ заканчивается без покупок и перемещений; отмена остаётся
            // доступной, пока идут шаги приказа.
            while let Some(next) = first_request(&session).filter(|r| r.seat == seat && is_step(r))
            {
                session.submit(seat, Command::Done).unwrap();
                let still = first_request(&session).is_some_and(|r| r.seat == seat && is_step(&r));
                assert_eq!(
                    session.can_restart_order(seat),
                    still,
                    "after {:?}",
                    next.kind
                );
            }
        }
        assert!(session.is_finished());
    }
    assert!(restarted > 5, "only {restarted} restarts were tried");
}

#[test]
fn nothing_to_restart_outside_an_order() {
    let mut session = session(3);
    let request = first_request(&session).unwrap();
    assert!(!session.can_restart_order(request.seat));
    assert_eq!(
        session.restart_order(request.seat).unwrap_err(),
        SessionError::NothingToRestart
    );
}
