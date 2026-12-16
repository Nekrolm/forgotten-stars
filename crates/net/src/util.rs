//! Мелочи сети: имена игроков, токены, сравнение секретов, ограничение частоты.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Длина имени игрока в символах.
pub const MAX_NAME_CHARS: usize = 20;

/// Имя игрока для показа другим: без управляющих символов, без лишних пробелов, не длиннее
/// [`MAX_NAME_CHARS`]. Пустое имя заменяется на `fallback`.
pub fn sanitize_name(name: &str, fallback: &str) -> String {
    let mut clean = String::new();
    for word in name
        .chars()
        .map(|c| {
            if c.is_control() || is_invisible(c) {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
    {
        if !clean.is_empty() {
            clean.push(' ');
        }
        clean.push_str(word);
    }
    let clean: String = clean.chars().take(MAX_NAME_CHARS).collect();
    let clean = clean.trim_end().to_owned();
    if clean.is_empty() {
        fallback.to_owned()
    } else {
        clean
    }
}

/// Невидимые символы, которыми можно выдать себя за другого: нулевой ширины и смена
/// направления письма.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{feff}'
    )
}

/// Случайное число из системного источника. `RandomState` берёт ключи хеширования
/// у операционной системы; счётчик и время не дают двум вызовам совпасть. Для токенов
/// мест любительской игры этого достаточно: это не криптографический генератор.
pub fn random_u64() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    hasher.write_u128(nanos);
    hasher.finish()
}

/// Новый токен: 128 случайных бит в шестнадцатеричной записи.
pub fn new_token() -> String {
    format!("{:016x}{:016x}", random_u64(), random_u64())
}

/// Сравнение секретов без раннего выхода: время не зависит от того, где строки разошлись.
pub fn secret_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for (index, byte) in a.iter().enumerate() {
        let other = b.get(index).copied().unwrap_or(0);
        diff |= usize::from(byte ^ other);
    }
    diff == 0
}

/// Ограничение частоты сообщений: ведро жетонов. Время — миллисекунды часов сервера.
#[derive(Debug, Clone)]
pub struct RateLimiter {
    /// Жетонов в секунду.
    rate: u64,
    /// Сколько жетонов вмещает ведро.
    burst: u64,
    /// Жетоны, умноженные на 1000, чтобы считать в целых.
    milli_tokens: u64,
    last: u64,
}

impl RateLimiter {
    pub fn new(rate: u64, burst: u64, now: u64) -> Self {
        Self {
            rate,
            burst,
            milli_tokens: burst * 1000,
            last: now,
        }
    }

    /// Можно ли пропустить ещё одно сообщение; если да, жетон тратится.
    pub fn allow(&mut self, now: u64) -> bool {
        let elapsed = now.saturating_sub(self.last);
        self.last = now.max(self.last);
        self.milli_tokens = (self.milli_tokens + elapsed * self.rate).min(self.burst * 1000);
        if self.milli_tokens >= 1000 {
            self.milli_tokens -= 1000;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cleaned_and_limited() {
        assert_eq!(sanitize_name("  Ada\n\tLovelace  ", "P"), "Ada Lovelace");
        assert_eq!(sanitize_name("\u{202e}evil\u{200b}", "P"), "evil");
        assert_eq!(sanitize_name("   ", "Player 2"), "Player 2");
        let long = sanitize_name(&"x".repeat(100), "P");
        assert_eq!(long.chars().count(), MAX_NAME_CHARS);
        assert_eq!(
            sanitize_name("Звёздный капитан Ли", "P"),
            "Звёздный капитан Ли"
        );
    }

    #[test]
    fn tokens_differ_and_compare_safely() {
        let a = new_token();
        let b = new_token();
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert!(secret_eq(&a, &a.clone()));
        assert!(!secret_eq(&a, &b));
        assert!(!secret_eq("abc", "abcd"));
        assert!(secret_eq("", ""));
    }

    #[test]
    fn the_rate_limiter_refills_over_time() {
        let mut limiter = RateLimiter::new(10, 3, 0);
        assert!((0..3).all(|_| limiter.allow(0)));
        assert!(!limiter.allow(0));
        assert!(limiter.allow(100));
        assert!(!limiter.allow(100));
        assert!((0..3).all(|_| limiter.allow(10_000)));
        assert!(!limiter.allow(10_000));
    }
}
