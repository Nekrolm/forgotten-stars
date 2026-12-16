//! Ядро правил.
//!
//! Чистая библиотека: никакого ввода-вывода, времени, потоков и зависимостей от движка.
//! Вся случайность идёт через [`rng::Rng`] с явным зерном, поэтому партия полностью
//! воспроизводится по зерну и журналу команд. Подробности в `docs/architecture.md`.

pub mod board;
pub mod content;
pub mod dice;
pub mod economy;
pub mod orders;
pub mod pieces;
pub mod player;
pub mod rng;
pub mod round;
pub mod system;

/// Версия ядра. Клиент и сервер сверяют её при подключении.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
