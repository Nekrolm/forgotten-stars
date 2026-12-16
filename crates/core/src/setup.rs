//! Сборка партии: запасы игроков, колоды и поле.
//!
//! Поле строится одним из двух способов (`GameConfig::mode`, см. решение 7 в
//! `docs/decisions.md`): готовая раскладка из `content/setups.toml` выставляется сразу
//! ([`populate`]), а полная процедура подготовки идёт решениями игроков в шаге
//! `flow::setup::SetupFrame` поверх корневого шага раунда.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::board::Board;
use crate::content::{Content, SetupDef};
use crate::economy::{Assets, Materiel};
use crate::engine::frame::Frame;
use crate::engine::{GameConfig, SetupMode};
use crate::error::SetupError;
use crate::event::{Event, EventKind, Visibility};
use crate::flow::round::RoundFrame;
use crate::flow::setup::SetupFrame;
use crate::modifiers::Modifiers;
use crate::orders::OrderStacks;
use crate::pieces::Pieces;
use crate::player::{MAX_PLAYERS, MIN_PLAYERS, Seat};
use crate::rng::Rng;
use crate::round::{Phase, RoundTrack};
use crate::state::{GameState, ObjectiveToken, PlayerState};
use crate::triggers::Triggers;

pub(crate) fn build(
    content: &Content,
    config: &GameConfig,
    events: &mut Vec<Event>,
) -> Result<GameState, SetupError> {
    let players = config.factions.len();
    if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&players) {
        return Err(SetupError::PlayerCount(players));
    }
    for faction in &config.factions {
        if content.faction(faction).is_none() {
            return Err(SetupError::UnknownFaction(faction.clone()));
        }
    }
    let unique: BTreeSet<&String> = config.factions.iter().collect();
    let preset = match config.mode {
        SetupMode::Preset => {
            let preset = if config.setup.is_empty() {
                content
                    .default_setup(players)
                    .ok_or_else(|| SetupError::UnknownSetup(format!("{players} players")))?
            } else {
                content
                    .setup(&config.setup)
                    .ok_or_else(|| SetupError::UnknownSetup(config.setup.clone()))?
            };
            if unique.len() != players {
                return Err(SetupError::FactionsMismatch {
                    setup: preset.id.clone(),
                });
            }
            // Раскладка подстраивается под набор фракций: недостающие фракции раскладки
            // заменяются фракциями партии, см. `SetupDef::for_factions`.
            let derived = preset
                .for_factions(
                    &config.factions,
                    content.systems(),
                    content.faction_catalog(),
                )
                .map_err(|_| SetupError::FactionsMismatch {
                    setup: preset.id.clone(),
                })?;
            Some(derived)
        }
        SetupMode::Full => {
            if unique.len() != players {
                return Err(SetupError::FactionsMismatch {
                    setup: "full".into(),
                });
            }
            None
        }
    };

    let mut rng = Rng::from_seed(config.seed);
    let first_player = match config.first_player {
        Some(seat) if seat.index() < players => seat,
        Some(seat) => return Err(SetupError::FirstPlayerNotSeated(seat)),
        None => {
            let bound = u32::try_from(players).expect("few players");
            Seat(u8::try_from(rng.below(bound)).expect("few players"))
        }
    };

    let players_state = config
        .factions
        .iter()
        .enumerate()
        .map(|(index, faction)| {
            let def = content.faction(faction).expect("checked above");
            let mut assets = Assets::default();
            for (&kind, &count) in &def.start.assets {
                for _ in 0..count {
                    assets.gain(kind);
                }
            }
            PlayerState {
                seat: Seat(u8::try_from(index).expect("few players")),
                faction: faction.clone(),
                materiel: Materiel::new(def.materiel),
                assets,
                orders_in_hand: def.orders.clone(),
                event_deck_orders: Vec::new(),
                objectives_collected: 0,
                event_deck: content
                    .events()
                    .deck_of(faction)
                    .map(|card| card.id.clone())
                    .collect(),
                combat_deck: content.combat_cards().deck_of(faction),
                deck_cards: content.combat_cards().basic_of(faction),
                order_upgrades: Vec::new(),
                used_upgrades: Vec::new(),
                scheme: None,
            }
        })
        .collect::<Vec<_>>();
    let mut players_state = players_state;
    // Колоды событий, затем боевые колоды тасуются по порядку мест.
    for player in &mut players_state {
        rng.shuffle(&mut player.event_deck);
    }
    for player in &mut players_state {
        rng.shuffle(&mut player.combat_deck);
    }

    let mut state = GameState {
        players: players_state,
        round: RoundTrack::new(players, first_player),
        phase: Phase::Planning,
        board: match &preset {
            Some(preset) => preset.board(content.systems()),
            None => Board::new(&[]),
        },
        pieces: Pieces::default(),
        orders: OrderStacks::default(),
        objectives: Vec::new(),
        modifiers: Modifiers::default(),
        triggers: Triggers::default(),
        reactions: VecDeque::new(),
        stack: vec![Frame::Round(RoundFrame::new())],
        active_order: None,
        combat: None,
        deferred_combats: VecDeque::new(),
        orbital: None,
        moved_storms: BTreeSet::new(),
        rng,
        #[cfg(test)]
        dice_script: VecDeque::new(),
        finished: false,
        result: None,
    };
    match &preset {
        Some(preset) => populate(content, preset, &mut state),
        None => {
            // Первый игрок тасует нейтральные системы и раздаёт по две каждому; лишние
            // в партии не участвуют.
            let mut neutrals: Vec<String> = content
                .systems()
                .neutral_tiles()
                .map(|tile| tile.id.clone())
                .collect();
            if neutrals.len() < 2 * players {
                return Err(SetupError::NotEnoughSystems);
            }
            state.rng.shuffle(&mut neutrals);
            let frame = SetupFrame::new(content, &state, &neutrals);
            state.phase = Phase::Setup;
            state.stack.push(Frame::Setup(frame));
        }
    }
    events.push(Event {
        visibility: Visibility::Public,
        kind: EventKind::GameStarted { first_player },
    });
    Ok(state)
}

/// Выставить на поле силы, цели и штормы раскладки. Раскладка уже проверена загрузчиком.
fn populate(content: &Content, preset: &SetupDef, state: &mut GameState) {
    let seats: BTreeMap<&str, Seat> = state
        .players
        .iter()
        .map(|player| (player.faction.as_str(), player.seat))
        .collect();
    let board: &mut Board = &mut state.board;
    for storm in &preset.storms {
        let system = board.system_by_tile(&storm.tile).expect("validated setup");
        let border = board.system(system).pos.border(storm.edge);
        board.place_storm(border);
    }
    for forces in &preset.forces {
        let seat = seats[forces.faction.as_str()];
        let faction = content.faction(&forces.faction).expect("validated setup");
        let area = SetupDef::resolve(&state.board, &forces.area).expect("validated setup");
        for (unit, &count) in &forces.units {
            let class = faction.unit(unit).expect("validated setup").class;
            for _ in 0..count {
                state.pieces.add_unit(seat, unit, class, area);
            }
        }
        for &kind in &forces.structures {
            state.pieces.add_structure(seat, kind, area);
        }
    }
    for objective in &preset.objectives {
        state.objectives.push(ObjectiveToken {
            owner: seats[objective.faction.as_str()],
            area: state
                .board
                .world_by_id(&objective.world)
                .expect("validated setup"),
        });
    }
}
