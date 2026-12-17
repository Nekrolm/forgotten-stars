//! Логика сервера через каналы в памяти и подставные часы: лобби, рукопожатие, испорченные
//! и лишние сообщения, отключение и подмена ботом, возврат по токену, часы хода,
//! автосохранение и продолжение.

mod common;

use common::*;
use stars_ai::BotKind;
use stars_core::Command;
use stars_core::session::replay;
use stars_net::client::{ClientEvent, JoinOptions, NetClient, Phase};
use stars_net::lobby::{RoomSettings, TimerSettings};
use stars_net::protocol::{
    BotName, ClientMsg, Hello, NoticeKind, PROTOCOL_VERSION, Reject, SeatChoice, ServerMsg,
};
use stars_net::server::{NetSave, Server, ServerConfig};

fn host_options() -> JoinOptions {
    JoinOptions {
        host_key: Some("host-key".into()),
        ..options("Host")
    }
}

fn errors(events: &[ClientEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            ClientEvent::Error { kind, .. } => Some(kind.clone()),
            _ => None,
        })
        .collect()
}

fn notices(events: &[ClientEvent]) -> Vec<(NoticeKind, Option<u8>)> {
    events
        .iter()
        .filter_map(|event| match event {
            ClientEvent::Notice { kind, seat, .. } => Some((*kind, *seat)),
            _ => None,
        })
        .collect()
}

fn closed_reason(events: &[ClientEvent]) -> Option<Reject> {
    events.iter().find_map(|event| match event {
        ClientEvent::Closed { reason, .. } => *reason,
        _ => None,
    })
}

/// Хозяин и гость за столом на двоих, оба люди; партия начата.
fn two_humans(settings: RoomSettings) -> (Table, NetClient, NetClient) {
    let mut table = Table::new(settings);
    let mut host = table.join(host_options());
    let mut guest = table.join(options("Guest"));
    table.pump(&mut [&mut host, &mut guest]);
    host.take_seat(0);
    guest.take_seat(1);
    table.pump(&mut [&mut host, &mut guest]);
    host.set_ready(true);
    guest.set_ready(true);
    table.pump(&mut [&mut host, &mut guest]);
    host.start();
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(host.phase(), Phase::Game);
    assert_eq!(guest.phase(), Phase::Game);
    host.take_events();
    guest.take_events();
    (table, host, guest)
}

#[test]
fn the_lobby_enforces_seats_factions_and_host_rights() {
    let mut table = Table::new(RoomSettings::default());
    let mut host = table.join(host_options());
    let mut guest = table.join(options("  Guest\u{7}  "));
    table.pump(&mut [&mut host, &mut guest]);
    assert!(host.is_host());
    assert!(!guest.is_host());
    let lobby = guest.lobby().unwrap();
    assert_eq!(lobby.members.len(), 2);
    assert!(lobby.members.iter().any(|m| m.name == "Guest"));

    guest.take_seat(0);
    table.pump(&mut [&mut host, &mut guest]);
    host.take_seat(0);
    guest.set_faction(Some("choir".into()));
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(errors(&host.take_events()), ["lobby.seat_taken"]);
    host.take_seat(1);
    table.pump(&mut [&mut host, &mut guest]);
    host.set_faction(Some("choir".into()));
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(errors(&host.take_events()), ["lobby.faction_taken"]);

    // Гость не хозяин.
    guest.start();
    guest.configure(RoomSettings {
        players: 4,
        ..RoomSettings::default()
    });
    guest.set_seat(1, SeatChoice::Open);
    guest.send(&ClientMsg::Kick { seat: 1 });
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(errors(&guest.take_events()), ["lobby.not_host"; 4]);

    // Старт до готовности не проходит; игровые сообщения в лобби отклоняются.
    host.start();
    guest.send(&ClientMsg::Submit {
        serial: 1,
        command: Command::Execute,
    });
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(errors(&host.take_events()), ["lobby.cannot_start"]);
    assert_eq!(errors(&guest.take_events()), ["phase"]);

    // Третий игрок садится, хозяин его убирает; место снова свободно.
    host.configure(RoomSettings {
        players: 3,
        ..RoomSettings::default()
    });
    let mut third = table.join(options("Third"));
    table.pump(&mut [&mut host, &mut guest, &mut third]);
    third.take_seat(2);
    table.pump(&mut [&mut host, &mut guest, &mut third]);
    assert_eq!(host.lobby().unwrap().seats[2].kind, "human");
    host.send(&ClientMsg::Kick { seat: 2 });
    table.pump(&mut [&mut host, &mut guest, &mut third]);
    assert_eq!(closed_reason(&third.take_events()), Some(Reject::Kicked));
    assert_eq!(third.phase(), Phase::Closed);
    let lobby = host.lobby().unwrap();
    assert_eq!(lobby.seats[2].kind, "open");
    assert_eq!(lobby.members.len(), 2);
    assert!(notices(&guest.take_events()).contains(&(NoticeKind::Kicked, None)));

    // Бот на третье место, все готовы, хозяин начинает.
    host.set_seat(
        2,
        SeatChoice::Bot {
            bot: BotName(BotKind::Easy),
        },
    );
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(host.lobby().unwrap().blocker.as_deref(), Some("not_ready"));
    host.set_ready(true);
    guest.set_ready(true);
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(host.lobby().unwrap().blocker, None);
    host.start();
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(host.phase(), Phase::Game);
    assert_eq!(guest.seat(), Some(0));
    assert_eq!(host.seat(), Some(1));
    let view = guest.view().unwrap();
    assert_eq!(view.players.len(), 3);
    assert_eq!(view.players[0].faction, "choir");
    assert_eq!(host.presence().len(), 3);
    assert_eq!(host.presence()[2].bot, Some(BotName(BotKind::Easy)));

    // После старта новых не пускают.
    let mut late = table.join(options("Late"));
    table.pump(&mut [&mut late]);
    assert_eq!(closed_reason(&late.take_events()), Some(Reject::Started));
}

fn hello_reply(table: &mut Table, hello: Hello) -> (Vec<ServerMsg>, bool) {
    let mut raw = Raw::connect(table);
    raw.send(&ClientMsg::Hello(hello));
    table.pump(&mut []);
    raw.read()
}

fn rejected(messages: &[ServerMsg]) -> Option<Reject> {
    messages.iter().find_map(|message| match message {
        ServerMsg::Rejected { reason, .. } => Some(*reason),
        _ => None,
    })
}

#[test]
fn the_handshake_checks_versions_data_and_password() {
    let config = ServerConfig {
        password: Some("secret".into()),
        ..config()
    };
    let mut table = Table::with_config(RoomSettings::default(), config);
    let good = || Hello {
        password: Some("secret".into()),
        ..Hello::new("Ada")
    };
    let cases = [
        (
            Hello {
                protocol: PROTOCOL_VERSION + 1,
                ..good()
            },
            Reject::Protocol,
        ),
        (
            Hello {
                core_version: "0.0.0-other".into(),
                ..good()
            },
            Reject::CoreVersion,
        ),
        (
            Hello {
                content_hash: "0000000000000000".into(),
                ..good()
            },
            Reject::Content,
        ),
        (
            Hello {
                password: None,
                ..good()
            },
            Reject::Password,
        ),
        (
            Hello {
                password: Some("guess".into()),
                ..good()
            },
            Reject::Password,
        ),
        (
            Hello {
                host_key: Some("not-the-key".into()),
                ..good()
            },
            Reject::Password,
        ),
    ];
    for (hello, reason) in cases {
        let (messages, closed) = hello_reply(&mut table, hello);
        assert_eq!(rejected(&messages), Some(reason));
        assert!(closed, "{reason} closes the connection");
    }
    let (messages, closed) = hello_reply(&mut table, good());
    assert!(matches!(
        messages[0],
        ServerMsg::Welcome { host: false, .. }
    ));
    assert!(!closed);

    // Первое сообщение не приветствие — отказ.
    let mut raw = Raw::connect(&mut table);
    raw.send(&ClientMsg::Start);
    table.pump(&mut []);
    let (messages, closed) = raw.read();
    assert_eq!(rejected(&messages), Some(Reject::Handshake));
    assert!(closed);
}

#[test]
fn the_handshake_times_out_and_the_room_has_a_limit() {
    let mut config = config();
    config.limits.handshake_ms = 1_000;
    config.limits.max_connections = 2;
    let mut table = Table::with_config(RoomSettings::default(), config);
    let mut silent = Raw::connect(&mut table);
    let mut second = Raw::connect(&mut table);
    let mut third = Raw::connect(&mut table);
    table.pump(&mut []);
    assert_eq!(rejected(&third.read().0), Some(Reject::Full));
    second.send(&ClientMsg::Hello(Hello::new("B")));
    table.advance(1_500, &mut []);
    let (messages, closed) = silent.read();
    assert_eq!(rejected(&messages), Some(Reject::Handshake));
    assert!(closed);
    assert!(!second.read().1);
}

#[test]
fn bad_messages_neither_crash_the_server_nor_change_the_game() {
    let (mut table, mut host, mut guest) = two_humans(RoomSettings::default());
    let before = table.server.net_save().unwrap();
    let to_move = |client: &NetClient| client.request().is_some();
    // Кто не ходит, тот не ответит; кто ходит, тот не ответит чужим номером
    // и командой не из вариантов.
    let (mover, other) = if to_move(&host) {
        (&mut host, &mut guest)
    } else {
        (&mut guest, &mut host)
    };
    let serial = mover.serial();
    other.send(&ClientMsg::Submit {
        serial,
        command: Command::Execute,
    });
    mover.send(&ClientMsg::Submit {
        serial: serial + 100,
        command: mover.request().unwrap().options[0].clone(),
    });
    mover.send(&ClientMsg::Submit {
        serial,
        command: Command::Defer,
    });
    mover.send(&ClientMsg::RestartOrder { serial });
    mover.send(&ClientMsg::Undo { serial });
    mover.send(&ClientMsg::TakeSeat { seat: 3 });
    mover.send(&ClientMsg::Hello(Hello::new("again")));
    table.pump(&mut [&mut *mover, &mut *other]);
    let mover_errors = errors(&mover.take_events());
    assert_eq!(
        mover_errors,
        ["stale", "rule", "no_restart", "no_undo", "phase", "phase"]
    );
    assert_eq!(errors(&other.take_events()), ["stale"]);
    assert_eq!(table.server.net_save().unwrap(), before);
    // Ответ после отказа всё ещё возможен: клиент снова видит запрос.
    assert!(mover.request().is_some());

    // Испорченные кадры от игрока за столом (гость вернулся по токену сырым клиентом):
    // ошибка в ответ, соединение остаётся, партия не меняется.
    let token = guest.token().unwrap().to_owned();
    let mut raw = Raw::connect(&mut table);
    raw.send(&ClientMsg::Hello(Hello {
        token: Some(token.clone()),
        ..Hello::new("Raw")
    }));
    table.pump(&mut []);
    let (messages, closed) = raw.read();
    assert!(matches!(messages[0], ServerMsg::Welcome { .. }));
    assert!(messages.iter().any(|m| matches!(m, ServerMsg::Sync { .. })));
    assert!(!closed);
    raw.send_bytes(b"{not json");
    raw.send_bytes(br#"{"msg":"format_disk"}"#);
    raw.send_bytes(br#"{"msg":"submit","serial":"x"}"#);
    raw.send_bytes(&[0xff, 0x00, 0x13]);
    raw.send_bytes(br#"{"msg":"submit","data":{"serial":1,"command":{"command":"place_order","system":99999999999}}}"#);
    table.pump(&mut []);
    let (messages, closed) = raw.read();
    let kinds: Vec<&str> = messages
        .iter()
        .filter_map(|m| match m {
            ServerMsg::Error { kind, .. } => Some(kind.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["malformed"; 5]);
    assert!(!closed);
    assert_eq!(table.server.net_save().unwrap(), before);
    // Кадр больше предела закрывает соединение.
    raw.send_bytes(&vec![b' '; stars_net::protocol::MAX_CLIENT_FRAME + 1]);
    table.pump(&mut []);
    let (messages, closed) = raw.read();
    assert_eq!(rejected(&messages), Some(Reject::Violation));
    assert!(closed);
    assert_eq!(table.server.net_save().unwrap(), before);
    let mut guest = table.join(JoinOptions {
        token: Some(token),
        ..options("Guest")
    });
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(guest.seat(), Some(1));

    // Партия идёт дальше.
    let mut picker = Picker(1);
    for _ in 0..20 {
        answer(&mut host, &mut picker);
        answer(&mut guest, &mut picker);
        table.pump(&mut [&mut host, &mut guest]);
    }
    assert!(table.server.session().unwrap().log().len() > before.game.commands.len());
}

#[test]
fn a_player_takes_back_a_setup_step_and_everyone_sees_it() {
    let settings = RoomSettings {
        mode: stars_core::SetupMode::Full,
        seed: Some(4),
        ..RoomSettings::default()
    };
    let (mut table, mut host, mut guest) = two_humans(settings);
    let (mover, other) = if host.request().is_some() {
        (&mut host, &mut guest)
    } else {
        (&mut guest, &mut host)
    };
    let before = table.server.net_save().unwrap();
    let asked = mover.request().unwrap().clone();
    let status = mover.status().unwrap().clone();
    assert!(!status.can_undo);
    // Выбор системы с руки ход не заканчивает.
    assert!(status.final_options.is_empty());
    assert!(mover.undo().is_err());
    mover.submit_option(1).unwrap();
    table.pump(&mut [&mut *mover, &mut *other]);
    assert!(mover.status().unwrap().can_undo);
    assert!(!other.status().unwrap().can_undo);
    assert_ne!(mover.request(), Some(&asked));
    mover.take_events();
    other.take_events();
    mover.undo().unwrap();
    table.pump(&mut [&mut *mover, &mut *other]);
    assert_eq!(mover.request(), Some(&asked));
    assert!(!mover.status().unwrap().can_undo);
    assert_eq!(table.server.net_save().unwrap(), before);
    for client in [&mut *mover, &mut *other] {
        let undone = client.take_events().iter().any(|event| {
            matches!(event, ClientEvent::Update { events, .. }
                if events.iter().any(|e| matches!(e.kind, stars_core::EventKind::StepUndone { .. })))
        });
        assert!(undone, "both players are told about the undo");
    }
}

#[test]
fn a_flooding_client_is_disconnected() {
    let mut config = config();
    config.limits.rate = 10;
    config.limits.burst = 10;
    config.limits.max_strikes = 5;
    let mut table = Table::with_config(RoomSettings::default(), config);
    let mut raw = Raw::connect(&mut table);
    raw.send(&ClientMsg::Hello(Hello::new("Flood")));
    for _ in 0..40 {
        raw.send(&ClientMsg::Ping { id: 1 });
    }
    table.pump(&mut []);
    let (messages, closed) = raw.read();
    assert_eq!(rejected(&messages), Some(Reject::Violation));
    assert!(closed);
}

#[test]
fn a_disconnected_player_is_replaced_by_a_bot_and_returns_with_the_token() {
    let settings = RoomSettings {
        grace_secs: 10,
        takeover: BotName(BotKind::Random),
        ..RoomSettings::default()
    };
    let (mut table, mut host, mut guest) = two_humans(settings);
    let token = guest.token().unwrap().to_owned();
    guest.drop_connection();
    table.pump(&mut [&mut host]);
    assert!(notices(&host.take_events()).contains(&(NoticeKind::Left, Some(1))));
    let presence = &host.presence()[1];
    assert!(presence.human && !presence.connected && presence.bot.is_none());

    // Срок ожидания ещё не вышел: место ждёт.
    table.advance(5_000, &mut [&mut host]);
    assert!(host.presence()[1].bot.is_none());
    table.advance(5_001, &mut [&mut host]);
    assert!(notices(&host.take_events()).contains(&(NoticeKind::BotTookOver, Some(1))));
    assert_eq!(host.presence()[1].bot, Some(BotName(BotKind::Random)));

    // Бот ходит за гостя, хозяин отвечает сам.
    let log_before = table.server.session().unwrap().log().len();
    let mut picker = Picker(3);
    for _ in 0..30 {
        answer(&mut host, &mut picker);
        table.pump(&mut [&mut host]);
    }
    let log = table.server.session().unwrap().log();
    assert!(log[log_before..].iter().any(|c| c.seat.0 == 1));

    // Без токена и с чужим токеном не пускают.
    let mut stranger = table.join(options("Guest"));
    table.pump(&mut [&mut stranger]);
    assert_eq!(
        closed_reason(&stranger.take_events()),
        Some(Reject::Started)
    );
    let mut thief = table.join(JoinOptions {
        token: Some("0123456789abcdef0123456789abcdef".into()),
        ..options("Guest")
    });
    table.pump(&mut [&mut thief]);
    assert_eq!(closed_reason(&thief.take_events()), Some(Reject::Token));

    // С токеном гость возвращается на своё место и видит партию как есть.
    let mut back = table.join(JoinOptions {
        token: Some(token),
        ..options("Guest")
    });
    table.pump(&mut [&mut host, &mut back]);
    assert_eq!(back.phase(), Phase::Game);
    assert_eq!(back.seat(), Some(1));
    let events = back.take_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, ClientEvent::Update { sync: true, .. }))
    );
    let session = table.server.session().unwrap();
    assert_eq!(
        back.view().unwrap(),
        &session.view(stars_core::player::Seat(1))
    );
    assert!(notices(&host.take_events()).contains(&(NoticeKind::Returned, Some(1))));
    assert!(host.presence()[1].connected && host.presence()[1].bot.is_none());

    // Партия доигрывается людьми.
    let mut guest = back;
    let mut picker = Picker(9);
    for _ in 0..5_000 {
        if finished(&host) && finished(&guest) {
            break;
        }
        answer(&mut host, &mut picker);
        answer(&mut guest, &mut picker);
        table.pump(&mut [&mut host, &mut guest]);
    }
    assert!(finished(&host) && finished(&guest));
    let save = table.server.net_save().unwrap();
    replay(content(), &save.game).unwrap();
}

#[test]
fn a_second_connection_with_the_token_replaces_the_first() {
    let (mut table, mut host, mut guest) = two_humans(RoomSettings::default());
    let mut again = table.join(JoinOptions {
        token: guest.token().map(str::to_owned),
        ..options("Guest")
    });
    table.pump(&mut [&mut host, &mut guest, &mut again]);
    assert_eq!(closed_reason(&guest.take_events()), Some(Reject::Replaced));
    assert_eq!(again.seat(), Some(1));
    // Вытеснение — не уход: подмены ботом нет.
    assert!(!notices(&host.take_events()).contains(&(NoticeKind::Left, Some(1))));
    assert!(host.presence()[1].connected);
}

#[test]
fn the_turn_timer_spends_the_reserve_then_a_bot_answers() {
    let settings = RoomSettings {
        timer: Some(TimerSettings {
            decision_secs: 10,
            reserve_secs: 5,
        }),
        takeover: BotName(BotKind::Random),
        ..RoomSettings::default()
    };
    let mut table = Table::new(settings);
    let mut host = table.join(host_options());
    table.pump(&mut [&mut host]);
    host.take_seat(0);
    host.set_seat(
        1,
        SeatChoice::Bot {
            bot: BotName(BotKind::Random),
        },
    );
    table.pump(&mut [&mut host]);
    host.set_ready(true);
    table.pump(&mut [&mut host]);
    host.start();
    table.pump(&mut [&mut host]);
    // Дождаться своего решения (бот ходит мгновенно).
    let mut picker = Picker(5);
    for _ in 0..50 {
        if host.request().is_some() {
            break;
        }
        table.pump(&mut [&mut host]);
    }
    assert!(host.request().is_some());
    let timers = host.timers();
    assert_eq!(timers.len(), 1);
    assert_eq!(timers[0].seat, 0);
    assert_eq!(timers[0].reserve_ms, 5_000);
    assert!(timers[0].turn_ms <= 10_000 && timers[0].turn_ms > 9_000);

    // Ответ в пределах времени запас не трогает.
    table.advance(9_000, &mut [&mut host]);
    assert!(host.request().is_some());
    answer(&mut host, &mut picker);
    table.pump(&mut [&mut host]);
    for _ in 0..50 {
        if host.request().is_some() {
            break;
        }
        table.pump(&mut [&mut host]);
    }
    let serial = host.serial();
    // Дольше положенного: уходит запас, но время ещё есть.
    table.advance(12_000, &mut [&mut host]);
    assert_eq!(host.serial(), serial, "no answer yet");
    let save = table.server.net_save().unwrap();
    assert_eq!(
        save.seats[0].reserve_ms, 5_000,
        "the reserve is charged on answer"
    );
    // Время вышло: за игрока отвечает бот, запаса не осталось.
    let log_len = table.server.session().unwrap().log().len();
    table.advance(3_001, &mut [&mut host]);
    let events = host.take_events();
    assert!(notices(&events).contains(&(NoticeKind::TimerExpired, Some(0))));
    let log = table.server.session().unwrap().log();
    assert_eq!(log[log_len].seat.0, 0);
    assert_eq!(table.server.net_save().unwrap().seats[0].reserve_ms, 0);
    // Дальше без запаса: истекает через десять секунд.
    for _ in 0..50 {
        if host.request().is_some() {
            break;
        }
        table.pump(&mut [&mut host]);
    }
    if host.request().is_some() {
        let serial = host.serial();
        table.advance(10_001, &mut [&mut host]);
        assert_ne!(host.serial(), serial);
    }
}

#[test]
fn the_server_autosaves_and_resumes_with_the_same_seats_and_tokens() {
    let dir = std::env::temp_dir().join(format!("stars-net-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("net-save.json");
    let config = ServerConfig {
        autosave: Some(path.clone()),
        ..config()
    };
    let mut table = Table::with_config(RoomSettings::default(), config.clone());
    let mut host = table.join(host_options());
    let mut guest = table.join(options("Guest"));
    table.pump(&mut [&mut host, &mut guest]);
    host.take_seat(0);
    guest.take_seat(1);
    table.pump(&mut [&mut host, &mut guest]);
    host.set_ready(true);
    guest.set_ready(true);
    table.pump(&mut [&mut host, &mut guest]);
    host.start();
    table.pump(&mut [&mut host, &mut guest]);
    let mut picker = Picker(11);
    for _ in 0..40 {
        answer(&mut host, &mut picker);
        answer(&mut guest, &mut picker);
        table.pump(&mut [&mut host, &mut guest]);
    }
    let token = guest.token().unwrap().to_owned();
    let view = guest.view().unwrap().clone();
    // Хозяин уходит: сервер останавливается и сохраняет партию.
    table.server.shutdown(table.now + 1);
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(closed_reason(&guest.take_events()), Some(Reject::Shutdown));
    let save: NetSave = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    replay(content(), &save.game).unwrap();
    assert!(save.players.iter().any(|p| p.token == token));

    // Продолжение: хозяин возвращается по ключу, гость — по токену.
    let server = Server::resume(content(), config, &save, 0).unwrap();
    let mut table = Table { server, now: 0 };
    let mut host = table.join(host_options());
    let mut guest = table.join(JoinOptions {
        token: Some(token),
        ..options("Guest")
    });
    table.pump(&mut [&mut host, &mut guest]);
    assert_eq!(host.seat(), Some(0));
    assert_eq!(guest.seat(), Some(1));
    assert_eq!(guest.view().unwrap(), &view);
    for _ in 0..5_000 {
        if finished(&host) && finished(&guest) {
            break;
        }
        answer(&mut host, &mut picker);
        answer(&mut guest, &mut picker);
        table.pump(&mut [&mut host, &mut guest]);
    }
    assert!(finished(&host));
    let save: NetSave = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let game = replay(content(), &save.game).unwrap();
    assert!(game.result().is_some());
    std::fs::remove_dir_all(&dir).ok();
}
