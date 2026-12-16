//! Сетевая игра из консоли: выделенный сервер (`stars serve`) и клиент-бот (`stars join`).
//! Логика сети — в `stars-net`; здесь только разбор параметров и печать.

use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use stars_ai::BotKind;
use stars_core::SetupMode;
use stars_core::content::Content;
use stars_core::player::Seat;
use stars_core::session::Participant;
use stars_net::client::{ClientEvent, ClientLimits, JoinOptions, NetClient, Phase};
use stars_net::lobby::{RoomSettings, TimerSettings};
use stars_net::protocol::{BotName, SeatChoice};
use stars_net::server::{NetSave, Server, ServerConfig, ServerHandle};

/// Сколько ждать после конца партии, пока клиенты дочитают итог.
const LINGER: Duration = Duration::from_secs(10);

fn number<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("bad {flag}"))
}

/// `stars serve`: выделенный сервер. Партия начинается сама, когда все места заняты
/// и люди готовы; сервер выходит, когда партия окончена и клиенты ушли.
pub fn serve(args: &[&str], content: Arc<Content>) -> Result<(), String> {
    let mut settings = RoomSettings::default();
    let mut seats: Vec<String> = Vec::new();
    let mut bind = "0.0.0.0".to_owned();
    let mut port = 7777u16;
    let mut config = ServerConfig {
        autostart: true,
        ..ServerConfig::default()
    };
    let mut resume: Option<String> = None;
    let mut players: Option<u8> = None;
    let mut timer: Option<u32> = None;
    let mut reserve = 0u32;
    let mut rest = args.iter();
    while let Some(&flag) = rest.next() {
        let mut value = || {
            rest.next()
                .copied()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--port" => port = number(flag, value()?)?,
            "--bind" => bind = value()?.to_owned(),
            "--players" => players = Some(number(flag, value()?)?),
            "--seats" => seats = value()?.split(',').map(str::to_owned).collect(),
            "--setup" => {
                settings.mode = match value()? {
                    "preset" => SetupMode::Preset,
                    "full" => SetupMode::Full,
                    other => return Err(format!("unknown setup {other}")),
                };
            }
            "--seed" => settings.seed = Some(number(flag, value()?)?),
            "--password" => config.password = Some(value()?.to_owned()),
            "--timer" => timer = Some(number(flag, value()?)?),
            "--reserve" => reserve = number(flag, value()?)?,
            "--grace" => settings.grace_secs = number(flag, value()?)?,
            "--takeover" => settings.takeover = BotName(value()?.parse()?),
            "--save" => config.autosave = Some(value()?.into()),
            "--resume" => resume = Some(value()?.to_owned()),
            "--bot-pace" => config.bot_pace_ms = number(flag, value()?)?,
            other => return Err(format!("unknown option {other}")),
        }
    }
    settings.players = players.unwrap_or(match seats.len() {
        0 => 2,
        n => u8::try_from(n).map_err(|_| "too many seats")?,
    });
    settings.timer = timer.map(|decision_secs| TimerSettings {
        decision_secs,
        reserve_secs: reserve,
    });
    settings.validate().map_err(|error| error.to_string())?;
    if !seats.is_empty() && seats.len() != usize::from(settings.players) {
        return Err(format!(
            "{} seats for {} players",
            seats.len(),
            settings.players
        ));
    }
    let choices = seats
        .iter()
        .map(|seat| stars_net::remote::seat_choice(seat))
        .collect::<Result<Vec<SeatChoice>, String>>()?;
    let address = format!("{bind}:{port}");
    let mut handle = match resume {
        Some(path) => {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
            let save: NetSave = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
            ServerHandle::spawn(&address, move |now| {
                Server::resume(content, config, &save, now)
            })?
        }
        None => ServerHandle::spawn(&address, move |_| {
            let mut server = Server::new(content, config, settings)?;
            for (seat, choice) in choices.into_iter().enumerate() {
                server.place(u8::try_from(seat).expect("few seats"), choice)?;
            }
            Ok(server)
        })?,
    };
    println!("listening on {bind}:{}", handle.port());
    let _ = std::io::stdout().flush();
    let mut over_since: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let status = handle.status();
        if let Some(error) = &status.save_error {
            eprintln!("autosave: {error}");
        }
        if status.stopped {
            break;
        }
        if status.finished {
            let since = *over_since.get_or_insert_with(Instant::now);
            if status.connections == 0 || since.elapsed() > LINGER {
                break;
            }
        }
    }
    handle.stop();
    println!("game over, server stopped");
    Ok(())
}

/// `stars join`: клиент, за которого играет бот. Нужен для проверок и чтобы занять место
/// ботом со своей машины.
pub fn join(args: &[&str], content: &Arc<Content>) -> Result<(), String> {
    let (target, rest) = args.split_first().ok_or("join needs ADDRESS:PORT")?;
    let (address, port) = target.rsplit_once(':').ok_or("join needs ADDRESS:PORT")?;
    let mut options = JoinOptions {
        address: address.trim_matches(['[', ']']).to_owned(),
        port: number("port", port)?,
        name: "bot".into(),
        ..JoinOptions::default()
    };
    let mut seat: Option<u8> = None;
    let mut faction: Option<String> = None;
    let mut bot = BotKind::Random;
    let mut quiet = false;
    let mut rest = rest.iter();
    while let Some(&flag) = rest.next() {
        let mut value = || {
            rest.next()
                .copied()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--name" => options.name = value()?.to_owned(),
            "--password" => options.password = Some(value()?.to_owned()),
            "--token" => options.token = Some(value()?.to_owned()),
            "--seat" => seat = Some(number(flag, value()?)?),
            "--faction" => faction = Some(value()?.to_owned()),
            "--bot" => bot = value()?.parse()?,
            "--quiet" => quiet = true,
            other => return Err(format!("unknown option {other}")),
        }
    }
    let mut client = NetClient::connect(options, ClientLimits::default());
    let mut participant: Option<Box<dyn Participant>> = None;
    let mut seated = false;
    let mut ready = false;
    loop {
        client.poll();
        for event in client.take_events() {
            match event {
                ClientEvent::Welcome { .. } if !quiet => {
                    println!("joined, token {}", client.token().unwrap_or("?"));
                }
                ClientEvent::Error { kind, message } => eprintln!("server: {kind}: {message}"),
                ClientEvent::Notice { kind, seat, name } if !quiet => {
                    println!("{kind:?}: {name} (seat {seat:?})");
                }
                ClientEvent::ConnectionLost => eprintln!("connection lost, reconnecting"),
                ClientEvent::Closed { reason, message } => {
                    return Err(format!("closed: {reason:?} {message}"));
                }
                _ => {}
            }
        }
        if client.phase() == Phase::Lobby
            && let Some(lobby) = client.lobby()
        {
            let you = lobby.you;
            let mine = lobby.seats.iter().find(|s| s.player == Some(you));
            match mine {
                None if !seated => {
                    let free = lobby
                        .seats
                        .iter()
                        .find(|s| s.kind == "open" && seat.is_none_or(|n| n == s.seat));
                    if let Some(free) = free {
                        client.take_seat(free.seat);
                        if faction.is_some() {
                            client.set_faction(faction.clone());
                        }
                        seated = true;
                    }
                }
                Some(place) if !place.ready && !ready => {
                    client.set_ready(true);
                    ready = true;
                }
                Some(place) if !place.ready => ready = false,
                None => seated = false,
                _ => {}
            }
        }
        if client.phase() == Phase::Game {
            if client.status().is_some_and(|s| s.finished) {
                let view = client.view().ok_or("no view")?;
                let result = view.result.as_ref().ok_or("no result")?;
                let winners: Vec<String> = result
                    .winners
                    .iter()
                    .map(|seat| view.players[seat.index()].faction.clone())
                    .collect();
                println!(
                    "finished: {} ({:?}, round {})",
                    winners.join(" and "),
                    result.reason,
                    result.round
                );
                client.leave();
                return Ok(());
            }
            if let (Some(request), Some(view)) = (client.request().cloned(), client.view()) {
                let me = client.seat().unwrap_or(0);
                let agent = participant
                    .get_or_insert_with(|| bot.create(content, 0x6a01_u64 ^ u64::from(me), me));
                let command = agent.decide(&request, view);
                debug_assert_eq!(request.seat, Seat(me));
                client.submit(command)?;
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
