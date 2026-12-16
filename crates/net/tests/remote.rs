//! Мостовой слой со строками JSON: сервер хозяина в потоке и два клиента, как их видит
//! `GameClient` в Godot: лобби, партия до конца, обрыв и возврат, продолжение партии
//! из сохранения сервера.

mod common;

use common::*;
use serde_json::{Value, json};
use stars_net::remote::{HostedServer, RemoteSession};

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn connect(port: u16, name: &str, extra: Value) -> RemoteSession {
    let mut options = json!({"address": "127.0.0.1", "port": port, "name": name});
    for (key, value) in extra.as_object().unwrap() {
        options[key] = value.clone();
    }
    RemoteSession::connect(&options.to_string()).unwrap()
}

/// Опросить сеть и забрать пачки, как кадр клиента в Godot.
fn frame(session: &mut RemoteSession, notices: &mut Vec<Value>) -> usize {
    let polled = parse(&session.poll());
    notices.extend(polled["notices"].as_array().unwrap().iter().cloned());
    let updates = parse(&session.take_updates());
    let updates = updates.as_array().unwrap();
    for update in updates {
        let viewer = &update["view"]["viewer"];
        for event in update["events"].as_array().unwrap() {
            let visibility = &event["visibility"];
            assert!(visibility["to"] == "public" || &visibility["seat"] == viewer);
        }
    }
    updates.len()
}

fn act(session: &mut RemoteSession, action: Value) {
    let answer = parse(&session.lobby_action(&action.to_string()));
    assert_eq!(answer["ok"], true, "{answer}");
}

fn lobby(session: &RemoteSession) -> Value {
    parse(&session.lobby())
}

#[test]
fn two_bridge_sessions_play_through_the_json_api() {
    let dir = std::env::temp_dir().join(format!("stars-net-remote-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let save = dir.join("hosted.json");
    let options = json!({
        "room": {"players": 3, "mode": "preset", "seed": 12, "grace_secs": 1},
        "port": 0,
        "bind": "127.0.0.1",
        "password": "pw",
        "autosave": save.to_string_lossy(),
        "bot_pace_ms": 0,
    });
    let mut server = HostedServer::start(content(), &options.to_string()).unwrap();
    let port = server.port();
    let host_key = server.host_key().to_owned();
    let mut host = connect(
        port,
        "Host",
        json!({"host_key": host_key, "password": "pw"}),
    );
    let mut guest = connect(port, "Guest", json!({"password": "pw"}));
    let mut wrong = connect(port, "Wrong", json!({"password": "nope"}));
    let (mut host_notes, mut guest_notes, mut wrong_notes) = (vec![], vec![], vec![]);
    wait_until("lobby", 20, || {
        frame(&mut host, &mut host_notes);
        frame(&mut guest, &mut guest_notes);
        frame(&mut wrong, &mut wrong_notes);
        !lobby(&host).is_null() && !lobby(&guest).is_null() && !wrong_notes.is_empty()
    });
    assert_eq!(wrong_notes[0]["kind"], "closed");
    assert_eq!(wrong_notes[0]["reason"], "password");
    assert!(host.is_host());
    assert!(!guest.is_host());

    act(&mut host, json!({"action": "take_seat", "seat": 0}));
    act(&mut guest, json!({"action": "take_seat", "seat": 1}));
    act(
        &mut guest,
        json!({"action": "set_faction", "faction": "remnant"}),
    );
    act(
        &mut host,
        json!({"action": "set_seat", "seat": 2, "occupant": {"kind": "bot", "bot": "easy"}}),
    );
    let bad = parse(&host.lobby_action(r#"{"action": "drop_tables"}"#));
    assert_eq!(bad["ok"], false);
    wait_until("seated", 20, || {
        frame(&mut host, &mut host_notes);
        frame(&mut guest, &mut guest_notes);
        lobby(&host)["blocker"] == "not_ready" && lobby(&host)["seats"][1]["faction"] == "remnant"
    });
    act(&mut host, json!({"action": "set_ready", "ready": true}));
    act(&mut guest, json!({"action": "set_ready", "ready": true}));
    wait_until("ready", 20, || {
        frame(&mut host, &mut host_notes);
        frame(&mut guest, &mut guest_notes);
        lobby(&host)["blocker"].is_null()
    });
    act(&mut host, json!({"action": "start"}));
    wait_until("started", 20, || {
        frame(&mut host, &mut host_notes);
        frame(&mut guest, &mut guest_notes);
        host.is_started() && guest.is_started()
    });
    assert_eq!(host.human_seat(), 0);
    assert_eq!(guest.human_seat(), 1);
    assert_eq!(parse(&guest.view())["players"][1]["faction"], "remnant");
    let presence = parse(&host.presence());
    assert_eq!(presence[2]["bot"], "easy");
    assert_eq!(host.take_events(), "[]");

    // Партия: отвечаем, когда мост говорит, что ход за нами; на полпути гость рвёт связь.
    let mut pickers = [Picker(3), Picker(4)];
    let mut answers = 0;
    let mut dropped = false;
    wait_until("the game to end", 90, || {
        let mut done = true;
        for (index, session) in [&mut host, &mut guest].into_iter().enumerate() {
            let notes = if index == 0 {
                &mut host_notes
            } else {
                &mut guest_notes
            };
            frame(session, notes);
            let status = parse(&session.status());
            assert_eq!(status["bot_to_move"], false);
            done &= status["finished"] == true;
            if status["human_to_move"] == true {
                let request = parse(&session.request());
                let count = request["options"].as_array().unwrap().len();
                let pick = pickers[index].pick(count);
                let answer = parse(&session.submit_option(i64::try_from(pick).unwrap()));
                assert_eq!(answer["ok"], true, "{answer}");
                assert_eq!(answer["events"], json!([]));
                // Ответ в пути: второй раз ответить нельзя.
                assert_eq!(parse(&session.status())["human_to_move"], false);
                assert_eq!(session.request(), "null");
                answers += 1;
            }
        }
        if answers == 30 && !dropped {
            dropped = true;
            guest.drop_connection();
        }
        done
    });
    assert!(answers > 30);
    let kinds = |notes: &[Value]| -> Vec<String> {
        notes
            .iter()
            .map(|n| n["kind"].as_str().unwrap().to_owned())
            .collect()
    };
    let guest_kinds = kinds(&guest_notes);
    assert!(guest_kinds.contains(&"connection_lost".to_owned()));
    assert!(guest_kinds.contains(&"reconnected".to_owned()));
    let host_kinds = kinds(&host_notes);
    assert!(host_kinds.contains(&"left".to_owned()));
    assert!(host_kinds.contains(&"returned".to_owned()));
    let view = parse(&host.view());
    assert_eq!(view["finished"], true);
    wait_until("final save", 20, || {
        parse(&server.status())["finished"] == true
    });
    server.stop();
    assert_eq!(parse(&server.status())["stopped"], true);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_host_resumes_a_saved_network_game() {
    let dir = std::env::temp_dir().join(format!("stars-net-resume-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let save = dir.join("hosted.json");
    let options = json!({
        "room": {"players": 2, "seed": 3},
        "port": 0,
        "bind": "127.0.0.1",
        "autosave": save.to_string_lossy(),
        "bot_pace_ms": 0,
    });
    let mut server = HostedServer::start(content(), &options.to_string()).unwrap();
    let key = server.host_key().to_owned();
    let mut host = connect(server.port(), "Host", json!({"host_key": key}));
    let mut notes = vec![];
    wait_until("lobby", 20, || {
        frame(&mut host, &mut notes);
        !lobby(&host).is_null()
    });
    act(&mut host, json!({"action": "take_seat", "seat": 0}));
    act(
        &mut host,
        json!({"action": "set_seat", "seat": 1, "occupant": {"kind": "bot", "bot": "random"}}),
    );
    act(&mut host, json!({"action": "set_ready", "ready": true}));
    wait_until("ready", 20, || {
        frame(&mut host, &mut notes);
        lobby(&host)["blocker"].is_null()
    });
    act(&mut host, json!({"action": "start"}));
    let mut picker = Picker(8);
    let mut answers = 0;
    wait_until("moves", 30, || {
        frame(&mut host, &mut notes);
        if parse(&host.status())["human_to_move"] == true {
            if answers >= 10 {
                return true;
            }
            let count = parse(&host.request())["options"].as_array().unwrap().len();
            host.submit_option(i64::try_from(picker.pick(count)).unwrap());
            answers += 1;
        }
        false
    });
    let view = host.view();
    // Хозяин выходит: сервер останавливается с сохранением.
    server.stop();
    wait_until("closed", 20, || {
        frame(&mut host, &mut notes);
        notes
            .iter()
            .any(|n| n["kind"] == "closed" && n["reason"] == "shutdown")
    });
    // Другой ключ хозяина: сервер продолжает партию и узнаёт хозяина по новому ключу.
    let options = json!({"resume": save.to_string_lossy(), "port": 0, "bind": "127.0.0.1",
        "autosave": save.to_string_lossy()});
    let server = HostedServer::start(content(), &options.to_string()).unwrap();
    let key = server.host_key().to_owned();
    let mut host = connect(server.port(), "Host", json!({"host_key": key}));
    wait_until("resumed", 20, || {
        frame(&mut host, &mut notes);
        host.is_started()
    });
    assert_eq!(host.view(), view);
    assert_eq!(parse(&host.status())["human_to_move"], true);
    drop(server);
    std::fs::remove_dir_all(&dir).ok();
}
