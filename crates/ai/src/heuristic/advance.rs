//! Наступление: куда и какими отрядами идти, и орбитальный удар.
//!
//! План наступления на систему собирается из трёх частей:
//!
//! 1. **Нападение** не больше чем на одну чужую область (правило: спорной за одно
//!    наступление становится одна область). Нападающие — все отряды, которые могут туда
//!    дойти, в пределах вместимости; исход оценивается розыгрышем боя (`combat`).
//!    Бот нападает, если вероятность победы не ниже порога (ниже, если на кону цель),
//!    а ожидаемая выгода — ценность области, убитые чужие отряды минус свои потери —
//!    положительна.
//! 2. **Захват** ничьих миров: по одному самому дешёвому отряду на мир, если мир чего-то
//!    стоит (цель, доход, значок).
//! 3. **Подкрепление** своих областей системы под угрозой (уровни с учётом угроз).
//!
//! Уход отряда с мира стоит ценности этого мира, если отряд последний и своей постройки
//! там нет: так бот не бросает свои цели и доходные миры.
//!
//! При планировании приказов досягаемость прикидывается по виду партии (соседство,
//! штормы, путь по своим областям). При исполнении наступления досягаемость точная:
//! её дают варианты запроса.

use std::collections::BTreeMap;

use stars_core::Command;
use stars_core::DecisionRequest;
use stars_core::board::{AreaId, SystemId};
use stars_core::pieces::{AreaStatus, Unit, UnitClass, UnitId};

use super::Ctx;
use super::combat::{self, Estimate};
use super::know::Know;
use super::weights::W;

/// Отряд, который может пойти, и куда.
#[derive(Debug, Clone)]
pub struct Mover<'a> {
    pub unit: &'a Unit,
    pub dests: Vec<AreaId>,
}

/// План наступления.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub value: i32,
    pub moves: Vec<(UnitId, AreaId)>,
    /// Область нападения, если она есть.
    pub attack: Option<AreaId>,
}

/// Путь наземного отряда по своим областям системы отправления и активной системы
/// (прикидка того же правила, что в ядре).
fn ground_path(know: &Know<'_>, from: AreaId, to: AreaId) -> bool {
    let board = know.board();
    let allowed = [board.area(from).system, board.area(to).system];
    let mut reached = vec![from];
    let mut frontier = vec![from];
    while let Some(area) = frontier.pop() {
        for link in board.links(area) {
            if link.border.is_some_and(|b| board.has_storm(b)) {
                continue;
            }
            if link.to == to {
                return true;
            }
            let next = board.area(link.to);
            if allowed.contains(&next.system)
                && know.status(link.to, know.me) == AreaStatus::Friendly
                && !reached.contains(&link.to)
            {
                reached.push(link.to);
                frontier.push(link.to);
            }
        }
    }
    false
}

/// Отряды, которые прикидочно могут войти в систему `system` наступлением из неё самой
/// и из соседней системы `source` (`None` — только из самой системы).
pub fn planned_movers<'a>(
    know: &Know<'a>,
    system: SystemId,
    source: Option<SystemId>,
) -> Vec<Mover<'a>> {
    let mut result = Vec::new();
    let targets: Vec<AreaId> = know.board().areas_of(system).map(|a| a.id).collect();
    for unit in &know.view.units {
        if unit.owner != know.me || unit.routed {
            continue;
        }
        let from_system = know.system_of(unit.area);
        if from_system != system && Some(from_system) != source {
            continue;
        }
        if from_system != system && !know.open_between(from_system, system) {
            continue;
        }
        let dests: Vec<AreaId> = targets
            .iter()
            .copied()
            .filter(|&to| to != unit.area)
            .filter(|&to| know.is_world(to) == (unit.class == UnitClass::Ground))
            .filter(|&to| unit.class == UnitClass::Ship || ground_path(know, unit.area, to))
            .collect();
        if !dests.is_empty() {
            result.push(Mover { unit, dests });
        }
    }
    result
}

/// Учёт ухода отрядов: сколько своих осталось в каждой области отправления.
struct Leaving<'k, 'a> {
    know: &'k Know<'a>,
    left: BTreeMap<AreaId, i32>,
    threats: bool,
    /// Последний корабль не уходит из пустоты: через неё идёт путь наземных отрядов.
    hold_voids: bool,
}

impl<'k, 'a> Leaving<'k, 'a> {
    fn new(know: &'k Know<'a>, threats: bool) -> Self {
        Self {
            know,
            left: BTreeMap::new(),
            threats,
            hold_voids: false,
        }
    }

    /// Во что обойдётся увести отряд из его области.
    fn cost(&self, unit: &Unit) -> i32 {
        let know = self.know;
        let area = unit.area;
        let here = self
            .left
            .get(&area)
            .copied()
            .unwrap_or_else(|| know.units_of_in(know.me, area).count() as i32);
        if !know.is_world(area) {
            return if self.hold_voids && here <= 1 { 60 } else { 0 };
        }
        if know.has_structure(know.me, area) {
            return 0;
        }
        if here > 1 {
            // Не последний: оборона мира слабеет, если рядом есть угроза.
            if self.threats && know.threat(area, know.me) > 0 {
                return know.area_value(area, know.me) / 10;
            }
            return 0;
        }
        know.area_value(area, know.me)
    }

    fn take(&mut self, unit: &Unit) {
        let know = self.know;
        let here = self
            .left
            .entry(unit.area)
            .or_insert_with(|| know.units_of_in(know.me, unit.area).count() as i32);
        *here -= 1;
    }
}

/// Сколько ещё своих отрядов можно поставить в область этим наступлением.
fn room(know: &Know<'_>, area: AreaId, extra: i32) -> i32 {
    let mine = know.units_of_in(know.me, area).count() as i32 + extra;
    let cap = i32::from(know.capacity(area)).min(5);
    (cap - mine).max(0)
}

/// Оценить нападение на область этими отрядами.
fn attack_estimate(ctx: &mut Ctx<'_>, area: AreaId, units: &[&Unit]) -> Option<(Estimate, i32)> {
    let know = &ctx.know;
    let enemy = know.enemy_owner(area, know.me)?;
    let world = know.is_world(area);
    let mut all: Vec<&Unit> = know
        .units_of_in(know.me, area)
        .filter(|u| !u.routed)
        .collect();
    all.extend_from_slice(units);
    let attackers = combat::attackers(know, know.me, &all, world);
    let defenders = combat::defenders(know, enemy, area);
    let stake = know.area_value(area, know.me) + know.area_value(area, enemy) / 2;
    let samples = ctx.params.samples;
    let estimate = combat::estimate(&attackers, &defenders, 1, samples, &mut ctx.rng);
    Some((estimate, stake))
}

/// Ценность ожидаемого боя.
fn attack_value(know: &Know<'_>, estimate: &Estimate, stake: i32, area: AreaId) -> i32 {
    let _ = know;
    let _ = area;
    estimate.win * stake / 1000 + estimate.defender_loss * W.kill_share / 100
        - estimate.attacker_loss * W.loss_share / 100
}

/// Порог вероятности победы для нападения на область.
fn min_win(know: &Know<'_>, area: AreaId) -> i32 {
    let objective = know.objectives_at(area).next().is_some();
    if objective {
        W.attack_min_win_objective
    } else {
        W.attack_min_win
    }
}

/// Собрать план наступления на систему из отрядов `movers`.
pub fn build_plan(ctx: &mut Ctx<'_>, system: SystemId, movers: &[Mover<'_>]) -> Plan {
    build_plan_with(ctx, system, movers, true, false)
}

/// То же, с запретом нападения (`allow_attack == false`): так корабли уступают
/// нападение наземным отрядам.
fn build_plan_with(
    ctx: &mut Ctx<'_>,
    system: SystemId,
    movers: &[Mover<'_>],
    allow_attack: bool,
    hold_voids: bool,
) -> Plan {
    let threats = ctx.params.threats;
    let areas: Vec<AreaId> = ctx.know.board().areas_of(system).map(|a| a.id).collect();
    let contested_now = areas
        .iter()
        .copied()
        .find(|&a| ctx.know.status(a, ctx.know.me) == AreaStatus::Contested);

    // Варианты нападения.
    let mut best_attack: Option<(i32, AreaId, Vec<usize>)> = None;
    for &area in &areas {
        let status = ctx.know.status(area, ctx.know.me);
        if !matches!(status, AreaStatus::Enemy | AreaStatus::Contested) {
            continue;
        }
        if contested_now.is_some_and(|c| c != area) {
            continue;
        }
        if !allow_attack && status == AreaStatus::Enemy {
            continue;
        }
        let mut candidates: Vec<usize> = (0..movers.len())
            .filter(|&i| movers[i].dests.contains(&area))
            .collect();
        candidates.sort_by_key(|&i| -ctx.know.unit_power(movers[i].unit));
        candidates.truncate(room(&ctx.know, area, 0) as usize);
        if candidates.is_empty() && status == AreaStatus::Enemy {
            continue;
        }
        let units: Vec<&Unit> = candidates.iter().map(|&i| movers[i].unit).collect();
        let Some((estimate, stake)) = attack_estimate(ctx, area, &units) else {
            continue;
        };
        let mut leaving = Leaving::new(&ctx.know, threats);
        leaving.hold_voids = hold_voids;
        let mut leave_cost = 0;
        {
            let mut tracker = leaving;
            for unit in &units {
                leave_cost += tracker.cost(unit);
                tracker.take(unit);
            }
        }
        let value = attack_value(&ctx.know, &estimate, stake, area) - leave_cost;
        let committed = status == AreaStatus::Contested;
        if !committed && (estimate.win < min_win(&ctx.know, area) || value <= 0) {
            continue;
        }
        let value = if committed { value.max(1) } else { value };
        if best_attack.as_ref().is_none_or(|(v, _, _)| value > *v) {
            best_attack = Some((value, area, candidates));
        }
    }

    let mut plan = Plan::default();
    let mut used = vec![false; movers.len()];
    let mut leaving = Leaving::new(&ctx.know, threats);
    leaving.hold_voids = hold_voids;
    if let Some((value, area, chosen)) = best_attack {
        plan.value += value;
        plan.attack = Some(area);
        for i in chosen {
            used[i] = true;
            leaving.take(movers[i].unit);
            plan.moves.push((movers[i].unit.id, area));
        }
    }

    // Захват ничьих миров (и пустот под удар, если боя нет).
    for &area in &areas {
        if ctx.know.status(area, ctx.know.me) != AreaStatus::Uncontrolled {
            continue;
        }
        let worth = ctx.know.area_value(area, ctx.know.me);
        let mut gain = worth;
        if !ctx.know.is_world(area) {
            gain = if plan.attack.is_none() {
                strike_potential(&ctx.know, area)
            } else {
                0
            };
        }
        if threats && ctx.know.is_world(area) {
            gain -= super::eval::risk(&ctx.know, area, ctx.know.me, worth) / 2;
        }
        let pick = (0..movers.len())
            .filter(|&i| !used[i] && movers[i].dests.contains(&area))
            .min_by_key(|&i| ctx.know.unit_value(movers[i].unit) + leaving.cost(movers[i].unit));
        let Some(i) = pick else { continue };
        let value = gain - leaving.cost(movers[i].unit) - 5;
        if value <= 0 {
            continue;
        }
        used[i] = true;
        leaving.take(movers[i].unit);
        plan.value += value;
        plan.moves.push((movers[i].unit.id, area));
        // Ценный мир под угрозой: второй отряд в охрану.
        if threats && worth >= W.objective / 2 && ctx.know.threat(area, ctx.know.me) > 0 {
            let second = (0..movers.len())
                .filter(|&i| !used[i] && movers[i].dests.contains(&area))
                .find(|&i| leaving.cost(movers[i].unit) == 0);
            if let Some(i) = second {
                used[i] = true;
                leaving.take(movers[i].unit);
                plan.value += 10;
                plan.moves.push((movers[i].unit.id, area));
            }
        }
    }

    // Сближение с целями: свободные отряды делают шаг к своим целям.
    let mut staged = 0;
    let mut order: Vec<usize> = (0..movers.len()).filter(|&i| !used[i]).collect();
    order.sort_by_key(|&i| ctx.know.approach(movers[i].unit.area));
    for i in order {
        if staged >= W.approach_units {
            break;
        }
        let unit = movers[i].unit;
        if leaving.cost(unit) > 0 {
            continue;
        }
        let here = ctx.know.approach(unit.area);
        let best = movers[i]
            .dests
            .iter()
            .copied()
            .filter(|&to| {
                !matches!(
                    ctx.know.status(to, ctx.know.me),
                    AreaStatus::Enemy | AreaStatus::Contested
                )
            })
            .filter(|&to| {
                room(
                    &ctx.know,
                    to,
                    plan.moves.iter().filter(|m| m.1 == to).count() as i32,
                ) > 0
            })
            .max_by_key(|&to| ctx.know.approach(to));
        let Some(to) = best else { continue };
        let gain = (ctx.know.approach(to) - here) * W.approach / 100;
        if gain <= 5 {
            continue;
        }
        used[i] = true;
        leaving.take(unit);
        staged += 1;
        plan.value += gain;
        plan.moves.push((unit.id, to));
    }

    // Подкрепление своих областей под угрозой.
    if threats {
        for &area in &areas {
            if ctx.know.status(area, ctx.know.me) != AreaStatus::Friendly {
                continue;
            }
            let threat = ctx.know.threat(area, ctx.know.me);
            let mut defence = ctx.know.defence(area, ctx.know.me);
            if threat <= defence {
                continue;
            }
            let worth = ctx.know.area_value(area, ctx.know.me);
            let mut extra = 0;
            for i in 0..movers.len() {
                if used[i] || !movers[i].dests.contains(&area) || room(&ctx.know, area, extra) == 0
                {
                    continue;
                }
                if defence >= threat {
                    break;
                }
                // Перекладывать оборону с одной угрожаемой области на другую незачем.
                let source = movers[i].unit.area;
                if ctx.know.owners(source).contains(&ctx.know.me)
                    && ctx.know.threat(source, ctx.know.me) > 0
                {
                    continue;
                }
                let cost = leaving.cost(movers[i].unit);
                let power = ctx.know.unit_power(movers[i].unit);
                let gain = worth * power.min(threat - defence) / threat.max(1) / 3 - cost;
                if gain <= 0 {
                    continue;
                }
                used[i] = true;
                leaving.take(movers[i].unit);
                defence += power;
                extra += 1;
                plan.value += gain;
                plan.moves.push((movers[i].unit.id, area));
            }
        }
    }
    plan
}

/// Сколько даст удар с орбиты из пустоты: лучшая соседняя чужая планета без бастиона.
fn strike_potential(know: &Know<'_>, void: AreaId) -> i32 {
    know.board()
        .links(void)
        .iter()
        .filter(|l| l.border.is_none() && know.is_world(l.to))
        .filter(|l| know.status(l.to, know.me) == AreaStatus::Enemy)
        .filter(|l| know.bastion_in(l.to).is_none())
        .map(|l| {
            let units = know.units_in(l.to).count() as i32;
            units.min(2) * W.strike_damage
        })
        .max()
        .unwrap_or(0)
}

/// Ценность наступления на систему при планировании: лучший план по всем источникам.
pub fn plan_value(ctx: &mut Ctx<'_>, system: SystemId) -> i32 {
    let mut sources: Vec<Option<SystemId>> = vec![None];
    sources.extend(ctx.know.open_neighbours(system).into_iter().map(Some));
    let mut best = 0;
    for source in sources {
        let movers = planned_movers(&ctx.know, system, source);
        if movers.is_empty() {
            continue;
        }
        let plan = build_plan(ctx, system, &movers);
        best = best.max(plan.value);
    }
    best
}

/// Перемещение кораблей или наземных отрядов наступлением.
pub fn move_units(ctx: &mut Ctx<'_>, request: &DecisionRequest, system: SystemId) -> Command {
    let ships = matches!(request.kind, stars_core::DecisionKind::MoveShips { .. });
    // Точная досягаемость из вариантов.
    let mut reach: BTreeMap<UnitId, Vec<AreaId>> = BTreeMap::new();
    for option in &request.options {
        if let Command::MoveUnit { unit, to } = option {
            reach.entry(*unit).or_default().push(*to);
        }
    }
    let movers: Vec<Mover<'_>> = reach
        .iter()
        .filter_map(|(id, dests)| {
            let unit = ctx.know.view.units.iter().find(|u| u.id == *id)?;
            Some(Mover {
                unit,
                dests: dests.clone(),
            })
        })
        .collect();
    let plan = if ships {
        ship_plan(ctx, system, &movers)
    } else {
        build_plan(ctx, system, &movers)
    };
    let choice = plan
        .moves
        .first()
        .map(|&(unit, to)| Command::MoveUnit { unit, to })
        .filter(|c| request.options.contains(c));
    choice.unwrap_or(Command::Done)
}

/// Корабли: нападение на чужую пустоту, если оно выгоднее нападения наземных отрядов,
/// иначе — выход в пустоты, откуда можно ударить с орбиты или провести наземные отряды.
fn ship_plan(ctx: &mut Ctx<'_>, system: SystemId, ships: &[Mover<'_>]) -> Plan {
    // Как пошли бы наземные отряды, если корабли не двигать.
    let mut ground_best = Plan::default();
    let mut ground_source = None;
    let mut sources: Vec<Option<SystemId>> = vec![None];
    sources.extend(ctx.know.open_neighbours(system).into_iter().map(Some));
    for source in sources {
        let movers: Vec<Mover<'_>> = planned_movers(&ctx.know, system, source)
            .into_iter()
            .filter(|m| m.unit.class == UnitClass::Ground)
            .collect();
        if movers.is_empty() {
            continue;
        }
        let plan = build_plan(ctx, system, &movers);
        if plan.value > ground_best.value {
            ground_best = plan;
            ground_source = source;
        }
    }
    // Корабли из других соседних систем отрезали бы наземные отряды источника.
    let allowed: Vec<Mover<'_>> = ships
        .iter()
        .filter(|m| {
            let from = ctx.know.system_of(m.unit.area);
            from == system || ground_source.is_none() || Some(from) == ground_source
        })
        .cloned()
        .collect();
    let hold = !ground_best.moves.is_empty();
    let with_attack = build_plan_with(ctx, system, &allowed, true, hold);
    if with_attack.attack.is_none()
        || ground_best.attack.is_none()
        || with_attack.value > ground_best.value
    {
        return with_attack;
    }
    // Нападают наземные отряды: корабли только подтягиваются и открывают путь.
    build_plan_with(ctx, system, &allowed, false, hold)
}

/// Орбитальный удар: всегда, если есть цель; цель — где ожидаемый урон дороже.
pub fn orbital_strike(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let Command::OrbitalStrike { from, target } = option else {
            continue;
        };
        let know = &ctx.know;
        let dice: i32 = know
            .units_of_in(know.me, *from)
            .filter(|u| !u.routed)
            .filter_map(|u| know.unit_def(u))
            .map(|d| i32::from(d.strength))
            .sum::<i32>()
            .min(8);
        let mut victims: Vec<(i32, i32)> = know
            .units_in(*target)
            .filter(|u| u.owner != know.me)
            .map(|u| {
                let health = know.unit_def(u).map_or(2, |d| i32::from(d.health));
                (health, know.unit_value(u))
            })
            .collect();
        victims.sort();
        // Ожидаемые попадания: половина кубиков.
        let mut hits = dice / 2;
        let mut value = 0;
        for (health, worth) in victims {
            if hits >= health {
                hits -= health;
                value += worth;
            }
        }
        let score = value + dice * 2 + ctx.noise() / 4;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, option.clone()));
        }
    }
    best.map_or(Command::Done, |(_, c)| c)
}
