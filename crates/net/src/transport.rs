//! Канал кадров между клиентом и сервером.
//!
//! [`TcpTransport`] — сокет TCP без блокировки: чтение и запись идут из цикла сервера
//! или клиента, ничего не ждут и не держат поток. [`MemoryTransport`] — пара каналов
//! в памяти для быстрых тестов логики сервера без сокетов.

use std::fmt;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use crate::frame::{self, FrameError, FrameReader};

/// Сколько байтов читать из сокета за один вызов, чтобы один болтливый клиент
/// не занимал цикл сервера.
const READ_BUDGET: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// Другая сторона закрыла соединение.
    Closed,
    /// Нарушен формат кадров: соединение не восстановить.
    Frame(FrameError),
    /// Другая сторона не успевает читать: очередь отправки переполнена.
    TooSlow,
    Io(String),
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Closed => f.write_str("connection closed"),
            LinkError::Frame(error) => write!(f, "bad frame: {error}"),
            LinkError::TooSlow => f.write_str("peer does not read"),
            LinkError::Io(error) => write!(f, "i/o: {error}"),
        }
    }
}

impl std::error::Error for LinkError {}

/// Канал кадров. Все вызовы возвращаются сразу.
pub trait Transport: Send + fmt::Debug {
    /// Поставить кадр в очередь отправки и отправить, сколько получится.
    fn send(&mut self, payload: &[u8]) -> Result<(), LinkError>;
    /// Следующий пришедший кадр, если он есть.
    fn recv(&mut self) -> Result<Option<Vec<u8>>, LinkError>;
    /// Дописать очередь отправки, сколько получится. `true` — очередь пуста.
    fn flush(&mut self) -> Result<bool, LinkError>;
    /// Закрыть соединение.
    fn close(&mut self);
    /// Адрес другой стороны для журнала.
    fn peer(&self) -> String;
}

/// Соединение TCP без блокировки.
#[derive(Debug)]
pub struct TcpTransport {
    stream: TcpStream,
    peer: String,
    reader: FrameReader,
    out: Vec<u8>,
    max_out: usize,
    eof: bool,
    closed: bool,
}

impl TcpTransport {
    /// `max_in` — предел входящего кадра, `max_out` — предел очереди отправки.
    pub fn new(stream: TcpStream, max_in: usize, max_out: usize) -> std::io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        let peer = stream
            .peer_addr()
            .map(|addr| addr.to_string())
            .unwrap_or_else(|_| "?".into());
        Ok(Self {
            stream,
            peer,
            reader: FrameReader::new(max_in),
            out: Vec::new(),
            max_out,
            eof: false,
            closed: false,
        })
    }

    fn fill(&mut self) -> Result<(), LinkError> {
        let mut chunk = [0u8; 16 * 1024];
        let mut read = 0;
        while read < READ_BUDGET && !self.eof {
            match self.stream.read(&mut chunk) {
                Ok(0) => self.eof = true,
                Ok(n) => {
                    read += n;
                    self.reader.push(&chunk[..n]).map_err(LinkError::Frame)?;
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(io_error(&error)),
            }
        }
        Ok(())
    }
}

fn io_error(error: &std::io::Error) -> LinkError {
    match error.kind() {
        ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::BrokenPipe
        | ErrorKind::UnexpectedEof
        | ErrorKind::NotConnected => LinkError::Closed,
        _ => LinkError::Io(error.to_string()),
    }
}

impl Transport for TcpTransport {
    fn send(&mut self, payload: &[u8]) -> Result<(), LinkError> {
        if self.closed {
            return Err(LinkError::Closed);
        }
        self.out.extend_from_slice(&frame::encode(payload));
        if self.out.len() > self.max_out {
            return Err(LinkError::TooSlow);
        }
        self.flush().map(|_| ())
    }

    fn recv(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        if self.closed {
            return Err(LinkError::Closed);
        }
        if let Some(frame) = self.reader.next_frame() {
            return Ok(Some(frame));
        }
        self.fill()?;
        match self.reader.next_frame() {
            Some(frame) => Ok(Some(frame)),
            None if self.eof => Err(LinkError::Closed),
            None => Ok(None),
        }
    }

    fn flush(&mut self) -> Result<bool, LinkError> {
        let mut written = 0;
        while written < self.out.len() {
            match self.stream.write(&self.out[written..]) {
                Ok(0) => return Err(LinkError::Closed),
                Ok(n) => written += n,
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(io_error(&error)),
            }
        }
        self.out.drain(..written);
        Ok(self.out.is_empty())
    }

    fn close(&mut self) {
        if !self.closed {
            // Что успело уйти, то ушло: прощальное сообщение отправлено до закрытия.
            let _ = self.flush();
            let _ = self.stream.shutdown(Shutdown::Both);
            self.closed = true;
        }
    }

    fn peer(&self) -> String {
        self.peer.clone()
    }
}

/// Один конец канала в памяти.
#[derive(Debug)]
pub struct MemoryTransport {
    tx: Option<Sender<Vec<u8>>>,
    rx: Receiver<Vec<u8>>,
    max_in: usize,
    name: String,
}

impl MemoryTransport {
    /// Пара связанных концов: первый для клиента, второй для сервера. Пределы
    /// входящих кадров — как у TCP: `client_max_in` у клиента, `server_max_in` у сервера.
    pub fn pair(client_max_in: usize, server_max_in: usize) -> (Self, Self) {
        let (to_server, from_client) = mpsc::channel();
        let (to_client, from_server) = mpsc::channel();
        (
            Self {
                tx: Some(to_server),
                rx: from_server,
                max_in: client_max_in,
                name: "memory-client".into(),
            },
            Self {
                tx: Some(to_client),
                rx: from_client,
                max_in: server_max_in,
                name: "memory-server".into(),
            },
        )
    }
}

impl Transport for MemoryTransport {
    fn send(&mut self, payload: &[u8]) -> Result<(), LinkError> {
        let tx = self.tx.as_ref().ok_or(LinkError::Closed)?;
        tx.send(payload.to_vec()).map_err(|_| LinkError::Closed)
    }

    fn recv(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        if self.tx.is_none() {
            return Err(LinkError::Closed);
        }
        match self.rx.try_recv() {
            Ok(payload) if payload.is_empty() => Err(LinkError::Frame(FrameError::Empty)),
            Ok(payload) if payload.len() > self.max_in => {
                Err(LinkError::Frame(FrameError::TooLarge {
                    len: payload.len(),
                    max: self.max_in,
                }))
            }
            Ok(payload) => Ok(Some(payload)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(LinkError::Closed),
        }
    }

    fn flush(&mut self) -> Result<bool, LinkError> {
        Ok(true)
    }

    fn close(&mut self) {
        self.tx = None;
    }

    fn peer(&self) -> String {
        self.name.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    fn recv_within(link: &mut dyn Transport) -> Result<Vec<u8>, LinkError> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(frame) = link.recv()? {
                return Ok(frame);
            }
            assert!(Instant::now() < deadline, "no frame");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn tcp_frames_travel_both_ways_and_eof_is_reported() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let client = TcpStream::connect(address).unwrap();
        let (server, _) = listener.accept().unwrap();
        let mut client = TcpTransport::new(client, 1 << 20, 1 << 20).unwrap();
        let mut server = TcpTransport::new(server, 1 << 20, 1 << 20).unwrap();
        let big = vec![b'z'; 300_000];
        client.send(b"hello").unwrap();
        client.send(&big).unwrap();
        while !client.flush().unwrap() {}
        assert_eq!(recv_within(&mut server).unwrap(), b"hello");
        assert_eq!(recv_within(&mut server).unwrap(), big);
        server.send(b"back").unwrap();
        assert_eq!(recv_within(&mut client).unwrap(), b"back");
        client.close();
        assert_eq!(recv_within(&mut server), Err(LinkError::Closed));
    }

    #[test]
    fn memory_links_check_frame_limits() {
        let (mut client, mut server) = MemoryTransport::pair(100, 4);
        client.send(b"12345").unwrap();
        assert!(matches!(server.recv(), Err(LinkError::Frame(_))));
        client.send(b"1234").unwrap();
        assert_eq!(server.recv().unwrap().unwrap(), b"1234");
        client.close();
        assert_eq!(server.recv(), Err(LinkError::Closed));
    }
}
