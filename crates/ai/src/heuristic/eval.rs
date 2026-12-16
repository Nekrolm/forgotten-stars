//! Оценка позиции и упрощённое применение команды к копии вида партии.
//!
//! Оценка позиции для игрока складывается из собранных целей, ценности своих областей
//! (миры с доходом и значками, свои и чужие цели на них, постройки), армии, снабжения
//! и жетонов ресурсов. На уровнях с учётом угроз из ценности области вычитается риск её
//! потерять: чужая сила, способная дойти до области за одно наступление, против своей
//! обороны там. Спорная область считается по соотношению сил.
//!
//! Применение команды к копии вида ([`simulate`]) понимает только простые команды:
//! перемещение, уничтожение, покупку, постановку отрядов, замену отряда и ход шторма.
//! Это не правила ядра: допустимость команды уже проверило ядро, перечислив её среди
//! вариантов, а здесь только прикидывается, как изменится расстановка.

use std::collections::BTreeSet;

use stars_core::Command;
use stars_core::board::AreaId;
use stars_core::economy::AssetKind;
use stars_core::pieces::{AreaStatus, Structure, StructureId, Unit, UnitClass, UnitId};
use stars_core::player::Seat;
use stars_core::view::GameView;

use super::know::Know;
use super::weights::W;

/// Оценка позиции игрока `seat`.
pub fn score(know: &Know<'_>, seat: Seat, threats: bool) -> i32 {
    let player = know.player(seat);
    if player.eliminated {
        return -100_000;
    }
    let mut total = i32::from(player.objectives_collected) * (W.objective + W.objective_late_bonus);
    if player.objectives_collected >= know.objectives_to_win() {
        total += W.winning_objective * 10;
    }
    for area in know.board().areas() {
        let id = area.id;
        if seat == know.me {
            // Отряды сверх вместимости погибнут после приказа.
            let excess = know.units_of_in(seat, id).count() as i32 - i32::from(know.capacity(id));
            if excess > 0 {
                total -= excess * W.unit_cost * 4;
            }
        }
        match know.status(id, seat) {
            AreaStatus::Friendly => {
                let value = know.area_value(id, seat);
                total += value;
                if threats {
                    total -= risk(know, id, seat, value);
                }
            }
            AreaStatus::Contested => {
                let mine = know.defence(id, seat);
                let theirs = know
                    .enemy_owner(id, seat)
                    .map_or(0, |enemy| know.defence(id, enemy));
                let value = know.area_value(id, seat);
                total += value * mine / (mine + theirs).max(1);
            }
            AreaStatus::Enemy | AreaStatus::Uncontrolled => {}
        }
    }
    total += know
        .view
        .units
        .iter()
        .filter(|u| u.owner == seat)
        .map(|u| know.unit_value(u))
        .sum::<i32>();
    total += i32::from(player.materiel) * W.materiel;
    total += AssetKind::ALL
        .iter()
        .map(|&k| i32::from(player.assets.count(k)))
        .sum::<i32>()
        * W.asset_token;
    total
}

/// Риск потерять свою область: доля её ценности по перевесу чужой силы рядом.
pub fn risk(know: &Know<'_>, area: AreaId, seat: Seat, value: i32) -> i32 {
    let threat = know.threat(area, seat);
    if threat == 0 {
        return 0;
    }
    let defence = know.defence(area, seat);
    if threat <= defence {
        return value * threat / (threat + defence).max(1) / 6;
    }
    value * (threat - defence) / (threat + defence).max(1) / 2
}

/// Оценка позиции бота относительно соперников: своя минус половина лучшей чужой.
pub fn relative(know: &Know<'_>, threats: bool) -> i32 {
    let mine = score(know, know.me, threats);
    let best = know
        .opponents()
        .into_iter()
        .map(|seat| score(know, seat, false))
        .max()
        .unwrap_or(0);
    mine - best / 2
}

fn refresh_owners(view: &mut GameView, area: AreaId) {
    let owners: BTreeSet<Seat> = view
        .units
        .iter()
        .filter(|u| u.area == area)
        .map(|u| u.owner)
        .chain(
            view.structures
                .iter()
                .filter(|s| s.area == area)
                .map(|s| s.owner),
        )
        .collect();
    if let Some(entry) = view.areas.get_mut(usize::from(area.0)) {
        entry.owners = owners.into_iter().collect();
    }
}

fn fresh_unit_id(view: &GameView) -> UnitId {
    UnitId(view.units.iter().map(|u| u.id.0).max().unwrap_or(0) + 1_000_000)
}

/// Применить простую команду игрока `seat` к копии вида. `None`, если команда здесь
/// не моделируется.
pub fn simulate(know: &Know<'_>, seat: Seat, command: &Command) -> Option<GameView> {
    let mut view = know.view.clone();
    match command {
        Command::MoveUnit { unit, to } => {
            let entry = view.units.iter_mut().find(|u| u.id == *unit)?;
            let from = entry.area;
            entry.area = *to;
            refresh_owners(&mut view, from);
            refresh_owners(&mut view, *to);
        }
        Command::DestroyUnit { unit } => {
            let index = view.units.iter().position(|u| u.id == *unit)?;
            let area = view.units.remove(index).area;
            refresh_owners(&mut view, area);
        }
        Command::BuyUnit {
            unit, area, cache, ..
        } => {
            let def = know.unit_def_of(seat, unit)?;
            let price = def.cost.saturating_sub(if *cache { 2 } else { 0 });
            let player = &mut view.players[seat.index()];
            player.materiel = player.materiel.saturating_sub(price);
            let id = fresh_unit_id(&view);
            view.units.push(Unit {
                id,
                owner: seat,
                kind: unit.clone(),
                class: def.class,
                area: *area,
                routed: false,
            });
            refresh_owners(&mut view, *area);
        }
        Command::PlaceUnits { unit, area, count } => {
            let class = know
                .unit_def_of(seat, unit)
                .map_or(UnitClass::Ground, |d| d.class);
            for _ in 0..*count {
                let id = fresh_unit_id(&view);
                view.units.push(Unit {
                    id,
                    owner: seat,
                    kind: unit.clone(),
                    class,
                    area: *area,
                    routed: false,
                });
            }
            refresh_owners(&mut view, *area);
        }
        Command::BuyStructure {
            structure,
            area,
            cache,
        } => {
            let cost = know.faction(seat).structure_costs.of(*structure);
            let price = cost.saturating_sub(if *cache { 2 } else { 0 });
            let player = &mut view.players[seat.index()];
            player.materiel = player.materiel.saturating_sub(price);
            let id = StructureId(view.structures.iter().map(|s| s.id.0).max().unwrap_or(0) + 1);
            view.structures.push(Structure {
                id,
                owner: seat,
                kind: *structure,
                area: *area,
            });
            refresh_owners(&mut view, *area);
        }
        Command::ReplaceUnit { unit, with } => {
            let entry = view.units.iter_mut().find(|u| u.id == *unit)?;
            entry.kind = with.clone();
            entry.routed = false;
            let player = &mut view.players[seat.index()];
            player.materiel = player.materiel.saturating_sub(1);
        }
        Command::MoveStorm { storm, direction } => {
            let to = stars_core::storm::shifted(*storm, *direction)?;
            view.board.remove_storm(*storm);
            view.board.place_storm(to);
        }
        _ => return None,
    }
    Some(view)
}

/// Разница оценки после команды и до неё; `None`, если команда не моделируется.
pub fn delta(know: &Know<'_>, command: &Command, threats: bool) -> Option<i32> {
    let after = simulate(know, know.me, command)?;
    let next = Know::new(know.content, &after, know.me);
    Some(relative(&next, threats) - relative(know, threats))
}
