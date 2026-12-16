//! Общее для тестов сети: сервер с подставными часами и клиенты в памяти, игрок-сценарий,
//! перехват сообщений.

#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use stars_core::content::Content;
use stars_net::client::{JoinOptions, NetClient, Phase};
use stars_net::lobby::RoomSettings;
use stars_net::protocol::{MAX_CLIENT_FRAME, MAX_SERVER_FRAME};
use stars_net::server::{Limits, Server, ServerConfig};
use stars_net::transport::{LinkError, MemoryTransport, Transport};

pub fn content() -> Arc<Content> {
    Arc::new(Content::builtin().unwrap())
}

/// Пределы для тестов с подставными часами: часы прыгают, поэтому молчание не наказывается.
pub fn test_limits() -> Limits {
    Limits {
        idle_ms: u64::MAX / 4,
        handshake_ms: u64::MAX / 4,
        ping_ms: u64::MAX / 4,
        ..Limits::default()
    }
}

pub fn config() -> ServerConfig {
    ServerConfig {
        host_key: Some("host-key".into()),
        limits: test_limits(),
        ..ServerConfig::default()
    }
}

pub fn options(name: &str) -> JoinOptions {
    JoinOptions {
        name: name.into(),
        ..JoinOptions::default()
    }
}

/// Канал, который запоминает каждый полученный кадр.
#[derive(Debug)]
pub struct Spy {
    inner: Box<dyn Transport>,
    pub log: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Spy {
    pub fn new(inner: Box<dyn Transport>) -> (Self, Arc<Mutex<Vec<Vec<u8>>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                inner,
                log: log.clone(),
            },
            log,
        )
    }
}

impl Transport for Spy {
    fn send(&mut self, payload: &[u8]) -> Result<(), LinkError> {
        self.inner.send(payload)
    }
    fn recv(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        let frame = self.inner.recv()?;
        if let Some(frame) = &frame {
            self.log.lock().unwrap().push(frame.clone());
        }
        Ok(frame)
    }
    fn flush(&mut self) -> Result<bool, LinkError> {
        self.inner.flush()
    }
    fn close(&mut self) {
        self.inner.close();
    }
    fn peer(&self) -> String {
        self.inner.peer()
    }
}

/// Сервер с подставными часами и клиенты в памяти.
pub struct Table {
    pub server: Server,
    pub now: u64,
}

impl Table {
    pub fn new(settings: RoomSettings) -> Self {
        Self::with_config(settings, config())
    }

    pub fn with_config(settings: RoomSettings, config: ServerConfig) -> Self {
        Self {
            server: Server::new(content(), config, settings).unwrap(),
            now: 0,
        }
    }

    /// Подключить клиента в памяти.
    pub fn join(&mut self, options: JoinOptions) -> NetClient {
        let (client, server) = MemoryTransport::pair(MAX_SERVER_FRAME, MAX_CLIENT_FRAME);
        self.server.accept(Box::new(server), self.now);
        NetClient::with_transport(Box::new(client), options)
    }

    /// Подключить клиента в памяти, который запоминает всё полученное.
    pub fn join_spied(&mut self, options: JoinOptions) -> (NetClient, Arc<Mutex<Vec<Vec<u8>>>>) {
        let (client, server) = MemoryTransport::pair(MAX_SERVER_FRAME, MAX_CLIENT_FRAME);
        self.server.accept(Box::new(server), self.now);
        let (spy, log) = Spy::new(Box::new(client));
        (NetClient::with_transport(Box::new(spy), options), log)
    }

    /// Несколько раз прогнать сервер и клиентов, пока всё не уляжется.
    pub fn pump(&mut self, clients: &mut [&mut NetClient]) {
        for _ in 0..4 {
            for client in clients.iter_mut() {
                client.poll();
            }
            while self.server.poll(self.now) {}
        }
        for client in clients.iter_mut() {
            client.poll();
        }
    }

    pub fn advance(&mut self, ms: u64, clients: &mut [&mut NetClient]) {
        self.now += ms;
        self.pump(clients);
    }
}

/// Игрок-сценарий: выбирает варианты по своей последовательности.
#[derive(Debug, Clone)]
pub struct Picker(pub u64);

impl Picker {
    pub fn pick(&mut self, options: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % options as u64).unwrap()
    }
}

/// Ответить на открытый запрос, если он есть. Возвращает, был ли ответ.
pub fn answer(client: &mut NetClient, picker: &mut Picker) -> bool {
    let Some(request) = client.request() else {
        return false;
    };
    let index = picker.pick(request.options.len());
    client.submit_option(index).unwrap();
    true
}

pub fn finished(client: &NetClient) -> bool {
    client.status().is_some_and(|s| s.finished)
}

/// Ждать условия с щедрым, но конечным сроком.
pub fn wait_until(what: &str, seconds: u64, mut step: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !step() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

pub fn phase_is(client: &NetClient, phase: Phase) -> bool {
    client.phase() == phase
}

/// Клиент без логики: шлёт что угодно и читает сырые ответы.
pub struct Raw {
    pub link: MemoryTransport,
}

impl Raw {
    pub fn connect(table: &mut Table) -> Self {
        let (client, server) = MemoryTransport::pair(MAX_SERVER_FRAME, MAX_CLIENT_FRAME);
        table.server.accept(Box::new(server), table.now);
        Self { link: client }
    }

    pub fn send(&mut self, message: &stars_net::protocol::ClientMsg) {
        self.link
            .send(&stars_net::protocol::encode(message))
            .unwrap();
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) {
        let _ = self.link.send(bytes);
    }

    /// Всё пришедшее; `closed` — сервер закрыл соединение.
    pub fn read(&mut self) -> (Vec<stars_net::protocol::ServerMsg>, bool) {
        let mut messages = Vec::new();
        loop {
            match self.link.recv() {
                Ok(Some(payload)) => messages.push(stars_net::protocol::decode(&payload).unwrap()),
                Ok(None) => return (messages, false),
                Err(_) => return (messages, true),
            }
        }
    }
}
