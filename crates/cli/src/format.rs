//! Читаемые строки журнала событий для консоли.

use stars_core::board::{AreaId, Board, Border, SystemId};
use stars_core::event::{EventKind, PlacementSource};
use stars_core::player::Seat;
use stars_core::session::Session;

fn area(board: &Board, id: AreaId) -> String {
    let area = board.area(id);
    match area.world() {
        Some(world) => world.id.clone(),
        None => format!("void {:?} of {}", area.quadrant, system(board, area.system)),
    }
}

fn system(board: &Board, id: SystemId) -> String {
    board.system(id).tile.clone()
}

fn border(border: Border) -> String {
    match border {
        Border::Vertical { x, y } => format!("|{x},{y}"),
        Border::Horizontal { x, y } => format!("_{x},{y}"),
    }
}

/// Строка для события или `None`, если событие слишком мелкое для журнала.
pub fn event(board: &Board, session: &Session, kind: &EventKind) -> Option<String> {
    let who = |seat: Seat| session.config().factions[seat.index()].clone();
    let at = |id: AreaId| area(board, id);
    Some(match kind {
        EventKind::GameStarted { first_player } => {
            format!("game starts, {} goes first", who(*first_player))
        }
        EventKind::SystemsDealt { seat, tiles } => {
            format!("{} receives systems {}", who(*seat), tiles.join(", "))
        }
        EventKind::SystemPlaced {
            seat,
            tile,
            side,
            rotation,
            x,
            y,
            ..
        } => format!(
            "{} places {tile} side {side:?} turned {rotation} at ({x},{y})",
            who(*seat)
        ),
        EventKind::StructurePlaced {
            seat, kind, area, ..
        } => format!("{} sets up a {kind:?} on {}", who(*seat), at(*area)),
        EventKind::ObjectivePlaced { seat, owner, area } => format!(
            "{} puts an objective of {} on {}",
            who(*seat),
            who(*owner),
            at(*area)
        ),
        EventKind::ForcesReturned {
            seat,
            units,
            structures,
        } => format!(
            "{} returns {} units and {} structures that do not fit",
            who(*seat),
            units.len(),
            structures.len()
        ),
        EventKind::ObjectivesReturned { seat, owner, count } => format!(
            "{} cannot place {count} objectives of {}",
            who(*seat),
            who(*owner)
        ),
        EventKind::StormPlaced { seat, border: b } => {
            format!("{} places a storm at {}", who(*seat), border(*b))
        }
        EventKind::SetupFinished => "setup finished".to_owned(),
        EventKind::RoundStarted { round } => format!("\n=== round {round}"),
        EventKind::PhaseStarted { phase } => format!("--- {phase:?}"),
        EventKind::OrderPlaced { seat, system: s } => {
            format!("{} places an order on {}", who(*seat), system(board, *s))
        }
        EventKind::TurnSkipped { seat } => format!("{} has no order to reveal", who(*seat)),
        EventKind::OrderRevealed {
            seat,
            system: s,
            kind,
        } => {
            format!("{} reveals {kind:?} on {}", who(*seat), system(board, *s))
        }
        EventKind::OrderDeferred { seat, kind, .. } => {
            format!("{} puts {kind:?} on the event deck", who(*seat))
        }
        EventKind::UnitPurchased {
            seat,
            kind,
            area,
            materiel,
            ..
        } => format!("{} buys {kind} on {} for {materiel}", who(*seat), at(*area)),
        EventKind::StructurePurchased {
            seat,
            kind,
            area,
            materiel,
            ..
        } => format!(
            "{} builds {kind:?} on {} for {materiel}",
            who(*seat),
            at(*area)
        ),
        EventKind::AssetGained { seat, kind } => format!("{} gains {kind:?}", who(*seat)),
        EventKind::UnitMoved { unit, from, to, .. } => {
            format!("unit {} moves {} -> {}", unit.0, at(*from), at(*to))
        }
        EventKind::CombatStarted {
            area,
            attacker,
            defender,
        } => format!(
            "COMBAT on {}: {} attacks {}",
            at(*area),
            who(*attacker),
            who(*defender)
        ),
        EventKind::DiceRolled { seat, faces } => format!("{} rolls {faces:?}", who(*seat)),
        EventKind::CombatCardsDrawn { seat, count } => {
            format!("{} draws {count} combat cards", who(*seat))
        }
        EventKind::ExecutionRoundStarted { round } => format!("- execution round {round}"),
        EventKind::CombatCardRevealed { seat, card } => {
            format!("{} plays {}", who(*seat), card.0)
        }
        EventKind::CardUnitAbility {
            card,
            active: false,
            ..
        } => format!("  unit ability of {} is inactive", card.0),
        EventKind::CardAbilityDeclined { seat, card } => {
            format!("  {} declines an ability of {}", who(*seat), card.0)
        }
        EventKind::DieGained { seat, face, rolled } => format!(
            "  {} gains a {} die showing {face:?}",
            who(*seat),
            if *rolled { "rolled" } else { "set" }
        ),
        EventKind::DiceLost {
            seat,
            face,
            count,
            spent,
        } => format!(
            "  {} {} {count} {face:?} dice",
            who(*seat),
            if *spent { "spends" } else { "loses" }
        ),
        EventKind::DieRerolled { seat, from, to } => {
            format!("  {} rerolls a die {from:?} -> {to:?}", who(*seat))
        }
        EventKind::DieConverted { seat, from, to } => {
            format!("  {} turns a die {from:?} -> {to:?}", who(*seat))
        }
        EventKind::CombatTokenGained { seat, face, .. } => {
            format!("  {} gains a {face:?} token", who(*seat))
        }
        EventKind::CombatTokensLost { seat, face, count } => {
            format!("  {} loses {count} {face:?} tokens", who(*seat))
        }
        EventKind::UnitRouted { owner, area, .. } => {
            format!("  {} has a unit routed on {}", who(*owner), at(*area))
        }
        EventKind::CombatantRallied { owner, area, .. } => {
            format!("  {} rallies a unit on {}", who(*owner), at(*area))
        }
        EventKind::ReinforcementDestroyed { owner, area, .. } => {
            format!(
                "  {} loses a reinforcement token on {}",
                who(*owner),
                at(*area)
            )
        }
        EventKind::ReinforcementsCommitted { seat, count } if *count > 0 => {
            format!("{} commits {count} reinforcements", who(*seat))
        }
        EventKind::DamageAssessed { seat, damage, .. } if *damage > 0 => {
            format!("{} takes {damage} damage", who(*seat))
        }
        EventKind::MoraleCompared { attacker, defender } => {
            format!("morale {attacker} against {defender}")
        }
        EventKind::CombatDecided { winner, by, .. } => {
            format!("{} wins the combat ({by:?})", who(*winner))
        }
        EventKind::UnitsRetreated {
            seat, units, to, ..
        } => format!(
            "{} retreats {} units to {}",
            who(*seat),
            units.len(),
            at(*to)
        ),
        EventKind::StructureCaptured { kind, area, to, .. } => {
            format!("{} captures {kind:?} on {}", who(*to), at(*area))
        }
        EventKind::StructureDestroyed {
            kind, area, cause, ..
        } => {
            format!("{kind:?} on {} destroyed ({cause:?})", at(*area))
        }
        EventKind::OrbitalStrikeStarted {
            seat,
            target,
            ships,
            ..
        } => format!(
            "{} strikes {} with {} ships",
            who(*seat),
            at(*target),
            ships.len()
        ),
        EventKind::UnitDestroyed {
            owner,
            kind,
            area,
            cause,
            ..
        } => format!("{} loses {kind} on {} ({cause:?})", who(*owner), at(*area)),
        EventKind::FactionAbilityUsed { seat, .. } => {
            format!("{} uses the faction ability", who(*seat))
        }
        EventKind::UnitReplaced {
            seat,
            old_kind,
            kind,
            area,
            ..
        } => format!(
            "{} replaces {old_kind} with {kind} on {}",
            who(*seat),
            at(*area)
        ),
        EventKind::CombatCardDiscarded { seat, card } => {
            format!("  {} discards {}", who(*seat), card.0)
        }
        EventKind::DamageStepRepeated { .. } => "  the damage step repeats".to_owned(),
        EventKind::CombatUpgradePurchased {
            seat,
            card,
            replaced,
            materiel,
        } => format!(
            "{} buys {} instead of {} for {materiel}",
            who(*seat),
            card.0,
            replaced.0
        ),
        EventKind::OrderUpgradePurchased {
            seat,
            upgrade,
            materiel,
        } => format!("{} buys {} for {materiel}", who(*seat), upgrade.0),
        EventKind::UnitPlaced {
            seat,
            kind,
            area,
            source: PlacementSource::Setup,
            ..
        } => format!("{} sets up a {kind} on {}", who(*seat), at(*area)),
        EventKind::UnitPlaced {
            seat, kind, area, ..
        } => format!("{} places a free {kind} on {}", who(*seat), at(*area)),
        EventKind::MaterielGained { seat, gained, .. } => {
            format!("{} gains {gained} materiel", who(*seat))
        }
        EventKind::MaterielSpent { seat, amount } => {
            format!("{} spends {amount} materiel", who(*seat))
        }
        EventKind::ObjectiveCollected { seat, area, total } => format!(
            "{} collects the objective on {} ({total} in total)",
            who(*seat),
            at(*area)
        ),
        EventKind::UnitsRallied { seat, units } => {
            format!("{} rallies {} units", who(*seat), units.len())
        }
        EventKind::EventCardsDrawn { seat, count } => {
            format!("{} draws {count} event cards", who(*seat))
        }
        EventKind::EventCardChosen { seat, card } => {
            format!("{} keeps the event {}", who(*seat), card.0)
        }
        EventKind::EventCardRevealed { seat, card } => {
            format!("{} reveals the event {} for the storm", who(*seat), card.0)
        }
        EventKind::EventCardResolved { seat, card } => {
            format!("{} resolves {}", who(*seat), card.0)
        }
        EventKind::StormMoved {
            seat,
            from,
            to,
            direction,
        } => format!(
            "{} moves a storm {} -> {} ({direction:?})",
            who(*seat),
            border(*from),
            border(*to)
        ),
        EventKind::StormStayed { seat, .. } => format!("{} cannot move any storm", who(*seat)),
        EventKind::StormMoveCancelled { seat, storm } => format!(
            "the storm move of {} is cancelled ({} stays)",
            who(*seat),
            border(*storm)
        ),
        EventKind::OrderUpgradeUsed { seat, upgrade } => {
            format!("{} uses the order upgrade {}", who(*seat), upgrade.0)
        }
        EventKind::StructureSwapped {
            seat,
            area,
            from,
            to,
        } => format!(
            "{} turns the {from:?} on {} into a {to:?}",
            who(*seat),
            at(*area)
        ),
        EventKind::EventTokenAdded { seat, kind } => {
            format!("{} puts a {kind:?} token on the event deck", who(*seat))
        }
        EventKind::SchemeEntered { seat, card } => {
            format!("{} puts the scheme {} into play", who(*seat), card.0)
        }
        EventKind::SchemeDiscarded { seat, card } => {
            format!(
                "{} returns the scheme {} to the event deck",
                who(*seat),
                card.0
            )
        }
        EventKind::SchemeUsed { seat, card } => {
            format!(
                "{} discards the scheme {} for its effect",
                who(*seat),
                card.0
            )
        }
        EventKind::CombatCardPlayedForIcons { seat, card } => {
            format!("  {} adds the icons of {}", who(*seat), card.0)
        }
        EventKind::CombatIconsBorrowed { seat, card, to } => format!(
            "  {} borrows the icons of {} from {}",
            who(*to),
            card.0,
            who(*seat)
        ),
        EventKind::ReinforcementPlaced { seat, .. } => {
            format!("  {} adds a free reinforcement", who(*seat))
        }
        EventKind::AssetLost { seat, kind } => format!("{} loses a {kind:?}", who(*seat)),
        EventKind::MaterielLost { seat, amount } => {
            format!("{} loses {amount} materiel", who(*seat))
        }
        EventKind::UnitsWithdrawn {
            seat,
            units,
            from,
            to,
        } => format!(
            "  {} withdraws {} units from {} to {}",
            who(*seat),
            units.len(),
            at(*from),
            at(*to)
        ),
        EventKind::OrderShifted {
            seat,
            system: s,
            top,
        } => format!(
            "{} moves an order to the {} of the stack on {}",
            who(*seat),
            if *top { "top" } else { "bottom" },
            system(board, *s)
        ),
        EventKind::StrikeAimed { seat, .. } => format!("  {} aims the strike", who(*seat)),
        EventKind::FirstPlayerPassed { seat } => format!("{} becomes first player", who(*seat)),
        EventKind::PlayerEliminated { seat } => format!("*** {} is ELIMINATED", who(*seat)),
        EventKind::GameEnded { result } => {
            let winners: Vec<String> = result.winners.iter().map(|&s| who(s)).collect();
            format!(
                "\n*** game over: {} ({:?})",
                winners.join(" and "),
                result.reason
            )
        }
        _ => return None,
    })
}
