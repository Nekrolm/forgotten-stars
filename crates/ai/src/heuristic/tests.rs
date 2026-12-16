//! Тесты политик эвристического бота на собранных позициях.
//!
//! Позиция собирается из настоящего вида партии на двоих: фигуры и цели снимаются,
//! нужные ставятся вручную, владельцы областей пересчитываются. Запрос решения
//! собирается с нужными вариантами. Бот решает на сложном уровне без случайной добавки.

use std::sync::Arc;

use stars_core::board::{AreaId, SystemId};
use stars_core::combat::Combatant;
use stars_core::content::Content;
use stars_core::orders::OrderKind;
use stars_core::pieces::{Structure, StructureId, StructureKind, Unit, UnitClass, UnitId};
use stars_core::player::Seat;
use stars_core::rng::Rng;
use stars_core::session::{Controller, Session};
use stars_core::state::ObjectiveToken;
use stars_core::view::GameView;
use stars_core::{Command, DecisionKind, DecisionRequest, GameConfig};

use super::combat::{self, Fighter, SideSpec};
use super::know::Know;
use super::{HeuristicBot, Level, Params};

const ME: Seat = Seat(0);
const ENEMY: Seat = Seat(1);

fn content() -> Arc<Content> {
    Arc::new(Content::builtin().unwrap())
}

/// Пустое поле партии Стражей (место 0) против Хора (место 1).
fn empty_view(content: &Arc<Content>) -> GameView {
    let config = GameConfig::new(1, "duel", &["wardens", "choir"]);
    let controllers = vec![Controller::External, Controller::External];
    let session = Session::start(content.clone(), config, controllers).unwrap();
    let mut view = session.view(ME);
    view.units.clear();
    view.structures.clear();
    view.objectives.clear();
    view.order_stacks.clear();
    for area in &mut view.areas {
        area.owners.clear();
    }
    view.round = 3;
    view.players[0].materiel = 6;
    view.players[1].materiel = 6;
    view
}

fn refresh(view: &mut GameView) {
    for index in 0..view.areas.len() {
        let id = view.areas[index].area;
        let mut owners: Vec<Seat> = view
            .units
            .iter()
            .filter(|u| u.area == id)
            .map(|u| u.owner)
            .chain(
                view.structures
                    .iter()
                    .filter(|s| s.area == id)
                    .map(|s| s.owner),
            )
            .collect();
        owners.sort();
        owners.dedup();
        view.areas[index].owners = owners;
    }
}

fn put(view: &mut GameView, owner: Seat, kind: &str, area: AreaId) -> UnitId {
    let id = UnitId(1000 + view.units.len() as u32);
    let class = if view.board.area(area).is_world() {
        UnitClass::Ground
    } else {
        UnitClass::Ship
    };
    view.units.push(Unit {
        id,
        owner,
        kind: kind.to_owned(),
        class,
        area,
        routed: false,
    });
    refresh(view);
    id
}

fn build(view: &mut GameView, owner: Seat, kind: StructureKind, area: AreaId) -> StructureId {
    let id = StructureId(5000 + view.structures.len() as u32);
    view.structures.push(Structure {
        id,
        owner,
        kind,
        area,
    });
    refresh(view);
    id
}

/// Два мира, соседние без шторма на границе: откуда и куда.
fn adjacent_worlds(view: &GameView) -> (AreaId, AreaId) {
    let board = &view.board;
    for area in board.areas() {
        if !area.is_world() {
            continue;
        }
        for link in board.links(area.id) {
            let open = link.border.is_none_or(|b| !board.has_storm(b));
            if open && board.area(link.to).is_world() {
                return (area.id, link.to);
            }
        }
    }
    panic!("no adjacent worlds in the layout");
}

fn params() -> Params {
    Params {
        noise: 0,
        ..Level::Hard.params()
    }
}

fn decide(
    content: &Content,
    view: &GameView,
    kind: DecisionKind,
    options: Vec<Command>,
) -> Command {
    let request = DecisionRequest {
        seat: ME,
        kind,
        options,
    };
    let mut view = view.clone();
    view.decision = Some(request.clone());
    HeuristicBot::decide_with(content, params(), Rng::from_seed(7), &request, &view)
}

fn system_of(view: &GameView, area: AreaId) -> SystemId {
    view.board.area(area).system
}

#[test]
fn takes_an_undefended_objective_world() {
    let content = content();
    let mut view = empty_view(&content);
    let (from, to) = adjacent_worlds(&view);
    let unit = put(&mut view, ME, "watcher", from);
    put(&mut view, ME, "watcher", from);
    view.objectives.push(ObjectiveToken {
        owner: ME,
        area: to,
    });
    let command = decide(
        &content,
        &view,
        DecisionKind::MoveGroundUnits {
            system: system_of(&view, to),
        },
        vec![Command::MoveUnit { unit, to }, Command::Done],
    );
    assert_eq!(command, Command::MoveUnit { unit, to });
}

#[test]
fn does_not_attack_one_against_four_into_a_bastion() {
    let content = content();
    let mut view = empty_view(&content);
    let (from, to) = adjacent_worlds(&view);
    let unit = put(&mut view, ME, "watcher", from);
    put(&mut view, ME, "watcher", from);
    for _ in 0..4 {
        put(&mut view, ENEMY, "blade_cantor", to);
    }
    build(&mut view, ENEMY, StructureKind::Bastion, to);
    let command = decide(
        &content,
        &view,
        DecisionKind::MoveGroundUnits {
            system: system_of(&view, to),
        },
        vec![Command::MoveUnit { unit, to }, Command::Done],
    );
    assert_eq!(command, Command::Done);
}

#[test]
fn attacks_a_weak_enemy_world_with_an_objective() {
    let content = content();
    let mut view = empty_view(&content);
    let (from, to) = adjacent_worlds(&view);
    let mut options = Vec::new();
    for kind in ["siege_ark", "siege_ark", "plated_guard"] {
        let unit = put(&mut view, ME, kind, from);
        options.push(Command::MoveUnit { unit, to });
    }
    // Свой мир отправления держит постройка: уход отрядов его не бросает.
    build(&mut view, ME, StructureKind::Factory, from);
    put(&mut view, ENEMY, "novice", to);
    view.objectives.push(ObjectiveToken {
        owner: ME,
        area: to,
    });
    options.push(Command::Done);
    let command = decide(
        &content,
        &view,
        DecisionKind::MoveGroundUnits {
            system: system_of(&view, to),
        },
        options,
    );
    assert!(
        matches!(command, Command::MoveUnit { to: t, .. } if t == to),
        "{command:?}"
    );
}

#[test]
fn does_not_abandon_a_held_objective_world() {
    let content = content();
    let mut view = empty_view(&content);
    let (from, to) = adjacent_worlds(&view);
    // Единственный отряд стоит на своём мире со своей целью; рядом ничья пустяковая земля.
    let unit = put(&mut view, ME, "watcher", from);
    view.objectives.push(ObjectiveToken {
        owner: ME,
        area: from,
    });
    let command = decide(
        &content,
        &view,
        DecisionKind::MoveGroundUnits {
            system: system_of(&view, to),
        },
        vec![Command::MoveUnit { unit, to }, Command::Done],
    );
    assert_eq!(command, Command::Done);
}

#[test]
fn buys_a_city_when_it_unlocks_a_command_level() {
    let content = content();
    let mut view = empty_view(&content);
    let (world, _) = adjacent_worlds(&view);
    put(&mut view, ME, "watcher", world);
    view.players[0].materiel = 5;
    let options = vec![
        Command::BuyStructure {
            structure: StructureKind::City,
            area: world,
            cache: false,
        },
        Command::BuyStructure {
            structure: StructureKind::Bastion,
            area: world,
            cache: false,
        },
        Command::Done,
    ];
    let command = decide(
        &content,
        &view,
        DecisionKind::DeployStructure {
            system: system_of(&view, world),
            offers: Vec::new(),
        },
        options,
    );
    assert!(
        matches!(
            command,
            Command::BuyStructure {
                structure: StructureKind::City,
                ..
            }
        ),
        "{command:?}"
    );
}

#[test]
fn spends_materiel_on_units_at_a_factory() {
    let content = content();
    let mut view = empty_view(&content);
    let (world, _) = adjacent_worlds(&view);
    put(&mut view, ME, "watcher", world);
    build(&mut view, ME, StructureKind::Factory, world);
    view.players[0].materiel = 4;
    let buy = Command::BuyUnit {
        unit: "watcher".into(),
        area: world,
        cache: false,
        forge_for_level: false,
        scheme: false,
    };
    let command = decide(
        &content,
        &view,
        DecisionKind::DeployUnits {
            system: system_of(&view, world),
            remaining: 2,
            offers: Vec::new(),
        },
        vec![buy.clone(), Command::Done],
    );
    assert_eq!(command, buy);
}

#[test]
fn absorbs_damage_with_a_bastion_or_a_rout_rather_than_a_loss() {
    let content = content();
    let mut view = empty_view(&content);
    let (world, _) = adjacent_worlds(&view);
    let cheap = put(&mut view, ME, "watcher", world);
    let dear = put(&mut view, ME, "siege_ark", world);
    let bastion = build(&mut view, ME, StructureKind::Bastion, world);
    let kind = DecisionKind::AssignDamage {
        area: world,
        damage: 2,
    };
    let all = vec![
        Command::AssignDamage {
            target: Combatant::Unit { unit: cheap },
        },
        Command::AssignDamage {
            target: Combatant::Unit { unit: dear },
        },
        Command::AssignDamage {
            target: Combatant::Bastion { structure: bastion },
        },
    ];
    // Бастион с запасом здоровья поглощает урон целиком.
    assert_eq!(decide(&content, &view, kind.clone(), all.clone()), all[2]);
    // Без бастиона: дорогой отряд переживает два урона и только дрожит, дешёвый погиб бы.
    assert_eq!(decide(&content, &view, kind, all[..2].to_vec()), all[1]);
}

#[test]
fn destroys_routed_and_cheap_units_over_capacity_first() {
    let content = content();
    let mut view = empty_view(&content);
    let (world, _) = adjacent_worlds(&view);
    let fresh = put(&mut view, ME, "plated_guard", world);
    let routed = put(&mut view, ME, "plated_guard", world);
    let dear = put(&mut view, ME, "siege_ark", world);
    view.units
        .iter_mut()
        .find(|u| u.id == routed)
        .unwrap()
        .routed = true;
    let options = [fresh, routed, dear]
        .map(|unit| Command::DestroyUnit { unit })
        .to_vec();
    let command = decide(
        &content,
        &view,
        DecisionKind::DestroyExcess {
            area: world,
            excess: 1,
        },
        options,
    );
    assert_eq!(command, Command::DestroyUnit { unit: routed });
}

#[test]
fn retreats_into_an_own_area_rather_than_a_neutral_one() {
    let content = content();
    let mut view = empty_view(&content);
    let (from, own) = adjacent_worlds(&view);
    put(&mut view, ME, "watcher", from);
    put(&mut view, ENEMY, "novice", from);
    put(&mut view, ME, "watcher", own);
    let neutral = view
        .board
        .links(from)
        .iter()
        .map(|l| l.to)
        .find(|&a| a != own && view.board.area(a).is_world())
        .unwrap_or(own);
    let options = vec![
        Command::Retreat { to: neutral },
        Command::Retreat { to: own },
    ];
    let command = decide(&content, &view, DecisionKind::Retreat { from }, options);
    assert_eq!(command, Command::Retreat { to: own });
}

#[test]
fn goes_for_the_winning_objective_when_one_short() {
    let content = content();
    let mut view = empty_view(&content);
    let (from, to) = adjacent_worlds(&view);
    let target_system = system_of(&view, to);
    put(&mut view, ME, "watcher", from);
    put(&mut view, ME, "watcher", from);
    build(&mut view, ME, StructureKind::Factory, from);
    view.objectives.push(ObjectiveToken {
        owner: ME,
        area: to,
    });
    view.players[0].objectives_collected = 1;
    let home = system_of(&view, from);
    let mut options = vec![Command::PlaceOrder {
        system: target_system,
        kind: OrderKind::Advance,
    }];
    for kind in [
        OrderKind::Deploy,
        OrderKind::Dominate,
        OrderKind::Strategize,
    ] {
        options.push(Command::PlaceOrder { system: home, kind });
    }
    let command = decide(
        &content,
        &view,
        DecisionKind::PlaceOrder { remaining: 1 },
        options,
    );
    assert_eq!(
        command,
        Command::PlaceOrder {
            system: target_system,
            kind: OrderKind::Advance
        }
    );
    // И исполняет его, а не откладывает.
    let command = decide(
        &content,
        &view,
        DecisionKind::ExecuteOrDefer {
            system: target_system,
            kind: OrderKind::Advance,
        },
        vec![Command::Execute, Command::Defer],
    );
    assert_eq!(command, Command::Execute);
}

#[test]
fn defers_an_order_that_does_nothing() {
    let content = content();
    let mut view = empty_view(&content);
    let (world, _) = adjacent_worlds(&view);
    put(&mut view, ME, "watcher", world);
    // Наступление на далёкую пустую систему без своих отрядов рядом бесполезно.
    let far = view
        .board
        .systems()
        .iter()
        .map(|s| s.id)
        .find(|&s| {
            let mine = system_of(&view, world);
            s != mine && !view.board.are_adjacent_systems(s, mine)
        })
        .unwrap();
    let command = decide(
        &content,
        &view,
        DecisionKind::ExecuteOrDefer {
            system: far,
            kind: OrderKind::Advance,
        },
        vec![Command::Execute, Command::Defer],
    );
    assert_eq!(command, Command::Defer);
}

#[test]
fn strikes_from_orbit_when_it_can() {
    let content = content();
    let mut view = empty_view(&content);
    let board = view.board.clone();
    let (void, world) = board
        .areas()
        .iter()
        .filter(|a| a.is_void())
        .find_map(|a| {
            board
                .links(a.id)
                .iter()
                .find(|l| l.border.is_none() && board.area(l.to).is_world())
                .map(|l| (a.id, l.to))
        })
        .unwrap();
    put(&mut view, ME, "lantern_frigate", void);
    put(&mut view, ENEMY, "novice", world);
    let strike = Command::OrbitalStrike {
        from: void,
        target: world,
    };
    let command = decide(
        &content,
        &view,
        DecisionKind::OrbitalStrike {
            system: system_of(&view, void),
        },
        vec![strike.clone(), Command::Done],
    );
    assert_eq!(command, strike);
}

fn fighter(strength: u8, health: u8, morale: u8) -> Fighter {
    Fighter {
        strength,
        health,
        morale,
        value: i32::from(strength) * 10 + 10,
        routed: false,
        bastion: false,
    }
}

#[test]
fn combat_estimate_favours_the_stronger_side() {
    let mut rng = Rng::from_seed(3);
    let strong = SideSpec {
        fighters: vec![fighter(3, 4, 3); 4],
        ..SideSpec::default()
    };
    let weak = SideSpec {
        fighters: vec![fighter(1, 2, 2)],
        ..SideSpec::default()
    };
    let attack = combat::estimate(&strong, &weak, 1, 64, &mut rng);
    assert!(attack.win > 850, "{attack:?}");
    let reverse = combat::estimate(&weak, &strong, 1, 64, &mut rng);
    assert!(reverse.win < 150, "{reverse:?}");
    // Защитник без отрядов и бастиона проигрывает сразу.
    let empty = SideSpec::default();
    assert_eq!(combat::estimate(&weak, &empty, 1, 4, &mut rng).win, 1000);
}

#[test]
fn damage_is_absorbed_by_rout_before_loss() {
    let mut side = vec![fighter(1, 2, 2), fighter(3, 4, 3)];
    // Урон 3: отряд со здоровьем 4 переживает его и только дрожит.
    assert_eq!(combat::absorb(&mut side, 3), 0);
    assert_eq!(side.len(), 2);
    assert!(side[1].routed);
    // Урон 6 по двум: гибнет дешёвый, остаток уходит в дрожь или гибель второго.
    let mut side = vec![fighter(1, 2, 2), fighter(3, 4, 3)];
    let lost = combat::absorb(&mut side, 6);
    assert!(lost > 0);
}

#[test]
fn position_score_counts_objectives_and_threats() {
    let content = content();
    let mut view = empty_view(&content);
    let (from, to) = adjacent_worlds(&view);
    put(&mut view, ME, "watcher", from);
    let base = super::eval::score(&Know::new(&content, &view, ME), ME, true);
    // Своя цель на своём мире стоит дороже пустого мира.
    view.objectives.push(ObjectiveToken {
        owner: ME,
        area: from,
    });
    let with_objective = super::eval::score(&Know::new(&content, &view, ME), ME, true);
    assert!(with_objective > base + 200);
    // Сильный враг по соседству — риск потерять мир с целью.
    for _ in 0..3 {
        put(&mut view, ENEMY, "bone_reaper", to);
    }
    let threatened = super::eval::score(&Know::new(&content, &view, ME), ME, true);
    assert!(threatened < with_objective);
}

#[test]
fn own_buried_orders_are_inferred_from_the_supply() {
    let content = content();
    let mut view = empty_view(&content);
    let (world, _) = adjacent_worlds(&view);
    put(&mut view, ME, "watcher", world);
    let system = system_of(&view, world);
    // В запасе нет одного развёртывания; на поле лежат свой нижний жетон и чужой сверху.
    let mut hand = std::collections::BTreeMap::new();
    for kind in OrderKind::ALL {
        hand.insert(kind, 2u8);
    }
    hand.insert(OrderKind::Deploy, 1);
    view.players[0].own_orders_in_hand = Some(hand);
    view.order_stacks.push(stars_core::view::StackView {
        system,
        tokens: vec![
            stars_core::view::OrderTokenView {
                owner: ME,
                kind: None,
            },
            stars_core::view::OrderTokenView {
                owner: ENEMY,
                kind: None,
            },
        ],
    });
    let know = Know::new(&content, &view, ME);
    assert_eq!(know.own_orders(), [(system, Some(OrderKind::Deploy))]);
}
