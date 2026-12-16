//! Простые боты для прогонов и тестов: равномерно случайный и тянущийся к драке.
//!
//! Их поведение закреплено: на них опираются сценарные тесты клиента и дымовые прогоны.
//! Менять его без нужды нельзя.

use stars_core::orders::OrderKind;
use stars_core::rng::Rng;
use stars_core::session::Participant;
use stars_core::view::GameView;
use stars_core::{Command, DecisionKind, DecisionRequest};

/// Выбирает любой допустимый вариант с равной вероятностью.
#[derive(Debug, Clone)]
pub struct RandomBot {
    rng: Rng,
}

impl RandomBot {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::from_seed(seed),
        }
    }
}

pub(crate) fn pick<'a>(rng: &mut Rng, options: &'a [Command]) -> &'a Command {
    let bound = u32::try_from(options.len()).expect("few options");
    &options[rng.below(bound) as usize]
}

impl Participant for RandomBot {
    fn decide(&mut self, request: &DecisionRequest, _view: &GameView) -> Command {
        pick(&mut self.rng, &request.options).clone()
    }
}

/// Случайный бот, который тянется к драке: чаще кладёт наступления, исполняет их,
/// двигает отряды до последнего и бьёт с орбиты. Нужен, чтобы прогоны часто проходили
/// через бой и удар.
#[derive(Debug, Clone)]
pub struct AggressiveBot {
    rng: Rng,
}

impl AggressiveBot {
    /// Из скольких раз бот выбирает предпочтительный вариант, если такой есть: 7 из 8.
    const PREFERENCE: u32 = 8;
    /// Из скольких раз бот заходит в лавку улучшений: 1 из 4.
    const SHOPPING: u32 = 4;

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::from_seed(seed),
        }
    }

    fn preferred(command: &Command) -> bool {
        matches!(
            command,
            Command::MoveUnit { .. }
                | Command::OrbitalStrike { .. }
                | Command::Execute
                | Command::PlaceOrder {
                    kind: OrderKind::Advance,
                    ..
                }
        )
    }
}

impl Participant for AggressiveBot {
    fn decide(&mut self, request: &DecisionRequest, _view: &GameView) -> Command {
        // Снабжение нужно на отряды: в лавке улучшений бот покупает лишь иногда.
        if matches!(request.kind, DecisionKind::BuyUpgrades { .. })
            && request.options.contains(&Command::Done)
            && self.rng.below(Self::SHOPPING) != 0
        {
            return Command::Done;
        }
        let preferred: Vec<Command> = request
            .options
            .iter()
            .filter(|command| Self::preferred(command))
            .cloned()
            .collect();
        if !preferred.is_empty() && self.rng.below(Self::PREFERENCE) != 0 {
            return pick(&mut self.rng, &preferred).clone();
        }
        pick(&mut self.rng, &request.options).clone()
    }
}
