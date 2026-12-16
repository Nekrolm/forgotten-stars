//! Партии целиком через открытый интерфейс ядра: запрос решения, команда, события, вид.
//!
//! Игроков заменяет случайный выбор из допустимых вариантов. Пока бой, обновление и победа
//! стоят заглушками, партия идёт восемь раундов и заканчивается без победителя.

use std::sync::Arc;

use stars_core::content::Content;
use stars_core::economy::{AssetKind, MAX_ASSETS_PER_KIND, MAX_MATERIEL};
use stars_core::event::visible_to;
use stars_core::modifiers::unit_capacity;
use stars_core::pieces::AreaStatus;
use stars_core::player::Seat;
use stars_core::rng::Rng;
use stars_core::view::GameView;
use stars_core::{Command, DecisionKind, Event, Game, GameConfig, Pending};

fn content() -> Arc<Content> {
    Arc::new(Content::builtin().expect("builtin content"))
}

fn config(seed: u64) -> GameConfig {
    GameConfig {
        seed,
        setup: "duel".into(),
        factions: vec!["wardens".into(), "choir".into()],
        first_player: None,
    }
}

/// Сыграть партию случайными ходами. Возвращает журнал команд и все события.
fn random_game(seed: u64, mut check: impl FnMut(&Game)) -> (Vec<(Seat, Command)>, Vec<Event>) {
    let (mut game, mut events) = Game::start(content(), &config(seed)).expect("game starts");
    let mut chooser = Rng::from_seed(seed ^ 0x5eed);
    let mut log = Vec::new();
    for _ in 0..20_000 {
        let Pending::Decisions(requests) = game.pending() else {
            return (log, events);
        };
        check(&game);
        // При нескольких запросах отвечает любой из игроков.
        let pick = chooser.below(u32::try_from(requests.len()).unwrap()) as usize;
        let request = &requests[pick];
        let index = chooser.below(u32::try_from(request.options.len()).unwrap()) as usize;
        let command = request.options[index].clone();
        events.extend(
            game.apply(request.seat, command.clone())
                .expect("listed option is legal"),
        );
        log.push((request.seat, command));
    }
    panic!("game did not finish");
}

/// Инварианты, которые держатся между приказами.
fn invariants(game: &Game) {
    let state = game.state();
    for player in state.players() {
        assert!(player.materiel.amount() <= MAX_MATERIEL);
        for kind in AssetKind::ALL {
            assert!(player.assets.count(kind) <= MAX_ASSETS_PER_KIND);
        }
    }
    let Pending::Decisions(requests) = game.pending() else {
        return;
    };
    let between_orders = requests.iter().all(|r| {
        matches!(
            r.kind,
            DecisionKind::PlaceOrder { .. } | DecisionKind::RevealOrder
        )
    });
    if !between_orders {
        return;
    }
    for area in state.board().areas() {
        for player in state.players() {
            let seat = player.seat;
            assert_ne!(state.pieces().status(area.id, seat), AreaStatus::Contested);
            let count = state.pieces().unit_count(seat, area.id);
            assert!(count <= usize::from(unit_capacity(state, seat, area.id)));
        }
        for unit in state.pieces().units_in(area.id) {
            assert_eq!(
                area.is_void(),
                unit.class == stars_core::pieces::UnitClass::Ship
            );
        }
    }
}

#[test]
fn random_games_run_eight_rounds_and_keep_invariants() {
    for seed in 0..20 {
        let (log, events) = random_game(seed, invariants);
        assert!(!log.is_empty());
        let rounds = events
            .iter()
            .filter(|e| matches!(e.kind, stars_core::EventKind::RoundEnded { .. }))
            .count();
        assert_eq!(rounds, 8, "seed {seed}");
    }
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
