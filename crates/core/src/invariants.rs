//! Проверка инвариантов партии: то, что правила обязаны соблюдать в любой момент.
//!
//! Массовые прогоны ботов вызывают [`check`] после каждой команды. Проверка смотрит на
//! полное состояние, поэтому живёт в ядре; правил она не меняет.
//!
//! Всегда:
//!
//! - снабжение не больше 14, жетонов ресурсов каждого вида не больше трёх;
//! - жетоны приказов сохраняются: запас, поле, колода событий и приказ, который сейчас
//!   исполняется, вместе дают ровно набор фракции по видам;
//! - карты событий сохраняются: колода, взятые в руку карты и замысел в игре вместе дают
//!   колоду фракции; замысел в игре — карта вида «замысел»;
//! - боевые карты сохраняются: боевая колода, рука, карта лицом вниз, тайный выбор и карты
//!   на столе вместе дают обе копии каждого вида из состава колоды игрока; на руке не
//!   больше пяти карт, подсмотреть можно только карту, лежащую лицом вниз;
//! - состав боевой колоды: пять разных видов своей фракции, десять карт; улучшения приказов
//!   свои и без повторов, применённые в раунде есть среди купленных;
//! - фигурок каждого вида на поле не больше, чем их есть; построек каждого вида не больше
//!   общего запаса; у игрока построек не больше маркеров контроля; на мире не больше
//!   построек, чем разрешено (бастион, поставленный картой события, сверх предела);
//! - корабли только в пустотах, наземные отряды и постройки только на мирах;
//! - у выбывших нет ни фигур, ни жетонов приказов на поле;
//! - целей своей фракции собрано и лежит на поле не больше, чем жетонов у фракции;
//!   цели лежат только на мирах;
//! - штормов столько же, сколько в раскладке, все на сторонах систем;
//! - стек шагов согласован: внизу корневой шаг раунда, фазы и приказы лежат в своём
//!   порядке, идущий бой и удар есть только вместе с их шагами (шаг удара появляется
//!   раньше самого удара: сначала игрок выбирает, бить ли);
//! - пока партия не окончена, ядро ждёт хотя бы одного решения и у каждого запроса есть
//!   варианты; окончена — есть итог с победителем.
//!
//! Между приказами (ядро ждёт раскрытия или укладки приказа) ещё и: нет спорных областей,
//! нет отрядов сверх вместимости, нет отложенных боёв. В фазе планирования нет дрогнувших.

use std::collections::BTreeMap;

use crate::content::Content;
use crate::decision::{DecisionKind, Pending};
use crate::economy::{AssetKind, MAX_ASSETS_PER_KIND, MAX_MATERIEL};
use crate::engine::Game;
use crate::engine::frame::{Frame, faction_of};
use crate::modifiers;
use crate::orders::OrderKind;
use crate::pieces::{AreaStatus, StructureKind, UnitClass};
use crate::player::Seat;
use crate::round::Phase;
use crate::state::GameState;

/// Проверить инварианты. Возвращает список нарушений; пустого списка не бывает в `Err`.
pub fn check(game: &Game) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let content = game.content();
    let state = game.state();
    players(content, state, &mut errors);
    pieces(content, state, &mut errors);
    board(state, &mut errors);
    stack(state, &mut errors);
    pending(game, &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn players(content: &Content, state: &GameState, errors: &mut Vec<String>) {
    // Жетоны и карты, которые сейчас держат шаги розыгрыша.
    let mut held_orders: BTreeMap<(Seat, OrderKind), u8> = BTreeMap::new();
    let mut held_cards: BTreeMap<Seat, Vec<_>> = BTreeMap::new();
    for frame in &state.stack {
        match frame {
            Frame::Order(order) => {
                if let Some(key) = order.held_token() {
                    *held_orders.entry(key).or_default() += 1;
                }
            }
            Frame::EventStep(step) => {
                let (seat, cards) = step.held_cards();
                held_cards
                    .entry(seat)
                    .or_default()
                    .extend(cards.iter().cloned());
            }
            _ => {}
        }
    }
    for player in state.players() {
        let seat = player.seat;
        let faction = faction_of(content, state, seat);
        if player.materiel.amount() > MAX_MATERIEL {
            errors.push(format!(
                "{seat:?} has {} materiel",
                player.materiel.amount()
            ));
        }
        for kind in AssetKind::ALL {
            if player.assets.count(kind) > MAX_ASSETS_PER_KIND {
                errors.push(format!("{seat:?} has too many {kind:?} tokens"));
            }
        }
        let active = state.round().is_active(seat);
        for kind in OrderKind::ALL {
            let expected = faction.orders.get(&kind).copied().unwrap_or(0);
            let in_hand = player.orders_in_hand.get(&kind).copied().unwrap_or(0);
            let on_deck = player
                .event_deck_orders
                .iter()
                .filter(|&&k| k == kind)
                .count();
            let on_board = state
                .orders()
                .iter()
                .flat_map(|(_, stack)| stack.iter())
                .filter(|token| token.owner == seat && token.kind == kind)
                .count();
            if !active && on_board > 0 {
                errors.push(format!("eliminated {seat:?} has orders on the board"));
            }
            let held = held_orders.get(&(seat, kind)).copied().unwrap_or(0);
            let total = usize::from(in_hand) + on_deck + on_board + usize::from(held);
            // У выбывшего жетоны с поля сняты и в партию не возвращаются.
            if (active && total != usize::from(expected)) || total > usize::from(expected) {
                errors.push(format!(
                    "{seat:?} has {total} {kind:?} order tokens, expected {expected}"
                ));
            }
        }
        let mut cards = player.event_deck.clone();
        cards.extend(held_cards.remove(&seat).unwrap_or_default());
        cards.extend(player.scheme.clone());
        cards.sort();
        let mut expected: Vec<_> = content
            .events()
            .deck_of(&faction.id)
            .map(|card| card.id.clone())
            .collect();
        expected.sort();
        if cards != expected {
            errors.push(format!("{seat:?} event cards are {cards:?}"));
        }
        let mut cards = player.combat_deck.clone();
        if let Some(combat) = state.combat() {
            cards.extend(combat.cards_of(seat));
        }
        cards.sort();
        let mut expected = content.combat_cards().expand(&player.deck_cards);
        expected.sort();
        if cards != expected {
            errors.push(format!("{seat:?} combat cards are {cards:?}"));
        }
        deck_composition(content, player, &faction.id, errors);
        if let Some(card) = &player.scheme
            && content
                .events()
                .card(card)
                .is_none_or(|def| def.kind != crate::content::EventCardKind::Scheme)
        {
            errors.push(format!("{seat:?} keeps {card:?} in play, not a scheme"));
        }
        let on_board = state
            .objectives()
            .iter()
            .filter(|token| token.owner == seat)
            .count();
        if on_board + usize::from(player.objectives_collected)
            > usize::from(faction.objective_tokens)
        {
            errors.push(format!("{seat:?} has too many objective tokens"));
        }
        // Каждый соперник получил по два жетона цели игрока: в подготовке они на руках
        // или на поле, после неё на поле или собраны.
        let given = crate::content::OBJECTIVES_PER_OPPONENT * (state.players().len() - 1);
        let given = given.min(usize::from(faction.objective_tokens));
        let in_play = on_board + usize::from(player.objectives_collected);
        match setup_frame(state) {
            Some(setup) => {
                let held = setup.held_objectives().get(&seat).copied().unwrap_or(0);
                let returned = setup
                    .returned_objectives()
                    .get(&seat)
                    .copied()
                    .map_or(0, usize::from);
                if in_play + held + returned != given {
                    errors.push(format!(
                        "{seat:?} objective tokens: {in_play} in play, {held} held, \
                         {returned} returned, {given} given"
                    ));
                }
            }
            None if in_play > given => {
                errors.push(format!(
                    "{seat:?} objective tokens: {in_play} in play, {given} given"
                ));
            }
            None => {}
        }
    }
}

/// Состав боевой колоды и купленные улучшения: свои карты без повторов, колода из десяти
/// карт; улучшения приказов свои, без повторов; применённые в раунде — из купленных.
fn deck_composition(
    content: &Content,
    player: &crate::state::PlayerState,
    faction: &str,
    errors: &mut Vec<String>,
) {
    let seat = player.seat;
    let mut kinds = player.deck_cards.clone();
    kinds.sort();
    kinds.dedup();
    if kinds.len() != player.deck_cards.len() {
        errors.push(format!("{seat:?} has a card kind twice in the deck"));
    }
    if player.deck_cards.iter().any(|card| {
        content
            .combat_cards()
            .card(card)
            .is_none_or(|def| def.faction != faction)
    }) {
        errors.push(format!("{seat:?} has a foreign combat card"));
    }
    let size = content.combat_cards().expand(&player.deck_cards).len();
    if size != crate::content::COMBAT_DECK_SIZE {
        errors.push(format!("{seat:?} combat deck holds {size} cards"));
    }
    let mut upgrades = player.order_upgrades.clone();
    upgrades.sort();
    upgrades.dedup();
    if upgrades.len() != player.order_upgrades.len()
        || player.order_upgrades.iter().any(|id| {
            content
                .order_upgrades()
                .upgrade(id)
                .is_none_or(|def| def.faction != faction)
        })
    {
        errors.push(format!(
            "{seat:?} order upgrades are {:?}",
            player.order_upgrades
        ));
    }
    if player
        .used_upgrades
        .iter()
        .any(|id| !player.order_upgrades.contains(id))
    {
        errors.push(format!("{seat:?} used an upgrade it does not own"));
    }
}

fn pieces(content: &Content, state: &GameState, errors: &mut Vec<String>) {
    let board = state.board();
    for player in state.players() {
        let seat = player.seat;
        let faction = faction_of(content, state, seat);
        let active = state.round().is_active(seat);
        let units = state.pieces().units().filter(|u| u.owner == seat).count();
        let structures = state.pieces().structures_of(seat).count();
        if !active && units + structures > 0 {
            errors.push(format!("eliminated {seat:?} still has pieces"));
        }
        for unit in &faction.units {
            let count = state.pieces().figures_on_board(seat, &unit.id);
            if count > usize::from(unit.figures) {
                errors.push(format!("{seat:?} has {count} {}", unit.id));
            }
        }
        if structures > usize::from(faction.control_markers) {
            errors.push(format!("{seat:?} has {structures} structures"));
        }
    }
    for kind in StructureKind::ALL {
        if state.pieces().structures_on_board(kind) > usize::from(kind.supply()) {
            errors.push(format!("too many {kind:?} on the board"));
        }
    }
    for unit in state.pieces().units() {
        let area = board.area(unit.area);
        if area.is_void() != (unit.class == UnitClass::Ship) {
            errors.push(format!("{:?} stands in a wrong area", unit.id));
        }
        let faction = faction_of(content, state, unit.owner);
        if faction
            .unit(&unit.kind)
            .is_none_or(|def| def.class != unit.class)
        {
            errors.push(format!("{:?} has a foreign kind {}", unit.id, unit.kind));
        }
    }
    // Улучшение «две постройки на мире» оставляет вторую постройку и после приказа,
    // а захват передаёт обе. Если улучшение есть у кого-то в партии, на мире может стоять
    // на одну постройку больше.
    let shared = state.players.iter().any(|player| {
        player.order_upgrades.iter().any(|id| {
            content.order_upgrades().upgrade(id).is_some_and(|def| {
                matches!(def.effect, crate::content::OrderUpgradeEffect::ShareWorld)
            })
        })
    });
    for area in board.areas() {
        let structures: Vec<_> = state.pieces().structures_in(area.id).collect();
        if structures.is_empty() {
            continue;
        }
        if area.is_void() {
            errors.push(format!("structure in the void {:?}", area.id));
        }
        // Постройки на мире принадлежат одному игроку: захват передаёт все.
        let owner = structures[0].owner;
        // Карта события может поставить бастион сверх предела: он стоит рядом с другой
        // постройкой, но двух бастионов на мире не бывает.
        let bastions = structures
            .iter()
            .filter(|s| s.kind == StructureKind::Bastion)
            .count();
        let base = usize::from(modifiers::structures_per_world(state, owner));
        let limit = base.max(usize::from(modifiers::STRUCTURES_PER_WORLD) + usize::from(shared))
            + bastions.min(1);
        if structures.len() > limit || bastions > 1 {
            errors.push(format!("{} structures on {:?}", structures.len(), area.id));
        }
    }
    for token in state.objectives() {
        if board.area(token.area).is_void() {
            errors.push(format!("objective token in the void {:?}", token.area));
        }
    }
}

fn board(state: &GameState, errors: &mut Vec<String>) {
    let board = state.board();
    let borders = board.borders();
    for storm in board.storms() {
        if !borders.contains(storm) {
            errors.push(format!("storm off the board at {storm:?}"));
        }
    }
    let players = state.players().len();
    let setup = setup_frame(state);
    // Каждый игрок кладёт один шторм.
    let storms = board.storms().len();
    let storms_expected = setup.map_or(players, |frame| frame.storms_placed());
    if storms != storms_expected {
        errors.push(format!("{storms} storms, expected {storms_expected}"));
    }
    // Системы: каждая выложена один раз, в своей клетке, поле связное и в пределах размера.
    let systems = board.systems();
    let expected_systems = players * crate::content::SYSTEMS_PER_PLAYER;
    let all_placed = setup.is_none_or(|frame| frame.systems_done());
    if (all_placed && systems.len() != expected_systems) || systems.len() > expected_systems {
        errors.push(format!(
            "{} systems on the board, expected {expected_systems}",
            systems.len()
        ));
    }
    let mut tiles: Vec<&str> = systems.iter().map(|s| s.tile.as_str()).collect();
    tiles.sort_unstable();
    tiles.dedup();
    if tiles.len() != systems.len() {
        errors.push("a system is placed twice".into());
    }
    let mut cells: Vec<_> = systems.iter().map(|s| s.pos).collect();
    cells.sort();
    cells.dedup();
    if cells.len() != systems.len() {
        errors.push("two systems share a cell".into());
    }
    let (short, long) = crate::content::board_limits(players);
    let (width, height) = board.extent_with(None);
    if width.min(height) > short || width.max(height) > long {
        errors.push(format!("board {width}×{height} exceeds {short}×{long}"));
    }
    if let Some(first) = systems.first() {
        let mut reached = vec![first.id];
        let mut frontier = vec![first.id];
        while let Some(system) = frontier.pop() {
            for next in board.adjacent_systems(system) {
                if !reached.contains(&next) {
                    reached.push(next);
                    frontier.push(next);
                }
            }
        }
        if reached.len() != systems.len() {
            errors.push("the board is not connected".into());
        }
    }
    for home in systems.iter().filter_map(|s| s.home.as_ref()) {
        if !state.players().iter().any(|p| &p.faction == home) {
            errors.push(format!("home system of `{home}`, who does not play"));
        }
    }
    for moved in state.moved_storms() {
        if !board.has_storm(*moved) {
            errors.push(format!("moved storm {moved:?} is not on the board"));
        }
    }
}

/// Шаг полной подготовки, если она идёт.
fn setup_frame(state: &GameState) -> Option<&crate::flow::setup::SetupFrame> {
    state.stack.iter().find_map(|frame| match frame {
        Frame::Setup(setup) => Some(setup),
        _ => None,
    })
}

fn stack(state: &GameState, errors: &mut Vec<String>) {
    let frames = &state.stack;
    if state.is_finished() {
        if state
            .result()
            .is_none_or(|result| result.winners.is_empty())
        {
            errors.push("finished game without winners".into());
        }
        return;
    }
    if state.result().is_some() {
        errors.push("result before the game is over".into());
    }
    if !matches!(frames.first(), Some(Frame::Round(_))) {
        errors.push("the round step is not at the bottom".into());
    }
    if frames.iter().skip(1).any(|f| matches!(f, Frame::Round(_))) {
        errors.push("second round step".into());
    }
    let phases: Vec<Phase> = frames
        .iter()
        .filter_map(|frame| match frame {
            Frame::Setup(_) => Some(Phase::Setup),
            Frame::Planning(_) => Some(Phase::Planning),
            Frame::Operations(_) => Some(Phase::Operations),
            Frame::Refresh(_) => Some(Phase::Refresh),
            _ => None,
        })
        .collect();
    if phases.len() > 1 || phases.first().is_some_and(|&phase| phase != state.phase()) {
        errors.push(format!(
            "phase steps {phases:?} in phase {:?}",
            state.phase()
        ));
    }
    let position = |test: fn(&Frame) -> bool| frames.iter().position(test);
    let orders = frames
        .iter()
        .filter(|f| matches!(f, Frame::Order(_)))
        .count();
    if orders > 1 {
        errors.push("two orders resolve at once".into());
    }
    if let Some(order) = position(|f| matches!(f, Frame::Order(_)))
        && position(|f| matches!(f, Frame::Operations(_))).is_none_or(|ops| ops > order)
    {
        errors.push("an order outside the operations phase".into());
    }
    if (orders == 1) != state.active_order().is_some() {
        errors.push("active order and order step disagree".into());
    }
    let combats = frames
        .iter()
        .filter(|f| matches!(f, Frame::Combat(_)))
        .count();
    if combats > 1 || (combats == 0 && state.combat().is_some()) {
        errors.push("combat state and combat steps disagree".into());
    }
    let strikes = frames
        .iter()
        .filter(|f| matches!(f, Frame::Orbital(_)))
        .count();
    if strikes > 1 || (strikes == 0 && state.orbital_strike().is_some()) {
        errors.push("strike state and strike steps disagree".into());
    }
    if let Some(combat) = state.combat() {
        for side in [&combat.attacker, &combat.defender] {
            if side.hand.len() > crate::content::COMBAT_HAND_SIZE {
                errors.push(format!(
                    "{:?} holds {} combat cards",
                    side.seat,
                    side.hand.len()
                ));
            }
            if side.face_down_seen && side.face_down.is_none() {
                errors.push(format!("{:?} card seen but not face down", side.seat));
            }
        }
    }
    for (index, frame) in frames.iter().enumerate() {
        let parent = index.checked_sub(1).map(|i| &frames[i]);
        let fits = match frame {
            Frame::Round(_) => index == 0,
            Frame::Setup(_) => index == 1,
            Frame::Planning(_) | Frame::Operations(_) | Frame::Refresh(_) => {
                matches!(parent, Some(Frame::Round(_)))
            }
            Frame::EventStep(_) => matches!(parent, Some(Frame::Refresh(_))),
            Frame::Order(_) => matches!(parent, Some(Frame::Operations(_))),
            Frame::Deploy(_) | Frame::Dominate(_) => matches!(parent, Some(Frame::Order(_))),
            // Наступление без приказа кладёт замысел налёта.
            Frame::Advance(_) => matches!(parent, Some(Frame::Order(_) | Frame::Window(_))),
            Frame::FactionAbility(_) => matches!(parent, Some(Frame::Dominate(_))),
            Frame::Damage(_) => matches!(parent, Some(Frame::Combat(_) | Frame::Orbital(_))),
            // Отступление посреди боя кладёт розыгрыш карты.
            Frame::Retreat(_) => matches!(
                parent,
                Some(Frame::Combat(_) | Frame::Orbital(_) | Frame::Card(_))
            ),
            // Карта разыгрывается поверх боя; реакция на триггер карты — поверх любого шага
            // идущего боя.
            Frame::Card(_) => parent.is_some() && state.combat().is_some(),
            // Бой кладёт наступление или приказ (отложенный бой), удар — наступление,
            // проверку вместимости — приказ, отступление или фаза обновления.
            Frame::Combat(_) | Frame::Orbital(_) | Frame::Capacity(_) => parent.is_some(),
            // Лавку открывает приказ стратегии или способность карты события.
            Frame::Shop(_) => matches!(parent, Some(Frame::Order(_) | Frame::EventStep(_))),
            // Окно замыслов открывают бой, удар, наступление, фазы планирования и операций
            // и шаг события; реакция на дрогнувший отряд — любой шаг идущего боя.
            Frame::Window(_) => {
                matches!(
                    parent,
                    Some(
                        Frame::Combat(_)
                            | Frame::Orbital(_)
                            | Frame::Advance(_)
                            | Frame::Planning(_)
                            | Frame::Operations(_)
                            | Frame::EventStep(_)
                    )
                ) || (parent.is_some() && state.combat().is_some())
            }
            // Улучшения приказов спрашивает приказ, развёртывание, наступление и удар.
            Frame::Upgrade(_) => matches!(
                parent,
                Some(Frame::Order(_) | Frame::Deploy(_) | Frame::Advance(_) | Frame::Orbital(_))
            ),
        };
        if !fits {
            errors.push(format!("step {index} lies on a wrong parent"));
        }
    }
}

fn pending(game: &Game, errors: &mut Vec<String>) {
    let state = game.state();
    let Pending::Decisions(requests) = game.pending() else {
        if !state.is_finished() {
            errors.push("game over without the finished flag".into());
        }
        return;
    };
    if requests.is_empty() {
        errors.push("the engine waits for nobody".into());
    }
    for request in &requests {
        if request.options.is_empty() {
            errors.push(format!("{:?} has no options", request.kind));
        }
        if !state.round().is_active(request.seat) {
            errors.push(format!("eliminated {:?} is asked", request.seat));
        }
    }
    let between_orders = requests.iter().all(|r| {
        matches!(
            r.kind,
            DecisionKind::PlaceOrder { .. } | DecisionKind::RevealOrder
        )
    });
    if !between_orders {
        return;
    }
    if state.combat().is_some() || state.orbital_strike().is_some() {
        errors.push("combat or strike between orders".into());
    }
    if state.deferred_combats().count() > 0 {
        errors.push("deferred combats between orders".into());
    }
    for area in state.board().areas() {
        for player in state.players() {
            let seat = player.seat;
            if state.pieces().status(area.id, seat) == AreaStatus::Contested {
                errors.push(format!("{:?} is contested between orders", area.id));
            }
            let count = state.pieces().unit_count(seat, area.id);
            if count > usize::from(modifiers::unit_capacity(state, seat, area.id)) {
                errors.push(format!("{seat:?} over capacity in {:?}", area.id));
            }
        }
    }
    if state.phase() == Phase::Planning && state.pieces().units().any(|u| u.routed) {
        errors.push("routed units during planning".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{CHOIR, Scenario, WARDENS};

    fn errors(scenario: &Scenario) -> Vec<String> {
        check(&scenario.game).err().unwrap_or_default()
    }

    #[test]
    fn a_fresh_game_keeps_every_invariant() {
        assert_eq!(errors(&Scenario::duel()), Vec::<String>::new());
    }

    #[test]
    fn broken_states_are_reported() {
        let mut scenario = Scenario::duel();
        let world = scenario.world("varnketh");
        scenario
            .state_mut()
            .pieces
            .add_unit(WARDENS, "lantern_frigate", UnitClass::Ship, world);
        assert!(errors(&scenario).iter().any(|e| e.contains("wrong area")));
        scenario.unit(WARDENS, "lantern_frigate", world);
        assert!(errors(&scenario).iter().any(|e| e.contains("foreign kind")));

        let mut scenario = Scenario::duel();
        *scenario
            .state_mut()
            .player_mut(CHOIR)
            .orders_in_hand
            .get_mut(&OrderKind::Advance)
            .unwrap() -= 1;
        assert!(errors(&scenario).iter().any(|e| e.contains("order tokens")));

        let mut scenario = Scenario::duel();
        scenario.state_mut().player_mut(CHOIR).event_deck.pop();
        assert!(errors(&scenario).iter().any(|e| e.contains("event cards")));

        let mut scenario = Scenario::duel();
        scenario.state_mut().player_mut(WARDENS).combat_deck.pop();
        assert!(errors(&scenario).iter().any(|e| e.contains("combat cards")));

        let mut scenario = Scenario::duel();
        scenario.state_mut().round.eliminate(CHOIR);
        assert!(
            errors(&scenario)
                .iter()
                .any(|e| e.contains("still has pieces"))
        );

        let mut scenario = Scenario::duel();
        let wyndral = scenario.world("wyndral");
        scenario.units(WARDENS, "watcher", wyndral, 2);
        scenario.unit(CHOIR, "novice", wyndral);
        assert!(errors(&scenario).iter().any(|e| e.contains("contested")));

        let mut scenario = Scenario::duel();
        scenario
            .state_mut()
            .board
            .place_storm(crate::board::Border::Horizontal { x: 0, y: 0 });
        assert!(errors(&scenario).iter().any(|e| e.contains("storms")));
    }
}
