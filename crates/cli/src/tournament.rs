//! Турнир ботов: круговой прогон видов ботов по фракциям и местам на многих зёрнах.
//!
//! Состав: каждая пара разных видов ботов (для двоих) или каждый сдвиг списка ботов по
//! местам (для троих и четверых) играет на каждом зерне столько партий, сколько мест:
//! боты по очереди пересаживаются на каждое место, а фракции остаются на местах.
//! Фракции зерна берутся по кругу из всех упорядоченных наборов различных фракций, поэтому
//! на многих зёрнах каждый бот играет каждой фракцией с каждого места.
//!
//! Итог печатается таблицей; `--csv` пишет строку на каждую партию, `--json` — сводку.
//! Это инструмент для будущей настройки весов и поиска перекосов: массовые прогоны
//! отложены владельцем на поздние этапы, поэтому по умолчанию партий немного.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use serde_json::{Value, json};
use stars_ai::BotKind;
use stars_core::content::Content;
use stars_core::event::EventKind;
use stars_core::invariants;
use stars_core::player::Seat;
use stars_core::session::{Controller, Progress, Session};
use stars_core::victory::EndReason;
use stars_core::{GameConfig, SetupMode};

/// Настройки турнира.
#[derive(Debug, Clone)]
pub struct Tournament {
    pub seed: u64,
    /// Зёрен на каждый состав.
    pub seeds: u64,
    pub players: usize,
    pub bots: Vec<BotKind>,
    pub factions: Vec<String>,
    pub modes: Vec<SetupMode>,
    pub check: bool,
}

/// Одна сыгранная партия.
#[derive(Debug, Clone)]
pub struct GameRecord {
    pub seed: u64,
    pub mode: SetupMode,
    pub bots: Vec<BotKind>,
    pub factions: Vec<String>,
    pub outcome: Result<Outcome, String>,
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub winners: Vec<Seat>,
    pub reason: EndReason,
    pub round: u8,
    pub objectives: Vec<u8>,
    pub combats: u64,
    pub commands: usize,
}

fn reason_name(reason: EndReason) -> &'static str {
    match reason {
        EndReason::Objectives => "objectives",
        EndReason::LastStanding => "last_standing",
        EndReason::Elimination => "all_eliminated",
        EndReason::RoundLimit => "round_limit",
    }
}

fn mode_name(mode: SetupMode) -> &'static str {
    match mode {
        SetupMode::Preset => "preset",
        SetupMode::Full => "full",
    }
}

/// Все упорядоченные наборы из `k` различных элементов списка, в лексикографическом порядке.
fn arrangements(items: &[String], k: usize) -> Vec<Vec<String>> {
    if k == 0 {
        return vec![Vec::new()];
    }
    let mut result = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(index);
        for mut tail in arrangements(&rest, k - 1) {
            tail.insert(0, item.clone());
            result.push(tail);
        }
    }
    result
}

impl Tournament {
    /// Составы ботов по местам до пересадки.
    fn lineups(&self) -> Vec<Vec<BotKind>> {
        if self.players == 2 {
            let mut result = Vec::new();
            for (i, &a) in self.bots.iter().enumerate() {
                for &b in &self.bots[i + 1..] {
                    result.push(vec![a, b]);
                }
            }
            if result.is_empty() {
                result.push(vec![self.bots[0]; 2]);
            }
            return result;
        }
        let shifts = self.bots.len().max(1);
        (0..shifts)
            .map(|shift| {
                (0..self.players)
                    .map(|seat| self.bots[(seat + shift) % self.bots.len()])
                    .collect()
            })
            .collect()
    }

    /// Сколько партий сыграет турнир.
    pub fn games(&self) -> u64 {
        self.lineups().len() as u64 * self.seeds * self.players as u64 * self.modes.len() as u64
    }

    pub fn run(
        &self,
        content: &Arc<Content>,
        mut progress: impl FnMut(&GameRecord),
    ) -> Vec<GameRecord> {
        let faction_sets = arrangements(&self.factions, self.players);
        let mut records = Vec::new();
        for &mode in &self.modes {
            for (lineup_index, lineup) in self.lineups().iter().enumerate() {
                for s in 0..self.seeds {
                    let seed = self.seed + s;
                    let set_index = (seed as usize + lineup_index) % faction_sets.len();
                    let factions = &faction_sets[set_index];
                    for rotation in 0..self.players {
                        let bots: Vec<BotKind> = (0..self.players)
                            .map(|seat| lineup[(seat + rotation) % self.players])
                            .collect();
                        let record = self.play(content, seed, mode, &bots, factions);
                        progress(&record);
                        records.push(record);
                    }
                }
            }
        }
        records
    }

    fn play(
        &self,
        content: &Arc<Content>,
        seed: u64,
        mode: SetupMode,
        bots: &[BotKind],
        factions: &[String],
    ) -> GameRecord {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            play_game(content, seed, mode, bots, factions, self.check)
        }))
        .unwrap_or_else(|panic| {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            Err(format!("panic: {message}"))
        });
        GameRecord {
            seed,
            mode,
            bots: bots.to_vec(),
            factions: factions.to_vec(),
            outcome,
        }
    }
}

/// Предохранитель: столько команд в одной партии не бывает.
const COMMAND_LIMIT: usize = 50_000;

fn play_game(
    content: &Arc<Content>,
    seed: u64,
    mode: SetupMode,
    bots: &[BotKind],
    factions: &[String],
    check: bool,
) -> Result<Outcome, String> {
    let names: Vec<&str> = factions.iter().map(String::as_str).collect();
    let config = GameConfig {
        mode,
        ..GameConfig::preset(seed, &names)
    };
    let controllers = bots
        .iter()
        .enumerate()
        .map(|(seat, bot)| {
            Controller::Agent(bot.create(content, seed, u8::try_from(seat).expect("few seats")))
        })
        .collect();
    let mut session =
        Session::start(content.clone(), config, controllers).map_err(|e| e.to_string())?;
    let mut combats = 0;
    loop {
        if check && let Err(errors) = invariants::check(session.game()) {
            return Err(format!("invariants: {errors:?}"));
        }
        match session.step().map_err(|e| e.to_string())? {
            Progress::Applied { events, .. } => {
                combats += events
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::CombatStarted { .. }))
                    .count() as u64;
            }
            Progress::GameOver => break,
            Progress::WaitingForExternal(_) => return Err("waiting for a non-bot".into()),
        }
        if session.log().len() > COMMAND_LIMIT {
            return Err("the game does not end".into());
        }
    }
    let result = session.result().cloned().ok_or("no result")?;
    let mut objectives = vec![0; bots.len()];
    for standing in &result.standings {
        objectives[standing.seat.index()] = standing.objectives;
    }
    Ok(Outcome {
        winners: result.winners.clone(),
        reason: result.reason,
        round: result.round,
        objectives,
        combats,
        commands: session.log().len(),
    })
}

/// Накопленные итоги одного разреза (вид бота или фракция).
#[derive(Debug, Clone, Default)]
struct Tally {
    games: u64,
    /// Победы в сотых: общая победа делится между победителями.
    wins: u64,
    objectives: u64,
}

impl Tally {
    fn add(&mut self, win_share: u64, objectives: u8) {
        self.games += 1;
        self.wins += win_share;
        self.objectives += u64::from(objectives);
    }

    fn win_rate(&self) -> String {
        percent(self.wins, self.games * 100)
    }

    fn avg_objectives(&self) -> String {
        ratio(self.objectives * 100, self.games)
    }
}

/// `part / whole` в процентах с одним знаком, целочисленно.
fn percent(part: u64, whole: u64) -> String {
    if whole == 0 {
        return "-".into();
    }
    let tenths = part * 1000 / whole;
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// `hundredths / games` с двумя знаками.
fn ratio(hundredths: u64, games: u64) -> String {
    if games == 0 {
        return "-".into();
    }
    let value = hundredths / games;
    format!("{}.{:02}", value / 100, value % 100)
}

/// Сводка турнира.
#[derive(Debug, Default)]
pub struct Summary {
    games: u64,
    failures: Vec<String>,
    by_bot: BTreeMap<BotKind, Tally>,
    by_faction: BTreeMap<String, Tally>,
    by_seat: BTreeMap<usize, Tally>,
    /// Победы вида строки над видом столбца в их общих партиях (сотые) и число партий.
    head_to_head: BTreeMap<(BotKind, BotKind), (u64, u64)>,
    reasons: BTreeMap<&'static str, u64>,
    rounds: u64,
    combats: u64,
    commands: u64,
}

impl Summary {
    pub fn new(records: &[GameRecord]) -> Self {
        let mut summary = Summary::default();
        for record in records {
            summary.games += 1;
            let outcome = match &record.outcome {
                Ok(outcome) => outcome,
                Err(error) => {
                    summary
                        .failures
                        .push(format!("seed {}: {error}", record.seed));
                    continue;
                }
            };
            *summary
                .reasons
                .entry(reason_name(outcome.reason))
                .or_default() += 1;
            summary.rounds += u64::from(outcome.round);
            summary.combats += outcome.combats;
            summary.commands += outcome.commands as u64;
            let share = 100 / outcome.winners.len().max(1) as u64;
            for (seat, bot) in record.bots.iter().enumerate() {
                let won = outcome.winners.contains(&Seat(seat as u8));
                let win = if won { share } else { 0 };
                let objectives = outcome.objectives[seat];
                summary.by_bot.entry(*bot).or_default().add(win, objectives);
                summary
                    .by_faction
                    .entry(record.factions[seat].clone())
                    .or_default()
                    .add(win, objectives);
                summary
                    .by_seat
                    .entry(seat)
                    .or_default()
                    .add(win, objectives);
                for (other_seat, other) in record.bots.iter().enumerate() {
                    if other_seat == seat || other == bot {
                        continue;
                    }
                    let entry = summary.head_to_head.entry((*bot, *other)).or_default();
                    entry.0 += win;
                    entry.1 += 1;
                }
            }
        }
        summary
    }

    fn finished(&self) -> u64 {
        self.games - self.failures.len() as u64
    }

    pub fn failures(&self) -> usize {
        self.failures.len()
    }

    /// Таблица итогов для консоли.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let finished = self.finished();
        out += &format!("{} games, {} failed\n", self.games, self.failures.len());
        out += "\nby bot              games   win rate   objectives/game\n";
        for (bot, t) in &self.by_bot {
            out += &format!(
                "  {:<16} {:>6}   {:>8}   {:>8}\n",
                bot.to_string(),
                t.games,
                t.win_rate(),
                t.avg_objectives()
            );
        }
        out += "\nby faction          games   win rate   objectives/game\n";
        for (faction, t) in &self.by_faction {
            out += &format!(
                "  {:<16} {:>6}   {:>8}   {:>8}\n",
                faction,
                t.games,
                t.win_rate(),
                t.avg_objectives()
            );
        }
        out += "\nby seat             games   win rate   objectives/game\n";
        for (seat, t) in &self.by_seat {
            out += &format!(
                "  seat {:<11} {:>6}   {:>8}   {:>8}\n",
                seat,
                t.games,
                t.win_rate(),
                t.avg_objectives()
            );
        }
        if !self.head_to_head.is_empty() {
            out += "\nhead to head (row's win rate in games against column)\n";
            for (&(a, b), &(wins, games)) in &self.head_to_head {
                out += &format!(
                    "  {:<10} vs {:<10} {:>6} games   {:>8}\n",
                    a.to_string(),
                    b.to_string(),
                    games,
                    percent(wins, games * 100)
                );
            }
        }
        out += "\ngame ends\n";
        for (reason, count) in &self.reasons {
            out += &format!("  {reason:<16} {count:>6}\n");
        }
        out += &format!(
            "\naverage rounds {}, combats per game {}, commands per game {}\n",
            ratio(self.rounds * 100, finished),
            ratio(self.combats * 100, finished),
            ratio(self.commands * 100, finished)
        );
        for failure in self.failures.iter().take(10) {
            out += &format!("failure: {failure}\n");
        }
        out
    }

    /// Сводка в JSON.
    pub fn json(&self) -> Value {
        let tally = |t: &Tally| {
            json!({
                "games": t.games,
                "win_hundredths": t.wins,
                "win_rate": t.win_rate(),
                "objectives": t.objectives,
            })
        };
        let finished = self.finished();
        json!({
            "games": self.games,
            "failures": self.failures,
            "by_bot": self.by_bot.iter().map(|(k, t)| (k.to_string(), tally(t))).collect::<BTreeMap<_, _>>(),
            "by_faction": self.by_faction.iter().map(|(k, t)| (k.clone(), tally(t))).collect::<BTreeMap<_, _>>(),
            "by_seat": self.by_seat.iter().map(|(k, t)| (k.to_string(), tally(t))).collect::<BTreeMap<_, _>>(),
            "head_to_head": self.head_to_head.iter().map(|((a, b), (wins, games))| json!({
                "bot": a.to_string(), "against": b.to_string(), "games": games, "win_hundredths": wins,
            })).collect::<Vec<_>>(),
            "ends": self.reasons,
            "average_rounds_hundredths": (self.rounds * 100).checked_div(finished).unwrap_or(0),
            "combats": self.combats,
            "commands": self.commands,
        })
    }
}

/// Строки CSV: одна на партию.
pub fn csv(records: &[GameRecord]) -> String {
    let mut out = String::from(
        "seed,setup,seat,bot,faction,won,objectives,reason,round,combats,commands,error\n",
    );
    for record in records {
        for (seat, bot) in record.bots.iter().enumerate() {
            let line = match &record.outcome {
                Ok(o) => format!(
                    "{},{},{},{},{},{},{},{},{},{},{},",
                    record.seed,
                    mode_name(record.mode),
                    seat,
                    bot,
                    record.factions[seat],
                    u8::from(o.winners.contains(&Seat(seat as u8))),
                    o.objectives[seat],
                    reason_name(o.reason),
                    o.round,
                    o.combats,
                    o.commands
                ),
                Err(error) => format!(
                    "{},{},{},{},{},,,,,,,\"{}\"",
                    record.seed,
                    mode_name(record.mode),
                    seat,
                    bot,
                    record.factions[seat],
                    error.replace('"', "'")
                ),
            };
            out += &line;
            out += "\n";
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrangements_list_ordered_distinct_sets() {
        let items: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert_eq!(arrangements(&items, 2).len(), 6);
        assert_eq!(arrangements(&items, 3).len(), 6);
        assert_eq!(arrangements(&items, 1).len(), 3);
    }

    #[test]
    fn a_tiny_tournament_plays_every_lineup_from_every_seat() {
        let content = Arc::new(Content::builtin().unwrap());
        let tournament = Tournament {
            seed: 1,
            seeds: 1,
            players: 2,
            bots: vec![BotKind::Random, BotKind::Easy],
            factions: vec!["wardens".into(), "choir".into()],
            modes: vec![SetupMode::Preset],
            check: true,
        };
        assert_eq!(tournament.games(), 2);
        let records = tournament.run(&content, |_| {});
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].bots, [BotKind::Random, BotKind::Easy]);
        assert_eq!(records[1].bots, [BotKind::Easy, BotKind::Random]);
        let summary = Summary::new(&records);
        assert_eq!(summary.failures(), 0);
        assert!(summary.text().contains("easy"));
        assert_eq!(summary.json()["games"], 2);
        assert_eq!(csv(&records).lines().count(), 1 + 4);
    }
}
