//! Запасной выбор для решений без своей политики и для вариантов, которые политика
//! не разбирает сама.
//!
//! Порядок такой: если команду можно применить к копии вида партии (перемещение,
//! покупка, уничтожение, постановка отрядов, замена отряда, шторм), вариант оценивается
//! разницей оценки позиции; иначе — простым правилом по виду команды (взять жетон,
//! которого меньше; целиться в ценный чужой отряд; платить дешёвым). Равные варианты
//! разводит случайная добавка уровня, поэтому новый, ещё не известный боту вид решения
//! сводится к случайному допустимому варианту и никогда не останавливает партию.

use stars_core::combat::Combatant;
use stars_core::dice::Face;
use stars_core::{Command, DecisionRequest};

use super::Ctx;
use super::eval;
use super::know::unit_def_value;
use super::weights::W;

fn face_value(face: Face) -> i32 {
    match face {
        Face::Offence => 12,
        Face::Defence => 10,
        Face::Morale => 6,
    }
}

fn combatant_value(ctx: &Ctx<'_>, target: &Combatant) -> i32 {
    match target {
        Combatant::Unit { unit } => ctx
            .know
            .view
            .units
            .iter()
            .find(|u| u.id == *unit)
            .map_or(15, |u| ctx.know.unit_value(u)),
        Combatant::Reinforcement { .. } => W.asset_token,
        Combatant::Bastion { .. } => W.bastion_held + 20,
    }
}

/// Оценка одного варианта по виду команды.
pub fn score(ctx: &Ctx<'_>, command: &Command) -> i32 {
    if let Some(delta) = eval::delta(&ctx.know, command, ctx.params.threats) {
        return delta;
    }
    let know = &ctx.know;
    match command {
        Command::Done => 0,
        Command::Execute => 5,
        Command::ChooseAsset { kind } => 20 - i32::from(know.asset(*kind)) * 8,
        Command::TargetEnemy { target } => combatant_value(ctx, target),
        Command::RallyUnit { target } => combatant_value(ctx, target),
        Command::RoutUnit { target } => {
            let own = match target {
                Combatant::Unit { unit } => know
                    .view
                    .units
                    .iter()
                    .any(|u| u.id == *unit && u.owner == know.me),
                _ => true,
            };
            if own {
                -combatant_value(ctx, target) / 4
            } else {
                combatant_value(ctx, target) / 2
            }
        }
        Command::DestroyOwn { target } => -combatant_value(ctx, target),
        Command::GainDie { face } => face_value(*face),
        Command::RerollDie { .. } => 6,
        Command::SpendDie { face } | Command::LoseDie { face } => -face_value(*face),
        Command::ConvertDie { from } => 12 - face_value(*from),
        Command::ChooseSystem { system } => {
            // Своё в системе: чем больше своих отрядов, тем полезнее способность.
            know.board()
                .areas_of(*system)
                .map(|a| know.units_of_in(know.me, a.id).count() as i32)
                .sum::<i32>()
                * 5
        }
        Command::ChooseArea { area } => {
            if know.owners(*area).contains(&know.me) {
                10
            } else {
                5
            }
        }
        Command::BuyUnit { unit, cache, .. } => know.unit_def_of(know.me, unit).map_or(0, |def| {
            unit_def_value(def) - i32::from(def.cost) * W.materiel - if *cache { 10 } else { 0 }
        }),
        Command::BuyStructure { .. } => 20,
        _ => 0,
    }
}

/// Лучший вариант по [`score`] со случайной добавкой уровня.
pub fn choose(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    let mut best: Option<(i32, Command)> = None;
    for option in &request.options {
        let value = score(ctx, option) + ctx.noise();
        if best.as_ref().is_none_or(|(s, _)| value > *s) {
            best = Some((value, option.clone()));
        }
    }
    best.map_or_else(|| request.options[0].clone(), |(_, c)| c)
}

/// Лучший из оценённых вариантов. На уровне с перепроверкой (`Params::lookahead`) три
/// лучших варианта получают добавку: половину разницы оценки позиции после команды,
/// применённой к копии вида партии.
pub fn refine(ctx: &mut Ctx<'_>, mut scored: Vec<(i32, Command)>) -> Option<Command> {
    if ctx.params.lookahead {
        scored.sort_by_key(|(s, _)| -*s);
        for entry in scored.iter_mut().take(3) {
            if let Some(delta) = eval::delta(&ctx.know, &entry.1, ctx.params.threats) {
                entry.0 += delta / 2;
            }
        }
    }
    scored
        .into_iter()
        .fold(None, |best: Option<(i32, Command)>, (s, c)| match best {
            Some((b, _)) if b >= s => best,
            _ => Some((s, c)),
        })
        .map(|(_, c)| c)
}
