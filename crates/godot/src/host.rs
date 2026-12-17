//! Сессия партии для клиента: всё, что мост делает, без единого типа Godot.
//!
//! Клиент обменивается с мостом строками JSON. Здесь эти строки разбираются и собираются,
//! поэтому протокол проверяется обычными тестами Rust без запуска Godot. Класс
//! `StarsSession` в `lib.rs` только передаёт строки сюда и обратно.
//!
//! Клиент сидит на одном месте (место человека) и получает только то, что видит это место:
//! вид партии, свой запрос решения и свои события. Полного состояния клиент не получает
//! никогда, а ход бота виден ему только через события, без самой команды бота: в команде
//! может быть скрытое, например вид положенного приказа.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stars_ai::{BotKind, decisions_of};
use stars_core::content::Content;
use stars_core::event::Event;
use stars_core::player::Seat;
use stars_core::session::{Controller, LoggedCommand, Progress, SaveGame, Session};
use stars_core::{Command, GameConfig, Pending, SetupMode};

/// Соль зерна советчика, чтобы его случайность не совпадала со случайностью бота
/// на том же месте в другой партии.
const ADVISOR_SALT: u64 = 0xad71_5e00;

/// Кто сидит на месте: человек за этим клиентом или бот заданного вида.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatKind {
    Human,
    Bot(BotKind),
}

impl SeatKind {
    fn parse(text: &str) -> Result<Self, String> {
        match text {
            "human" => Ok(SeatKind::Human),
            other => other.parse().map(SeatKind::Bot),
        }
    }

    fn name(self) -> String {
        match self {
            SeatKind::Human => "human".into(),
            SeatKind::Bot(kind) => kind.to_string(),
        }
    }
}

/// Настройки новой партии от клиента.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct NewGame {
    seed: u64,
    /// Готовая раскладка; по умолчанию — раскладка для числа мест.
    #[serde(default)]
    setup: Option<String>,
    /// `preset` (готовая раскладка, по умолчанию) или `full` (полная подготовка).
    #[serde(default)]
    mode: SetupMode,
    /// Фракции по местам. По умолчанию — фракции раскладки в её порядке.
    #[serde(default)]
    factions: Option<Vec<String>>,
    /// Кто на каждом месте: `human` или вид бота (`easy`, `normal`, `hard`; для тестов
    /// `random` и `aggressive`). Человек ровно один.
    seats: Vec<String>,
    #[serde(default)]
    first_player: Option<u8>,
}

/// Сохранение клиента: сохранение партии из ядра и кто сидел на местах.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ClientSave {
    seats: Vec<String>,
    game: SaveGame,
}

/// Партия, которую ведёт клиент.
#[derive(Debug)]
pub struct Host {
    session: Session,
    /// Данные игры: нужны советчику обучения ([`Host::suggest`]).
    content: Arc<Content>,
    seats: Vec<SeatKind>,
    human: Seat,
}

fn parse_seats(names: &[String]) -> Result<(Vec<SeatKind>, Seat), String> {
    let seats = names
        .iter()
        .map(|name| SeatKind::parse(name))
        .collect::<Result<Vec<_>, _>>()?;
    let humans: Vec<usize> = seats
        .iter()
        .enumerate()
        .filter(|(_, kind)| **kind == SeatKind::Human)
        .map(|(index, _)| index)
        .collect();
    let [human] = humans.as_slice() else {
        return Err(format!(
            "exactly one seat must be human, got {}",
            humans.len()
        ));
    };
    let human = Seat(u8::try_from(*human).map_err(|_| "too many seats")?);
    Ok((seats, human))
}

/// Участники по местам. При продолжении партии (`log`) бот узнаёт, сколько решений он уже
/// принял, и продолжает свою последовательность случайности с того же места.
fn controllers(
    content: &Arc<Content>,
    seats: &[SeatKind],
    seed: u64,
    log: &[LoggedCommand],
) -> Vec<Controller> {
    seats
        .iter()
        .enumerate()
        .map(|(index, kind)| match kind {
            SeatKind::Human => Controller::External,
            SeatKind::Bot(bot) => {
                let seat = u8::try_from(index).expect("few seats");
                let made = decisions_of(log, Seat(seat));
                Controller::Agent(bot.resume(content, seed, seat, made))
            }
        })
        .collect()
}

fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("protocol values always serialize")
}

/// Ответ об ошибке в общем виде: `{"ok": false, "error": {"kind": ..., "message": ...}}`.
pub fn error_json(kind: &str, message: &str) -> String {
    to_json(&json!({"ok": false, "error": {"kind": kind, "message": message}}))
}

impl Host {
    /// Начать партию по настройкам клиента.
    pub fn start(content: Arc<Content>, config_json: &str) -> Result<Self, String> {
        let config: NewGame = serde_json::from_str(config_json).map_err(|e| e.to_string())?;
        let setup = config.setup.unwrap_or_default();
        let factions = match config.factions {
            Some(factions) => factions,
            None => {
                let preset = if setup.is_empty() {
                    content.default_setup(config.seats.len())
                } else {
                    content.setup(&setup)
                };
                preset
                    .ok_or_else(|| format!("no setup `{setup}` for {} seats", config.seats.len()))?
                    .factions
                    .clone()
            }
        };
        let (seats, human) = parse_seats(&config.seats)?;
        let game_config = GameConfig {
            seed: config.seed,
            setup,
            factions,
            first_player: config.first_player.map(Seat),
            mode: config.mode,
        };
        let controllers = controllers(&content, &seats, config.seed, &[]);
        let session =
            Session::start(content.clone(), game_config, controllers).map_err(|e| e.to_string())?;
        Ok(Self {
            session,
            content,
            seats,
            human,
        })
    }

    /// Продолжить партию из сохранения клиента ([`Host::save`]).
    pub fn resume(content: Arc<Content>, save_json: &str) -> Result<Self, String> {
        let save: ClientSave = serde_json::from_str(save_json).map_err(|e| e.to_string())?;
        let (seats, human) = parse_seats(&save.seats)?;
        let controllers = controllers(&content, &seats, save.game.config.seed, &save.game.commands);
        let session =
            Session::resume(content.clone(), &save.game, controllers).map_err(|e| e.to_string())?;
        Ok(Self {
            session,
            content,
            seats,
            human,
        })
    }

    pub fn human(&self) -> Seat {
        self.human
    }

    /// Вид партии глазами человека.
    pub fn view(&self) -> String {
        to_json(&self.session.view(self.human))
    }

    /// Запрос решения к человеку или `null`.
    pub fn request(&self) -> String {
        to_json(&self.session.request(self.human))
    }

    /// Ждёт ли ядро ответа от какого-нибудь бота.
    fn bot_to_move(&self) -> bool {
        self.session
            .game()
            .pending()
            .requests()
            .iter()
            .any(|request| matches!(self.seats.get(request.seat.index()), Some(SeatKind::Bot(_))))
    }

    /// Короткая сводка для цикла клиента: окончена ли партия, ждут ли человека или бота.
    pub fn status(&self) -> String {
        to_json(&json!({
            "finished": self.session.is_finished(),
            "human_to_move": self.session.request(self.human).is_some(),
            "bot_to_move": self.bot_to_move(),
            "human": self.human,
            "can_restart_order": self.session.can_restart_order(self.human),
            "can_undo": self.session.can_undo(self.human),
            "final_options": self.session.final_options(self.human),
        }))
    }

    fn take_human_events(&mut self) -> Vec<Event> {
        self.session.take_events(self.human)
    }

    /// Забрать накопленные события, видимые человеку.
    pub fn take_events(&mut self) -> String {
        let events = self.take_human_events();
        to_json(&events)
    }

    /// Ответ человека. Команду клиент берёт из вариантов запроса как есть.
    pub fn submit(&mut self, command_json: &str) -> String {
        let command: Command = match serde_json::from_str(command_json) {
            Ok(command) => command,
            Err(error) => return error_json("parse", &error.to_string()),
        };
        match self.session.submit(self.human, command) {
            Ok(_) => {
                let events = self.take_human_events();
                to_json(&json!({"ok": true, "events": events}))
            }
            Err(error) => to_json(&json!({
                "ok": false,
                "error": {"kind": "rule", "message": error.to_string(), "rule": error},
            })),
        }
    }

    /// Ответ человека вариантом его текущего запроса по номеру в `options`. Клиенту
    /// не нужно собирать команду: номер варианта однозначно её задаёт.
    pub fn submit_option(&mut self, index: usize) -> String {
        let Some(request) = self.session.request(self.human) else {
            return error_json("no_decision", "no decision is expected from the human");
        };
        let Some(command) = request.options.get(index) else {
            return error_json(
                "index",
                &format!("option {index} of {}", request.options.len()),
            );
        };
        let command = serde_json::to_string(command).expect("commands serialize");
        self.submit(&command)
    }

    /// Дать ответить одному боту. События — только видимые человеку; команда бота
    /// не возвращается.
    pub fn step_bot(&mut self) -> String {
        if !self.bot_to_move() {
            return match self.session.game().pending() {
                Pending::GameOver => to_json(&json!({"progress": "game_over"})),
                Pending::Decisions(requests) => {
                    let seats: Vec<Seat> = requests.iter().map(|r| r.seat).collect();
                    to_json(&json!({"progress": "waiting", "seats": seats}))
                }
            };
        }
        match self.session.step() {
            Ok(Progress::Applied { seat, .. }) => {
                let events = self.take_human_events();
                to_json(&json!({"progress": "applied", "seat": seat, "events": events}))
            }
            Ok(Progress::WaitingForExternal(seats)) => {
                to_json(&json!({"progress": "waiting", "seats": seats}))
            }
            Ok(Progress::GameOver) => to_json(&json!({"progress": "game_over"})),
            Err(error) => to_json(&json!({"progress": "error", "message": error.to_string()})),
        }
    }

    /// Подсказка для обучения: номер варианта текущего запроса человека, который выбрал бы
    /// за него бот уровня «обычный», или `-1`, если запроса нет. Бот видит то же, что
    /// человек (вид партии его места), и не трогает случайность партии: его зерно
    /// выводится из зерна партии, места и числа уже принятых человеком решений, поэтому
    /// подсказка на одном и том же решении всегда одна и та же. Решает бот, клиент только
    /// подсвечивает вариант; игрок волен выбрать другой.
    pub fn suggest(&self) -> i64 {
        let Some(request) = self.session.request(self.human) else {
            return -1;
        };
        let view = self.session.view(self.human);
        let made = decisions_of(self.session.log(), self.human);
        let mut advisor = BotKind::Normal.resume(
            &self.content,
            self.session.config().seed ^ ADVISOR_SALT,
            self.human.0,
            made,
        );
        let command = advisor.decide(&request, &view);
        request
            .options
            .iter()
            .position(|option| *option == command)
            .and_then(|index| i64::try_from(index).ok())
            .unwrap_or(-1)
    }

    /// Начать текущий приказ человека заново: его перемещения и покупки отменяются.
    /// Доступно, когда `status().can_restart_order`. Ответ как у [`Host::submit`]; вид партии
    /// и запрос клиент берёт заново.
    pub fn restart_order(&mut self) -> String {
        match self.session.restart_order(self.human) {
            Ok(_) => {
                let events = self.take_human_events();
                to_json(&json!({"ok": true, "events": events}))
            }
            Err(error) => error_json("no_restart", &error.to_string()),
        }
    }

    /// Отменить последнее действие человека: выкладку при подготовке поля, перемещение
    /// или покупку. Доступно, когда `status().can_undo`. Ответ как у [`Host::submit`];
    /// вид партии и запрос клиент берёт заново.
    pub fn undo(&mut self) -> String {
        match self.session.undo(self.human) {
            Ok(_) => {
                let events = self.take_human_events();
                to_json(&json!({"ok": true, "events": events}))
            }
            Err(error) => error_json("no_undo", &error.to_string()),
        }
    }

    /// Сохранение клиента: места и сохранение партии.
    pub fn save(&self) -> String {
        to_json(&ClientSave {
            seats: self.seats.iter().map(|kind| kind.name()).collect(),
            game: self.session.save(),
        })
    }
}

/// Данные игры, нужные клиенту для показа: фракции с отрядами и постройками, боевые карты,
/// карты событий, улучшения приказов (к какому приказу относится каждое), раскладки, имена
/// всех видов событий (`event_kinds`). Геометрия поля приходит в виде партии (`board`).
pub fn content_json(content: &Content) -> String {
    let setups: Vec<Value> = content
        .setups()
        .iter()
        .map(|setup| json!({"id": setup.id, "factions": setup.factions}))
        .collect();
    to_json(&json!({
        "core_version": stars_core::VERSION,
        "factions": content.factions(),
        "combat_cards": content.combat_cards().cards(),
        "event_cards": content.events().cards(),
        "order_upgrades": content.order_upgrades().upgrades(),
        "setups": setups,
        "systems": content.systems().tiles(),
        "event_kinds": stars_core::event::EventKind::NAMES,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stars_core::view::GameView;
    use stars_core::{DecisionKind, DecisionRequest};

    fn content() -> Arc<Content> {
        Arc::new(Content::builtin().unwrap())
    }

    fn host(seed: u64) -> Host {
        Host::start(
            content(),
            &format!(r#"{{"seed": {seed}, "seats": ["human", "random"]}}"#),
        )
        .unwrap()
    }

    /// Подсказка обучения всегда указывает на допустимый вариант, повторяется на том же
    /// решении и не меняет партию; партия, где человек слушает подсказки, доходит до конца.
    #[test]
    fn suggestions_are_legal_and_stable() {
        let mut host = Host::start(
            content(),
            r#"{"seed": 7, "seats": ["human", "easy"], "factions": ["wardens", "choir"]}"#,
        )
        .unwrap();
        assert!(!host.take_events().is_empty());
        for _ in 0..20_000 {
            let status: Value = serde_json::from_str(&host.status()).unwrap();
            if status["finished"] == true {
                assert_eq!(host.suggest(), -1);
                return;
            }
            if status["bot_to_move"] == true {
                host.step_bot();
                continue;
            }
            let before = host.save();
            let index = host.suggest();
            assert!(index >= 0, "no suggestion for {}", host.request());
            assert_eq!(host.suggest(), index);
            assert_eq!(host.save(), before, "a suggestion must not change the game");
            let answer: Value =
                serde_json::from_str(&host.submit_option(usize::try_from(index).unwrap())).unwrap();
            assert_eq!(answer["ok"], true, "{answer}");
        }
        panic!("the game did not end");
    }

    /// Сыграть партию до конца: человек выбирает первый вариант. Возвращает число ответов
    /// человека и все полученные клиентом события.
    fn play_out(host: &mut Host) -> (usize, Vec<Value>) {
        let mut answers = 0;
        let mut events: Vec<Value> = serde_json::from_str(&host.take_events()).unwrap();
        for _ in 0..20_000 {
            let status: Value = serde_json::from_str(&host.status()).unwrap();
            if status["finished"] == true {
                return (answers, events);
            }
            if status["bot_to_move"] == true {
                let step: Value = serde_json::from_str(&host.step_bot()).unwrap();
                assert_eq!(step["progress"], "applied", "{step}");
                events.extend(step["events"].as_array().unwrap().iter().cloned());
                continue;
            }
            let request: DecisionRequest = serde_json::from_str(&host.request()).unwrap();
            let last = request.options.len() - 1;
            let answer: Value = serde_json::from_str(&host.submit_option(last)).unwrap();
            assert_eq!(answer["ok"], true, "{answer}");
            events.extend(answer["events"].as_array().unwrap().iter().cloned());
            answers += 1;
        }
        panic!("the game did not end");
    }

    #[test]
    fn a_human_plays_a_game_to_the_end_through_json() {
        let mut host = host(5);
        let (answers, events) = play_out(&mut host);
        assert!(answers > 10);
        assert_eq!(events.first().unwrap()["event"], "game_started");
        assert_eq!(events.last().unwrap()["event"], "game_ended");
        let view: GameView = serde_json::from_str(&host.view()).unwrap();
        assert!(view.finished);
        assert!(view.result.is_some());
        assert_eq!(host.request(), "null");
        let step: Value = serde_json::from_str(&host.step_bot()).unwrap();
        assert_eq!(step["progress"], "game_over");
    }

    #[test]
    fn the_client_never_sees_the_other_seats_private_events() {
        let mut host = host(9);
        let (_, events) = play_out(&mut host);
        for event in &events {
            let visibility = &event["visibility"];
            assert!(
                visibility["to"] == "public" || visibility["seat"] == 0,
                "{event}"
            );
        }
        // Свои личные события доходят.
        assert!(events.iter().any(|e| e["event"] == "own_order_placed"));
    }

    #[test]
    fn illegal_and_malformed_commands_are_rejected_without_changing_the_game() {
        let mut host = host(2);
        let before = host.save();
        let rule: Value = serde_json::from_str(&host.submit(r#"{"command":"defer"}"#)).unwrap();
        assert_eq!(rule["ok"], false);
        assert_eq!(rule["error"]["kind"], "rule");
        let parse: Value = serde_json::from_str(&host.submit("{not json")).unwrap();
        assert_eq!(parse["error"]["kind"], "parse");
        let index: Value = serde_json::from_str(&host.submit_option(10_000)).unwrap();
        assert_eq!(index["error"]["kind"], "index");
        assert_eq!(host.save(), before);
    }

    #[test]
    fn a_saved_game_resumes_at_the_same_decision() {
        let mut host = host(3);
        for _ in 0..3 {
            while serde_json::from_str::<Value>(&host.status()).unwrap()["bot_to_move"] == true {
                host.step_bot();
            }
            let request: DecisionRequest = serde_json::from_str(&host.request()).unwrap();
            let option = serde_json::to_string(&request.options[0]).unwrap();
            host.submit(&option);
        }
        let save = host.save();
        let resumed = Host::resume(content(), &save).unwrap();
        assert_eq!(resumed.view(), host.view());
        assert_eq!(resumed.request(), host.request());
        assert_eq!(resumed.human(), Seat(0));
    }

    /// Сделать `answers` ответов человека (первый вариант), между ними ходят боты.
    fn advance(host: &mut Host, answers: usize) {
        for _ in 0..answers {
            while serde_json::from_str::<Value>(&host.status()).unwrap()["bot_to_move"] == true {
                host.step_bot();
            }
            if host.request() == "null" {
                return;
            }
            host.submit_option(0);
        }
    }

    #[test]
    fn a_resumed_bot_of_every_level_plays_on_as_without_a_break() {
        for level in BotKind::LEVELS {
            let config = format!(r#"{{"seed": 12, "seats": ["human", "{level}"]}}"#);
            let mut host = Host::start(content(), &config).unwrap();
            advance(&mut host, 40);
            let mut resumed = Host::resume(content(), &host.save()).unwrap();
            advance(&mut host, 60);
            advance(&mut resumed, 60);
            assert_eq!(resumed.save(), host.save(), "{level}");
        }
    }

    #[test]
    fn the_human_restarts_an_order_after_moving() {
        // Человек исполняет приказы и в первом шаге перемещения или покупки делает
        // первый ход, затем отменяет его.
        for seed in 0..8 {
            let mut host = host(seed);
            let mut pick = seed as usize;
            let before = loop {
                let status: Value = serde_json::from_str(&host.status()).unwrap();
                if status["finished"] == true {
                    break None;
                }
                assert_eq!(status["can_restart_order"], false);
                if status["bot_to_move"] == true {
                    host.step_bot();
                    continue;
                }
                let request: DecisionRequest = serde_json::from_str(&host.request()).unwrap();
                let step = matches!(
                    request.kind,
                    DecisionKind::MoveShips { .. } | DecisionKind::DeployUnits { .. }
                ) && request.options.len() > 1;
                if step {
                    break Some((host.view(), host.request()));
                }
                let index = request
                    .options
                    .iter()
                    .position(|option| *option == Command::Execute)
                    .unwrap_or_else(|| {
                        pick = pick.wrapping_mul(31).wrapping_add(7);
                        pick % request.options.len()
                    });
                host.submit_option(index);
            };
            let Some((view, request)) = before else {
                continue;
            };
            host.submit_option(0);
            let status: Value = serde_json::from_str(&host.status()).unwrap();
            if status["can_restart_order"] != true {
                continue;
            }
            let answer: Value = serde_json::from_str(&host.restart_order()).unwrap();
            assert_eq!(answer["ok"], true, "{answer}");
            assert_eq!(answer["events"][0]["event"], "order_restarted");
            assert_eq!(host.view(), view);
            assert_eq!(host.request(), request);
            let again: Value = serde_json::from_str(&host.restart_order()).unwrap();
            assert_eq!(again["error"]["kind"], "no_restart");
            return;
        }
        panic!("no seed reached a restartable order");
    }

    #[test]
    fn the_human_undoes_setup_steps_one_by_one() {
        let config = r#"{"seed": 8, "mode": "full", "seats": ["human", "random"],
            "factions": ["remnant", "choir"]}"#;
        let mut host = Host::start(content(), config).unwrap();
        // До своего первого решения подготовки.
        loop {
            let status: Value = serde_json::from_str(&host.status()).unwrap();
            if status["human_to_move"] == true {
                break;
            }
            host.step_bot();
        }
        let status: Value = serde_json::from_str(&host.status()).unwrap();
        assert_eq!(status["can_undo"], false);
        let mut trail = vec![(host.view(), host.request())];
        // Система, сторона, первые фигуры: каждое действие можно взять назад.
        for _ in 0..4 {
            let status: Value = serde_json::from_str(&host.status()).unwrap();
            let finals: Vec<u64> = status["final_options"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap())
                .collect();
            if finals.contains(&0) {
                break;
            }
            let answer: Value = serde_json::from_str(&host.submit_option(0)).unwrap();
            assert_eq!(answer["ok"], true, "{answer}");
            let status: Value = serde_json::from_str(&host.status()).unwrap();
            assert_eq!(status["can_undo"], true);
            trail.push((host.view(), host.request()));
        }
        assert!(trail.len() >= 4, "only {} steps", trail.len());
        trail.pop();
        while let Some((view, request)) = trail.pop() {
            let answer: Value = serde_json::from_str(&host.undo()).unwrap();
            assert_eq!(answer["ok"], true, "{answer}");
            assert_eq!(answer["events"][0]["event"], "step_undone");
            assert_eq!(host.view(), view);
            assert_eq!(host.request(), request);
        }
        let again: Value = serde_json::from_str(&host.undo()).unwrap();
        assert_eq!(again["error"]["kind"], "no_undo");
    }

    #[test]
    fn seats_must_have_exactly_one_human() {
        for seats in [r#"["random","random"]"#, r#"["human","human"]"#] {
            let config = format!(r#"{{"seed": 1, "seats": {seats}}}"#);
            assert!(Host::start(content(), &config).is_err());
        }
        let unknown = r#"{"seed": 1, "seats": ["human", "clever"]}"#;
        assert!(Host::start(content(), unknown).is_err());
        let second = r#"{"seed": 1, "seats": ["aggressive", "human"], "first_player": 1}"#;
        let host = Host::start(content(), second).unwrap();
        assert_eq!(host.human(), Seat(1));
        let status: Value = serde_json::from_str(&host.status()).unwrap();
        assert_eq!(status["human_to_move"], true);
    }

    /// Пока человек решает, куда двинуть шторм, запрос называет взятую карту события
    /// (`card`): клиент показывает её лицом, потому что её способность влияет на выбор.
    /// Это карта его фракции, и если он выбирал из нескольких взятых, то выбранная.
    #[test]
    fn the_storm_request_names_the_drawn_event_card() {
        let content_value: Value = serde_json::from_str(&content_json(&content())).unwrap();
        let faction_of = |card: &str| -> String {
            content_value["event_cards"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["id"] == card)
                .map(|item| item["faction"].as_str().unwrap().to_string())
                .unwrap_or_else(|| panic!("{card} is not an event card"))
        };
        let mut storms = 0;
        for seed in [3_u64, 4, 5] {
            let mut host = host(seed);
            let view: Value = serde_json::from_str(&host.view()).unwrap();
            let faction = view["players"][host.human().index()]["faction"]
                .as_str()
                .unwrap()
                .to_string();
            let mut chosen: Option<String> = None;
            for _ in 0..20_000 {
                let status: Value = serde_json::from_str(&host.status()).unwrap();
                if status["finished"] == true {
                    break;
                }
                if status["bot_to_move"] == true {
                    host.step_bot();
                    continue;
                }
                let request: Value = serde_json::from_str(&host.request()).unwrap();
                let options = request["options"].as_array().unwrap();
                let pick = options.len() - 1;
                match request["decision"].as_str().unwrap() {
                    "choose_event_card" => {
                        chosen = Some(options[pick]["card"].as_str().unwrap().to_string());
                    }
                    "move_storm" => {
                        let card = request["card"]
                            .as_str()
                            .expect("the storm request names its card");
                        assert_eq!(faction_of(card), faction, "seed {seed}: {request}");
                        if let Some(chosen) = chosen.take() {
                            assert_eq!(card, chosen, "seed {seed}");
                        }
                        storms += 1;
                    }
                    // Шторм двигать было некуда: дальше уже способность карты.
                    "resolve_event" => chosen = None,
                    _ => {}
                }
                let answer: Value = serde_json::from_str(&host.submit_option(pick)).unwrap();
                assert_eq!(answer["ok"], true, "{answer}");
            }
        }
        assert!(storms > 0, "no storm decision came to the human");
    }

    #[test]
    fn content_lists_factions_cards_and_setups() {
        let content: Value = serde_json::from_str(&content_json(&self::content())).unwrap();
        assert!(content["factions"].as_array().unwrap().len() >= 2);
        assert!(!content["combat_cards"].as_array().unwrap().is_empty());
        let upgrades = content["order_upgrades"].as_array().unwrap();
        assert!(!upgrades.is_empty());
        assert!(upgrades.iter().all(|upgrade| upgrade["order"].is_string()));
        assert!(!content["event_cards"].as_array().unwrap().is_empty());
        assert_eq!(content["setups"][0]["id"], "duel");
        assert!(content["systems"].as_array().unwrap().len() >= 16);
        let kinds = content["event_kinds"].as_array().unwrap();
        assert_eq!(kinds.len(), stars_core::event::EventKind::NAMES.len());
        assert!(kinds.iter().any(|kind| kind == "unit_moved"));
    }

    #[test]
    fn a_human_plays_a_four_player_full_setup_game_and_a_three_player_preset() {
        let full = r#"{"seed": 5, "mode": "full", "seats": ["random", "human", "aggressive", "random"],
            "factions": ["clans", "wardens", "remnant", "choir"]}"#;
        let mut host = Host::start(content(), full).unwrap();
        let view: GameView = serde_json::from_str(&host.view()).unwrap();
        assert_eq!(view.players.len(), 4);
        assert!(view.setup.is_some());
        assert!(view.board.systems().is_empty());
        let (answers, events) = play_out(&mut host);
        assert!(answers > 0);
        assert!(events.iter().any(|e| e["event"] == "system_placed"));
        assert!(events.iter().any(|e| e["event"] == "setup_finished"));

        let trio = r#"{"seed": 6, "seats": ["human", "random", "random"]}"#;
        let mut host = Host::start(content(), trio).unwrap();
        let view: GameView = serde_json::from_str(&host.view()).unwrap();
        assert_eq!(view.board.systems().len(), 9);
        assert!(view.setup.is_none());
        play_out(&mut host);
    }
}
