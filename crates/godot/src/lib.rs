//! Мост между ядром правил и Godot.
//!
//! Граница намеренно узкая: Godot передаёт команды и получает события строками JSON.
//! Тот же формат сообщений пойдёт по сети, поэтому одиночная и сетевая игра
//! для клиента выглядят одинаково. Игровой логики здесь нет и быть не должно.

use godot::prelude::*;
use stars_core::dice::{DicePool, DieSpec, MAX_DICE};
use stars_core::rng::Rng;

struct StarsExtension;

#[gdextension]
unsafe impl ExtensionLibrary for StarsExtension {}

/// Точка входа в ядро правил из GDScript.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct StarsCore {
    base: Base<RefCounted>,
}

#[godot_api]
impl StarsCore {
    /// Версия ядра правил.
    #[func]
    fn version() -> GString {
        GString::from(stars_core::VERSION)
    }

    /// Бросок боевых кубиков. Возвращает JSON-массив граней, например `["offence","morale"]`.
    /// Нужен только для проверки связки Godot и Rust; уйдёт, когда появится автомат партии.
    #[func]
    fn roll_dice(seed: i64, count: i64) -> GString {
        let count = usize::try_from(count).unwrap_or(0).min(MAX_DICE);
        let mut rng = Rng::from_seed(seed.cast_unsigned());
        let pool = DicePool::roll(count, &DieSpec::provisional(), &mut rng);
        let json = serde_json::to_string(pool.dice()).expect("faces always serialize");
        GString::from(json.as_str())
    }
}
