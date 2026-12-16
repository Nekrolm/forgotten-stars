//! Компьютерные соперники.
//!
//! Бот получает от сессии тот же запрос решения и тот же урезанный вид партии, что и клиент
//! человека, и отвечает той же командой (`stars_core::session::Participant`). Доступа
//! к скрытой информации у него нет. Случайность у каждого бота своя, с явным зерном, поэтому
//! партия ботов воспроизводится по зерну.
//!
//! - [`simple`]: случайные боты для прогонов и тестов (`random`, `aggressive`).
//! - [`heuristic`]: эвристический бот, настоящий соперник, на трёх уровнях сложности
//!   (`easy`, `normal`, `hard`).
//!
//! Устройство эвристического бота, его оценка и политики по видам решений описаны
//! в `docs/ai.md`.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use stars_core::content::Content;
use stars_core::player::Seat;
use stars_core::session::{LoggedCommand, Participant};

pub mod heuristic;
pub mod simple;

pub use heuristic::{HeuristicBot, Level};
pub use simple::{AggressiveBot, RandomBot};

/// Вид бота по имени: для консоли, моста и тестов.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BotKind {
    /// Случайный: для тестов и прогонов.
    Random,
    /// Случайный с тягой к драке: для тестов и прогонов.
    Aggressive,
    /// Эвристический бот, уровень «лёгкий».
    Easy,
    /// Эвристический бот, уровень «обычный».
    Normal,
    /// Эвристический бот, уровень «сложный».
    Hard,
}

impl BotKind {
    pub const ALL: [BotKind; 5] = [
        BotKind::Random,
        BotKind::Aggressive,
        BotKind::Easy,
        BotKind::Normal,
        BotKind::Hard,
    ];

    /// Уровни сложности настоящего соперника, от слабого к сильному.
    pub const LEVELS: [BotKind; 3] = [BotKind::Easy, BotKind::Normal, BotKind::Hard];

    /// Уровень эвристического бота; `None` у тестовых ботов.
    pub fn level(self) -> Option<Level> {
        match self {
            BotKind::Random | BotKind::Aggressive => None,
            BotKind::Easy => Some(Level::Easy),
            BotKind::Normal => Some(Level::Normal),
            BotKind::Hard => Some(Level::Hard),
        }
    }

    /// Зерно бота выводится из зерна партии и места, чтобы боты за одним столом
    /// не ходили одинаково.
    fn seed(game_seed: u64, seat: u8) -> u64 {
        game_seed ^ 0x5eed_b075_0000_0000 ^ (u64::from(seat) << 8)
    }

    /// Создать бота для новой партии.
    pub fn create(self, content: &Arc<Content>, game_seed: u64, seat: u8) -> Box<dyn Participant> {
        self.resume(content, game_seed, seat, 0)
    }

    /// Создать бота для продолжения партии, в которой он уже ответил `decisions` раз.
    ///
    /// Эвристический бот выводит случайность каждого решения из своего зерна и номера
    /// решения, поэтому после загрузки сохранения он ходит так же, как ходил бы без
    /// перерыва. Тестовые боты начинают свою последовательность заново.
    pub fn resume(
        self,
        content: &Arc<Content>,
        game_seed: u64,
        seat: u8,
        decisions: u64,
    ) -> Box<dyn Participant> {
        let seed = Self::seed(game_seed, seat);
        match self {
            BotKind::Random => Box::new(RandomBot::new(seed)),
            BotKind::Aggressive => Box::new(AggressiveBot::new(seed)),
            BotKind::Easy | BotKind::Normal | BotKind::Hard => {
                let level = self.level().expect("heuristic kinds have a level");
                Box::new(HeuristicBot::resumed(
                    content.clone(),
                    level,
                    seed,
                    decisions,
                ))
            }
        }
    }
}

/// Сколько ответов места уже записано в журнале: для [`BotKind::resume`].
pub fn decisions_of(log: &[LoggedCommand], seat: Seat) -> u64 {
    log.iter().filter(|logged| logged.seat == seat).count() as u64
}

impl fmt::Display for BotKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BotKind::Random => "random",
            BotKind::Aggressive => "aggressive",
            BotKind::Easy => "easy",
            BotKind::Normal => "normal",
            BotKind::Hard => "hard",
        })
    }
}

impl FromStr for BotKind {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "random" => Ok(BotKind::Random),
            "aggressive" => Ok(BotKind::Aggressive),
            "easy" => Ok(BotKind::Easy),
            "normal" => Ok(BotKind::Normal),
            "hard" => Ok(BotKind::Hard),
            other => Err(format!(
                "unknown bot `{other}`: random, aggressive, easy, normal or hard"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stars_core::session::{Controller, Progress, Session};
    use stars_core::{GameConfig, Pending};

    fn content() -> Arc<Content> {
        Arc::new(Content::builtin().unwrap())
    }

    fn session(content: &Arc<Content>, seed: u64, kind: BotKind) -> Session {
        let config = GameConfig::new(seed, "duel", &["wardens", "choir"]);
        let controllers = (0..2)
            .map(|seat| Controller::Agent(kind.create(content, seed, seat)))
            .collect();
        Session::start(content.clone(), config, controllers).unwrap()
    }

    #[test]
    fn bots_answer_only_with_listed_options() {
        let content = content();
        for kind in BotKind::ALL {
            let mut session = session(&content, 3, kind);
            for _ in 0..200 {
                let Pending::Decisions(requests) = session.game().pending() else {
                    break;
                };
                let request = &requests[0];
                let view = session.view(request.seat);
                let mut bot = kind.create(&content, 3, request.seat.0);
                let command = bot.decide(request, &view);
                assert!(request.options.contains(&command), "{kind}: {command:?}");
                session.step().unwrap();
            }
        }
    }

    #[test]
    fn bot_games_are_reproducible_from_the_seed() {
        let content = content();
        for kind in [BotKind::Aggressive, BotKind::Normal] {
            let mut a = session(&content, 11, kind);
            let mut b = session(&content, 11, kind);
            assert_eq!(a.run().unwrap(), Progress::GameOver);
            assert_eq!(b.run().unwrap(), Progress::GameOver);
            assert_eq!(a.log(), b.log());
            assert_eq!(a.result(), b.result());
        }
    }

    #[test]
    fn bot_kinds_parse_from_names() {
        for kind in BotKind::ALL {
            assert_eq!(kind.to_string().parse::<BotKind>(), Ok(kind));
        }
        assert!("clever".parse::<BotKind>().is_err());
    }

    /// Бот, продолженный из сохранения, ходит так же, как без перерыва.
    #[test]
    fn a_resumed_heuristic_bot_plays_on_as_without_a_break() {
        let content = content();
        let seed = 21;
        let mut whole = session(&content, seed, BotKind::Hard);
        assert_eq!(whole.run().unwrap(), Progress::GameOver);

        let mut first = session(&content, seed, BotKind::Hard);
        for _ in 0..300 {
            first.step().unwrap();
        }
        let save = first.save();
        let controllers = (0..2u8)
            .map(|seat| {
                let made = decisions_of(&save.commands, Seat(seat));
                Controller::Agent(BotKind::Hard.resume(&content, seed, seat, made))
            })
            .collect();
        let mut resumed = Session::resume(content.clone(), &save, controllers).unwrap();
        assert_eq!(resumed.run().unwrap(), Progress::GameOver);
        assert_eq!(resumed.log(), whole.log());
    }
}
