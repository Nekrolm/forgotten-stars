//! Партии на троих и четверых: порядок хода, бой двух игроков из нескольких, выбывание,
//! цели и разбивка равенства, эффекты, выбирающие соперника, отмена хода шторма.
//!
//! Раскладка `trio` (поле 3×3) и `quartet` (поле 4×3) описаны в `content/setups.toml`.

use crate::decision::{Command, DecisionKind, Pending};
use crate::economy::AssetKind;
use crate::event::EventKind;
use crate::orders::OrderKind;
use crate::pieces::UnitClass;
use crate::player::Seat;
use crate::state::ObjectiveToken;
use crate::testkit::{Scenario, kinds};
use crate::victory::EndReason;

const TRIO: [&str; 3] = ["wardens", "choir", "remnant"];
const FOUR: [&str; 4] = ["wardens", "choir", "remnant", "clans"];

/// Убрать у игрока все наземные отряды и постройки.
fn strand(scenario: &mut Scenario, seat: Seat) {
    let state = scenario.state_mut();
    let units: Vec<_> = state
        .pieces
        .units()
        .filter(|u| u.owner == seat && u.class == UnitClass::Ground)
        .map(|u| u.id)
        .collect();
    for unit in units {
        state.pieces.remove_unit(unit);
    }
    let structures: Vec<_> = state.pieces.structures_of(seat).map(|s| s.id).collect();
    for structure in structures {
        state.pieces.remove_structure(structure);
    }
}

fn home(scenario: &Scenario, seat: Seat) -> crate::board::SystemId {
    let faction = scenario.state().player(seat).faction.clone();
    scenario.system(&format!("home-{faction}"))
}

#[test]
fn planning_goes_round_the_table_from_the_first_player() {
    let mut scenario = Scenario::preset(&FOUR);
    let mut seen = Vec::new();
    for _ in 0..8 {
        let request = scenario.pending().requests()[0].clone();
        assert!(matches!(request.kind, DecisionKind::PlaceOrder { .. }));
        seen.push(request.seat);
        scenario.play(request.seat, request.options[0].clone());
    }
    let order: Vec<Seat> = (0..4).map(Seat).collect();
    assert_eq!(seen[..4], order[..]);
    assert_eq!(seen[4..], order[..]);
}

#[test]
fn a_player_out_of_three_is_eliminated_and_the_others_play_on() {
    let mut scenario = Scenario::preset(&TRIO);
    strand(&mut scenario, Seat(1));
    let wardens = home(&scenario, Seat(0));
    let choir = home(&scenario, Seat(1));
    let remnant = home(&scenario, Seat(2));
    scenario.start_operations(
        Seat(0),
        &[
            (Seat(1), choir, OrderKind::Dominate),
            (Seat(2), remnant, OrderKind::Strategize),
            (Seat(0), wardens, OrderKind::Strategize),
        ],
    );
    let mut events = kinds(&scenario.play(Seat(0), Command::RevealOrder { system: wardens }));
    while scenario.awaits(Seat(0), |k| matches!(k, DecisionKind::BuyUpgrades { .. })) {
        events.extend(kinds(&scenario.play(Seat(0), Command::Done)));
    }
    assert!(events.contains(&EventKind::PlayerEliminated { seat: Seat(1) }));
    // Партия идёт дальше: ход переходит к третьему игроку, приказы выбывшего сняты.
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::GameEnded { .. }))
    );
    assert!(scenario.awaits(Seat(2), |k| matches!(k, DecisionKind::RevealOrder)));
    assert!(
        scenario
            .state()
            .orders()
            .iter()
            .all(|(_, stack)| stack.iter().all(|t| t.owner != Seat(1)))
    );
    assert_eq!(scenario.state().turn_order(), [Seat(0), Seat(2)]);
    // Вид партии называет порядок хода сам: клиент его не выводит.
    assert_eq!(scenario.game.view(Seat(2)).turn_order, [Seat(0), Seat(2)]);
    assert!(
        scenario
            .state()
            .pieces()
            .units()
            .all(|unit| unit.owner != Seat(1))
    );
}

#[test]
fn the_last_of_three_wins_when_both_others_are_out() {
    let mut scenario = Scenario::preset(&TRIO);
    strand(&mut scenario, Seat(1));
    strand(&mut scenario, Seat(2));
    let wardens = home(&scenario, Seat(0));
    let choir = home(&scenario, Seat(1));
    scenario.start_operations(
        Seat(0),
        &[
            (Seat(1), choir, OrderKind::Dominate),
            (Seat(0), wardens, OrderKind::Strategize),
        ],
    );
    scenario.play(Seat(0), Command::RevealOrder { system: wardens });
    while scenario.awaits(Seat(0), |k| matches!(k, DecisionKind::BuyUpgrades { .. })) {
        scenario.play(Seat(0), Command::Done);
    }
    assert_eq!(scenario.pending(), Pending::GameOver);
    let result = scenario.game.result().unwrap();
    assert_eq!(result.winners, [Seat(0)]);
    assert_eq!(result.reason, EndReason::LastStanding);
}

#[test]
fn four_players_need_four_objectives_to_win() {
    let mut scenario = Scenario::preset(&FOUR);
    let osselun = scenario.world("osselun");
    let state = scenario.state_mut();
    state.player_mut(Seat(0)).objectives_collected = 2;
    state.objectives.push(ObjectiveToken {
        owner: Seat(0),
        area: osselun,
    });
    let events = kinds(&scenario.start_refresh());
    assert!(events.contains(&EventKind::ObjectiveCollected {
        seat: Seat(0),
        area: osselun,
        total: 3
    }));
    // Трёх целей хватило бы на троих, но играют четверо.
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::GameEnded { .. }))
    );
    assert_eq!(crate::victory::objectives_to_win(scenario.state()), 4);

    let mut scenario = Scenario::preset(&FOUR);
    scenario
        .state_mut()
        .player_mut(Seat(0))
        .objectives_collected = 3;
    scenario.state_mut().objectives.push(ObjectiveToken {
        owner: Seat(0),
        area: osselun,
    });
    scenario.start_refresh();
    let result = scenario.game.result().expect("the game is won");
    assert_eq!(result.winners, [Seat(0)]);
    assert_eq!(result.reason, EndReason::Objectives);
}

#[test]
fn simultaneous_winners_are_ranked_by_collected_objectives() {
    let mut scenario = Scenario::preset(&TRIO);
    let osselun = scenario.world("osselun");
    let saphrax = scenario.world("saphrax");
    let ghalmet = scenario.world("ghalmet");
    let state = scenario.state_mut();
    state.player_mut(Seat(0)).objectives_collected = 2;
    state.player_mut(Seat(1)).objectives_collected = 2;
    state.objectives.push(ObjectiveToken {
        owner: Seat(0),
        area: osselun,
    });
    for area in [saphrax, ghalmet] {
        state.objectives.push(ObjectiveToken {
            owner: Seat(1),
            area,
        });
    }
    // Мир Наследия достаётся Хору, чтобы тот собрал обе цели.
    let remnant_units: Vec<_> = state
        .pieces
        .units()
        .filter(|u| u.area == ghalmet)
        .map(|u| u.id)
        .collect();
    for unit in remnant_units {
        state.pieces.remove_unit(unit);
    }
    let structures: Vec<_> = state
        .pieces
        .structures()
        .filter(|s| s.area == ghalmet)
        .map(|s| s.id)
        .collect();
    for structure in structures {
        state.pieces.remove_structure(structure);
    }
    scenario.unit(Seat(1), "novice", ghalmet);
    scenario.start_refresh();
    let result = scenario.game.result().expect("both reached three");
    assert_eq!(result.reason, EndReason::Objectives);
    assert_eq!(result.winners, [Seat(1)]);
}

#[test]
fn a_combat_of_two_is_open_to_the_third_player_who_is_not_asked() {
    let mut scenario = Scenario::preset(&TRIO);
    scenario.state_mut().pieces = Default::default();
    let jurmund = scenario.world("jurmund");
    let undrel = scenario.world("undrel");
    let guard = scenario.unit(Seat(0), "plated_guard", jurmund);
    scenario.unit(Seat(1), "blade_cantor", undrel);
    // У всех свои миры, чтобы никто не выбыл.
    let ghalmet = scenario.world("ghalmet");
    scenario.unit(Seat(2), "glass_husk", ghalmet);
    let osselun = scenario.world("osselun");
    scenario.unit(Seat(0), "watcher", osselun);
    scenario.script_dice("ddddd");
    let events = kinds(&scenario.advance(Seat(0), undrel, &[guard]));
    assert!(events.contains(&EventKind::CombatStarted {
        area: undrel,
        attacker: Seat(0),
        defender: Seat(1)
    }));
    let view = scenario.game.view(Seat(2));
    let combat = view.combat.expect("the combat is shown to everyone");
    assert_eq!(
        (combat.attacker.seat, combat.defender.seat),
        (Seat(0), Seat(1))
    );
    assert!(combat.attacker.hand.is_none() && combat.defender.hand.is_none());
    assert!(combat.attacker.hand_size > 0);
    assert!(view.decision.is_none());
    // Участники боя видят свои руки.
    let attacker = scenario.game.view(Seat(0)).combat.unwrap().attacker;
    assert!(attacker.hand.is_some());
    assert!(scenario.pending().for_seat(Seat(2)).is_none());
}

#[test]
fn shakedown_picks_a_victim_among_the_opponents_still_in_the_game() {
    let factions = ["clans", "choir", "remnant"];
    let mut scenario = Scenario::preset(&factions);
    let clans = Seat(0);
    super::schemes::to_ability_prepared(&mut scenario, clans, &["shakedown"], |scenario| {
        for seat in [Seat(1), Seat(2)] {
            scenario.state_mut().player_mut(seat).assets = Default::default();
        }
        scenario.give(Seat(1), AssetKind::Forge, 1);
        scenario.give(Seat(2), AssetKind::Cache, 1);
    });
    scenario.play(clans, Command::Execute);
    let request = scenario.request(clans);
    assert_eq!(request.kind, DecisionKind::ChoosePlayer);
    assert_eq!(
        request.options,
        [
            Command::ChoosePlayer { seat: Seat(1) },
            Command::ChoosePlayer { seat: Seat(2) }
        ]
    );
    scenario.play(clans, Command::ChoosePlayer { seat: Seat(2) });
    let request = scenario.request(Seat(2));
    assert_eq!(request.kind, DecisionKind::LoseAsset { by: clans });

    // Выбывший с жетонами в выбор не попадает: остаётся один соперник, его не спрашивают.
    let mut scenario = Scenario::preset(&factions);
    super::schemes::to_ability_prepared(&mut scenario, clans, &["shakedown"], |scenario| {
        scenario.give(Seat(1), AssetKind::Forge, 1);
        scenario.give(Seat(2), AssetKind::Cache, 1);
        strand(scenario, Seat(2));
        let ships: Vec<_> = scenario
            .state()
            .pieces()
            .units()
            .filter(|u| u.owner == Seat(2))
            .map(|u| u.id)
            .collect();
        for ship in ships {
            scenario.state_mut().pieces.remove_unit(ship);
        }
        scenario.state_mut().round.eliminate(Seat(2));
    });
    scenario.play(clans, Command::Execute);
    assert!(scenario.awaits(Seat(1), |k| matches!(k, DecisionKind::LoseAsset { .. })));
}

/// Шаг событий: отвечать первыми вариантами, пока не попросят замысел; вернуть, кто
/// последним выбирал ход шторма перед вопросом.
fn to_storm_turn(scenario: &mut Scenario, holder: Seat) -> Option<Seat> {
    let mut mover = None;
    loop {
        let request = scenario.pending().requests().first().cloned()?;
        match request.kind {
            DecisionKind::PlaceOrder { .. } => return None,
            DecisionKind::UseScheme { .. } if request.seat == holder => return mover,
            DecisionKind::MoveStorm { .. } => mover = Some(request.seat),
            _ => {}
        }
        let command = if request.options.contains(&Command::Done)
            && !matches!(request.kind, DecisionKind::MoveStorm { .. })
        {
            Command::Done
        } else {
            request.options[0].clone()
        };
        scenario.play(request.seat, command);
    }
}

#[test]
fn any_other_player_moving_a_storm_can_be_answered_by_the_storm_turn() {
    let mut scenario = Scenario::preset(&TRIO);
    super::schemes::give_scheme(&mut scenario, Seat(1), "storm_turn");
    scenario.start_refresh();
    // Первым двигает шторм игрок места 0, Хор отказывается; затем свой ход Хора без вопроса;
    // затем ход Наследия, и Хор отменяет его.
    let mover = to_storm_turn(&mut scenario, Seat(1)).expect("asked about seat 0");
    assert_eq!(mover, Seat(0));
    scenario.play(Seat(1), Command::Done);
    let mover = to_storm_turn(&mut scenario, Seat(1)).expect("asked about seat 2");
    assert_eq!(mover, Seat(2));
    let events = kinds(&scenario.play(Seat(1), Command::Execute));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::StormMoveCancelled { seat: Seat(2), .. }))
    );
    assert!(scenario.awaits(Seat(1), |k| matches!(k, DecisionKind::MoveStorm { .. })));
}

#[test]
fn an_eliminated_player_keeps_no_say_over_storms() {
    let mut scenario = Scenario::preset(&TRIO);
    super::schemes::give_scheme(&mut scenario, Seat(1), "storm_turn");
    let units: Vec<_> = scenario
        .state()
        .pieces()
        .units()
        .filter(|u| u.owner == Seat(1))
        .map(|u| u.id)
        .collect();
    for unit in units {
        scenario.state_mut().pieces.remove_unit(unit);
    }
    strand(&mut scenario, Seat(1));
    scenario.state_mut().round.eliminate(Seat(1));
    scenario.start_refresh();
    assert_eq!(to_storm_turn(&mut scenario, Seat(1)), None);
}

#[test]
fn the_first_player_token_passes_left_round_the_table_of_four() {
    let mut scenario = Scenario::preset(&FOUR);
    scenario.start_refresh();
    let events = kinds(&scenario.finish_refresh());
    assert!(events.contains(&EventKind::FirstPlayerPassed { seat: Seat(1) }));
    let request = scenario.pending().requests()[0].clone();
    assert_eq!(request.seat, Seat(1));
    let view = scenario.game.view(Seat(0));
    assert_eq!(view.first_player, Seat(1));
    assert_eq!(view.turn_order, [Seat(1), Seat(2), Seat(3), Seat(0)]);
}
