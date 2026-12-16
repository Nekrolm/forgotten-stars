//! Настоящие сокеты на петле с портом, выбранным системой: партии на двоих–четверых
//! сценарными клиентами до конца, сверка с локальным повтором журнала, скрытое не уходит
//! чужим местам; мусор на уровне байтов не роняет сервер; переподключение после обрыва.

mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use serde_json::Value;
use stars_ai::BotKind;
use stars_core::SetupMode;
use stars_core::player::Seat;
use stars_core::session::replay;
use stars_net::client::{ClientEvent, ClientLimits, JoinOptions, NetClient, Phase};
use stars_net::lobby::RoomSettings;
use stars_net::protocol::{BotName, MAX_SERVER_FRAME, SeatChoice};
use stars_net::server::{NetSave, Server, ServerConfig, ServerHandle};
use stars_net::transport::TcpTransport;

fn temp_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("stars-net-tcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn spawn(settings: RoomSettings, autosave: Option<PathBuf>) -> ServerHandle {
    let config = ServerConfig {
        host_key: Some("host-key".into()),
        autosave,
        ..ServerConfig::default()
    };
    ServerHandle::spawn("127.0.0.1:0", move |_| {
        Server::new(content(), config, settings)
    })
    .unwrap()
}

/// Клиент поверх настоящего сокета, запоминающий каждый полученный кадр.
fn spied(port: u16, options: JoinOptions) -> (NetClient, Arc<Mutex<Vec<Vec<u8>>>>) {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let link = TcpTransport::new(stream, MAX_SERVER_FRAME, 1 << 20).unwrap();
    let (spy, log) = Spy::new(Box::new(link));
    (NetClient::with_transport(Box::new(spy), options), log)
}

fn poll_all(clients: &mut [NetClient]) {
    for client in clients.iter_mut() {
        client.poll();
    }
}

/// Сыграть партию: места `seats` (`None` — человек-сценарий, иначе бот сервера).
fn play_over_tcp(seats: &[Option<BotKind>], mode: SetupMode, seed: u64) {
    let save_path = temp_file(&format!("game-{seed}-{}.json", seats.len()));
    let settings = RoomSettings {
        players: u8::try_from(seats.len()).unwrap(),
        mode,
        seed: Some(seed),
        ..RoomSettings::default()
    };
    let mut server = spawn(settings, Some(save_path.clone()));
    let port = server.port();
    let humans: Vec<usize> = (0..seats.len()).filter(|&i| seats[i].is_none()).collect();
    let mut clients = Vec::new();
    let mut logs = Vec::new();
    for (n, _) in humans.iter().enumerate() {
        let options = JoinOptions {
            host_key: (n == 0).then(|| "host-key".to_owned()),
            ..options(&format!("P{n}"))
        };
        let (client, log) = spied(port, options);
        clients.push(client);
        logs.push(log);
    }
    wait_until("welcome", 20, || {
        poll_all(&mut clients);
        clients
            .iter()
            .all(|c| c.phase() == Phase::Lobby && c.lobby().is_some())
    });
    for (client, &seat) in clients.iter_mut().zip(&humans) {
        client.take_seat(u8::try_from(seat).unwrap());
    }
    for (index, bot) in seats.iter().enumerate() {
        if let Some(kind) = bot {
            clients[0].set_seat(
                u8::try_from(index).unwrap(),
                SeatChoice::Bot {
                    bot: BotName(*kind),
                },
            );
        }
    }
    wait_until("seats", 20, || {
        poll_all(&mut clients);
        clients[0]
            .lobby()
            .is_some_and(|lobby| lobby.blocker.as_deref() == Some("not_ready"))
            && clients.iter().all(|c| {
                c.lobby()
                    .is_some_and(|l| l.blocker.as_deref() == Some("not_ready"))
            })
    });
    for client in &mut clients {
        client.set_ready(true);
    }
    wait_until("ready", 20, || {
        poll_all(&mut clients);
        clients[0]
            .lobby()
            .is_some_and(|lobby| lobby.blocker.is_none())
    });
    clients[0].start();
    let mut pickers: Vec<Picker> = (0..clients.len())
        .map(|n| Picker(seed * 31 + n as u64))
        .collect();
    wait_until("the game to end", 60, || {
        poll_all(&mut clients);
        for (client, picker) in clients.iter_mut().zip(&mut pickers) {
            answer(client, picker);
        }
        clients.iter().all(finished)
    });
    // Сервер дописал сохранение законченной партии; повтор журнала даёт то же состояние.
    wait_until("the final save", 20, || server.status().finished);
    server.stop();
    let save: NetSave =
        serde_json::from_str(&std::fs::read_to_string(&save_path).unwrap()).unwrap();
    let game = replay(content(), &save.game).unwrap();
    assert!(game.result().is_some());
    for (client, &seat) in clients.iter().zip(&humans) {
        let local = game.view(Seat(u8::try_from(seat).unwrap()));
        assert_eq!(
            client.view().unwrap(),
            &local,
            "seat {seat} sees the replayed game"
        );
        assert_eq!(client.seat(), Some(u8::try_from(seat).unwrap()));
    }
    let tokens: Vec<String> = clients
        .iter()
        .map(|c| c.token().unwrap().to_owned())
        .collect();
    for (n, (log, &seat)) in logs.iter().zip(&humans).enumerate() {
        check_no_hidden_information(&log.lock().unwrap(), seat, &tokens, n);
    }
    std::fs::remove_file(&save_path).ok();
}

/// Скрытое не уходит чужим: события только общие и свои, вид и запрос — свои,
/// ни журнала команд, ни чужих токенов.
fn check_no_hidden_information(frames: &[Vec<u8>], seat: usize, tokens: &[String], own: usize) {
    assert!(frames.len() > 10);
    for frame in frames {
        let text = std::str::from_utf8(frame).unwrap();
        for (n, token) in tokens.iter().enumerate() {
            if n != own {
                assert!(!text.contains(token.as_str()), "a foreign token leaked");
            }
        }
        assert!(!text.contains("\"commands\""), "a command log leaked");
        assert!(!text.contains("\"state_hash\""), "a save leaked");
        let message: Value = serde_json::from_slice(frame).unwrap();
        if !matches!(message["msg"].as_str(), Some("update" | "sync")) {
            continue;
        }
        let message = &message["data"];
        for event in message["events"].as_array().unwrap() {
            let visibility = &event["visibility"];
            assert!(
                visibility["to"] == "public" || visibility["seat"] == seat,
                "seat {seat} got {event}"
            );
        }
        assert_eq!(message["view"]["viewer"], seat);
        if !message["request"].is_null() {
            assert_eq!(message["request"]["seat"], seat);
        }
        if !message["view"]["decision"].is_null() {
            assert_eq!(message["view"]["decision"]["seat"], seat);
        }
    }
}

#[test]
fn two_humans_play_a_whole_game_over_tcp() {
    play_over_tcp(&[None, None], SetupMode::Preset, 4);
}

#[test]
fn three_seats_with_a_bot_play_over_tcp() {
    play_over_tcp(&[None, Some(BotKind::Normal), None], SetupMode::Preset, 7);
}

#[test]
fn four_humans_build_the_board_and_play_over_tcp() {
    play_over_tcp(&[None, None, None, None], SetupMode::Full, 5);
}

#[test]
fn garbage_bytes_do_not_take_the_server_down() {
    let mut server = spawn(RoomSettings::default(), None);
    let port = server.port();
    // Длина больше предела, обрыв посреди кадра, мусор без кадров.
    for bytes in [
        vec![0xff, 0xff, 0xff, 0xff, 1, 2, 3],
        vec![0, 0, 0, 50, b'{'],
        b"GET / HTTP/1.1\r\nHost: x\r\n\r\n".to_vec(),
        vec![0, 0, 0, 0],
    ] {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(&bytes).unwrap();
        drop(stream);
    }
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(&[0xff, 0xff, 0xff, 0xff]).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut reply = Vec::new();
    let _ = stream.read_to_end(&mut reply);
    assert!(
        String::from_utf8_lossy(&reply).contains("violation"),
        "the server says why it closes"
    );
    // Сервер жив: настоящий клиент входит в лобби.
    let mut client = NetClient::connect(
        JoinOptions {
            address: "127.0.0.1".into(),
            port,
            ..options("After")
        },
        ClientLimits::default(),
    );
    wait_until("welcome after garbage", 20, || {
        client.poll();
        client.lobby().is_some()
    });
    server.stop();
    client.poll();
    wait_until("shutdown notice", 20, || {
        client.poll();
        client.phase() == Phase::Closed
    });
}

#[test]
fn a_client_reconnects_by_itself_after_a_dropped_connection() {
    let mut server = spawn(RoomSettings::default(), None);
    let port = server.port();
    let connect = |name: &str, host: bool| {
        NetClient::connect(
            JoinOptions {
                address: "127.0.0.1".into(),
                port,
                host_key: host.then(|| "host-key".to_owned()),
                ..options(name)
            },
            ClientLimits {
                retry_ms: 50,
                ..ClientLimits::default()
            },
        )
    };
    let mut clients = vec![connect("Host", true), connect("Guest", false)];
    wait_until("lobby", 20, || {
        poll_all(&mut clients);
        clients.iter().all(|c| c.lobby().is_some())
    });
    clients[0].take_seat(0);
    clients[1].take_seat(1);
    wait_until("seated", 20, || {
        poll_all(&mut clients);
        clients.iter().all(|c| {
            c.lobby()
                .is_some_and(|l| l.blocker.as_deref() == Some("not_ready"))
        })
    });
    for client in &mut clients {
        client.set_ready(true);
    }
    wait_until("ready", 20, || {
        poll_all(&mut clients);
        clients[0].lobby().is_some_and(|l| l.blocker.is_none())
    });
    clients[0].start();
    let mut pickers = [Picker(1), Picker(2)];
    let mut answers = 0;
    wait_until("some moves", 30, || {
        poll_all(&mut clients);
        for (client, picker) in clients.iter_mut().zip(&mut pickers) {
            answers += usize::from(answer(client, picker));
        }
        answers >= 12
    });
    clients[1].drop_connection();
    assert_eq!(clients[1].phase(), Phase::Reconnecting);
    let mut seen = Vec::new();
    wait_until("reconnected", 30, || {
        poll_all(&mut clients);
        seen.extend(clients[1].take_events());
        clients[1].phase() == Phase::Game
    });
    assert!(seen.contains(&ClientEvent::ConnectionLost));
    assert!(seen.contains(&ClientEvent::Reconnected));
    assert!(
        seen.iter()
            .any(|e| matches!(e, ClientEvent::Update { sync: true, .. }))
    );
    wait_until("the game to end after the return", 60, || {
        poll_all(&mut clients);
        for (client, picker) in clients.iter_mut().zip(&mut pickers) {
            answer(client, picker);
        }
        clients.iter().all(finished)
    });
    server.stop();
}
