//! Кадры поверх потока байтов: четыре байта длины (big-endian), затем столько байтов
//! JSON в UTF-8. Длина больше предела или нулевая — ошибка канала: после неё поток
//! не восстановить, соединение закрывается.

use std::collections::VecDeque;
use std::fmt;

/// Байтов в заголовке кадра.
pub const HEADER: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// Кадр длиннее предела.
    TooLarge { len: usize, max: usize },
    /// Кадр нулевой длины.
    Empty,
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::TooLarge { len, max } => write!(f, "frame of {len} bytes, limit {max}"),
            FrameError::Empty => f.write_str("empty frame"),
        }
    }
}

impl std::error::Error for FrameError {}

/// Кадр для отправки: заголовок и данные.
pub fn encode(payload: &[u8]) -> Vec<u8> {
    let len = u32::try_from(payload.len()).expect("frames are far below 4 GiB");
    let mut bytes = Vec::with_capacity(HEADER + payload.len());
    bytes.extend_from_slice(&len.to_be_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

/// Сборщик кадров из кусков потока.
#[derive(Debug)]
pub struct FrameReader {
    max: usize,
    buffer: Vec<u8>,
    frames: VecDeque<Vec<u8>>,
}

impl FrameReader {
    pub fn new(max: usize) -> Self {
        Self {
            max,
            buffer: Vec::new(),
            frames: VecDeque::new(),
        }
    }

    /// Добавить пришедшие байты и выделить готовые кадры.
    pub fn push(&mut self, bytes: &[u8]) -> Result<(), FrameError> {
        self.buffer.extend_from_slice(bytes);
        let mut start = 0;
        loop {
            let rest = &self.buffer[start..];
            let Some(header) = rest.get(..HEADER) else {
                break;
            };
            let len = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
            if len == 0 {
                return Err(FrameError::Empty);
            }
            if len > self.max {
                return Err(FrameError::TooLarge { len, max: self.max });
            }
            let Some(payload) = rest.get(HEADER..HEADER + len) else {
                break;
            };
            self.frames.push_back(payload.to_vec());
            start += HEADER + len;
        }
        self.buffer.drain(..start);
        Ok(())
    }

    pub fn next_frame(&mut self) -> Option<Vec<u8>> {
        self.frames.pop_front()
    }

    /// Сколько байтов недособранного кадра лежит в буфере.
    pub fn buffered(&self) -> usize {
        self.buffer.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_survive_any_split() {
        let mut stream = encode(b"{\"a\":1}");
        stream.extend(encode(b"[2]"));
        for split in 0..stream.len() {
            let mut reader = FrameReader::new(64);
            reader.push(&stream[..split]).unwrap();
            reader.push(&stream[split..]).unwrap();
            assert_eq!(reader.next_frame().unwrap(), b"{\"a\":1}");
            assert_eq!(reader.next_frame().unwrap(), b"[2]");
            assert!(reader.next_frame().is_none());
            assert_eq!(reader.buffered(), 0);
        }
    }

    #[test]
    fn oversized_and_empty_frames_are_errors() {
        let mut reader = FrameReader::new(8);
        assert_eq!(
            reader.push(&encode(&[b'x'; 9])),
            Err(FrameError::TooLarge { len: 9, max: 8 })
        );
        let mut reader = FrameReader::new(8);
        assert_eq!(reader.push(&[0, 0, 0, 0]), Err(FrameError::Empty));
        // Огромная длина в заголовке отвергается сразу, до прихода данных.
        let mut reader = FrameReader::new(8);
        assert!(reader.push(&[0xff, 0xff, 0xff, 0xff]).is_err());
    }
}
