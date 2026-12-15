//! Детерминированный генератор случайных чисел.
//!
//! Собственная реализация PCG32 вместо внешнего крейта: последовательность не должна
//! меняться при обновлении зависимостей, иначе старые сохранения и повторы перестанут
//! воспроизводиться. Состояние сериализуется вместе с партией.

use serde::{Deserialize, Serialize};

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const INCREMENT: u64 = 1_442_695_040_888_963_407;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn from_seed(seed: u64) -> Self {
        let mut rng = Self { state: 0 };
        rng.step();
        rng.state = rng.state.wrapping_add(seed);
        rng.step();
        rng
    }

    fn step(&mut self) {
        self.state = self.state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.step();
        // Старшие биты состояния перемешиваются в 32-битный результат (PCG-XSH-RR).
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rotation = (old >> 59) as u32;
        xorshifted.rotate_right(rotation)
    }

    /// Равномерное целое в диапазоне `0..bound` без смещения.
    ///
    /// # Panics
    /// Если `bound == 0`.
    pub fn below(&mut self, bound: u32) -> u32 {
        assert!(bound > 0, "bound must be positive");
        // Отбрасываем значения из неполного хвоста диапазона, чтобы не было перекоса.
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let value = self.next_u32();
            if value >= threshold {
                return value % bound;
            }
        }
    }

    /// Тасование Фишера — Йетса.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let bound = u32::try_from(i + 1).expect("slice too long to shuffle");
            let j = self.below(bound) as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_sequence() {
        let mut a = Rng::from_seed(42);
        let mut b = Rng::from_seed(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn different_seeds_diverge() {
        let mut a = Rng::from_seed(1);
        let mut b = Rng::from_seed(2);
        let same = (0..100).filter(|_| a.next_u32() == b.next_u32()).count();
        assert!(same < 5);
    }

    /// Эталон последовательности. Если тест упал, значит сломана воспроизводимость
    /// сохранений и повторов: менять ожидаемые числа нельзя без миграции формата.
    #[test]
    fn sequence_is_pinned() {
        let mut rng = Rng::from_seed(2026);
        let got: Vec<u32> = (0..4).map(|_| rng.next_u32()).collect();
        assert_eq!(got, PINNED);
    }

    const PINNED: [u32; 4] = [1_425_719_730, 915_299_857, 1_028_619_527, 2_578_754_178];

    #[test]
    fn below_stays_in_range_and_hits_every_value() {
        let mut rng = Rng::from_seed(7);
        let mut seen = [0u32; 6];
        for _ in 0..6000 {
            seen[rng.below(6) as usize] += 1;
        }
        // При 6000 бросках на грань приходится около 1000; допуск широкий, тест не должен мигать.
        assert!(seen.iter().all(|&n| (800..1200).contains(&n)), "{seen:?}");
    }

    #[test]
    fn shuffle_keeps_all_items() {
        let mut rng = Rng::from_seed(3);
        let mut items: Vec<u32> = (0..20).collect();
        rng.shuffle(&mut items);
        assert_ne!(items, (0..20).collect::<Vec<_>>());
        items.sort_unstable();
        assert_eq!(items, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn state_survives_serialization() {
        let mut rng = Rng::from_seed(11);
        rng.next_u32();
        let json = serde_json::to_string(&rng).unwrap();
        let mut restored: Rng = serde_json::from_str(&json).unwrap();
        assert_eq!(rng.next_u32(), restored.next_u32());
    }
}
