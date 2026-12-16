//! Компьютерные соперники.
//!
//! Бот получает от сессии тот же запрос решения и тот же урезанный вид партии, что и клиент
//! человека, и отвечает той же командой (`stars_core::session::Participant`). Доступа
//! к скрытой информации у него нет. Случайность у каждого бота своя, с явным зерном, поэтому
//! партия ботов воспроизводится по зерну.
//!
//! Сейчас есть случайные боты для прогонов и тестов, см. «Компьютерные соперники»
//! в `docs/architecture.md`. Эвристический бот появится на этапе M4.

use std::fmt;
use std::str::FromStr;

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

fn pick<'a>(rng: &mut Rng, options: &'a [Command]) -> &'a Command {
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

/// Вид бота по имени: для консоли и тестов.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotKind {
    Random,
    Aggressive,
}

impl BotKind {
    pub const ALL: [BotKind; 2] = [BotKind::Random, BotKind::Aggressive];

    /// Создать бота. Зерно бота выводится из зерна партии и места, чтобы боты за одним
    /// столом не ходили одинаково.
    pub fn create(self, game_seed: u64, seat: u8) -> Box<dyn Participant> {
        let seed = game_seed ^ 0x5eed_b075_0000_0000 ^ (u64::from(seat) << 8);
        match self {
            BotKind::Random => Box::new(RandomBot::new(seed)),
            BotKind::Aggressive => Box::new(AggressiveBot::new(seed)),
        }
    }
}

impl fmt::Display for BotKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BotKind::Random => "random",
            BotKind::Aggressive => "aggressive",
        })
    }
}

impl FromStr for BotKind {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "random" => Ok(BotKind::Random),
            "aggressive" => Ok(BotKind::Aggressive),
            other => Err(format!("unknown bot `{other}`: random or aggressive")),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use stars_core::content::Content;
    use stars_core::session::{Controller, Progress, Session};
    use stars_core::{GameConfig, Pending};

    fn session(seed: u64, kind: BotKind) -> Session {
        let content = Arc::new(Content::builtin().unwrap());
        let config = GameConfig::new(seed, "duel", &["wardens", "choir"]);
        let controllers = (0..2)
            .map(|seat| Controller::Agent(kind.create(seed, seat)))
            .collect();
        Session::start(content, config, controllers).unwrap()
    }

    #[test]
    fn bots_answer_only_with_listed_options() {
        for kind in BotKind::ALL {
            let mut session = session(3, kind);
            for _ in 0..200 {
                let Pending::Decisions(requests) = session.game().pending() else {
                    break;
                };
                let request = &requests[0];
                let view = session.view(request.seat);
                let mut bot = kind.create(3, request.seat.0);
                let command = bot.decide(request, &view);
                assert!(request.options.contains(&command));
                session.step().unwrap();
            }
        }
    }

    #[test]
    fn bot_games_are_reproducible_from_the_seed() {
        let mut a = session(11, BotKind::Aggressive);
        let mut b = session(11, BotKind::Aggressive);
        assert_eq!(a.run().unwrap(), Progress::GameOver);
        assert_eq!(b.run().unwrap(), Progress::GameOver);
        assert_eq!(a.log(), b.log());
        assert_eq!(a.result(), b.result());
    }

    #[test]
    fn bot_kinds_parse_from_names() {
        for kind in BotKind::ALL {
            assert_eq!(kind.to_string().parse::<BotKind>(), Ok(kind));
        }
        assert!("clever".parse::<BotKind>().is_err());
    }
}
