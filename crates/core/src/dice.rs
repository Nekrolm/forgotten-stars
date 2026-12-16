//! Боевые кубики и набор кубиков игрока в бою.

use serde::{Deserialize, Serialize};

use crate::rng::Rng;

/// Больше восьми кубиков у игрока в бою или при орбитальном ударе быть не может.
pub const MAX_DICE: usize = 8;

/// Значок на грани кубика.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    Offence,
    Defence,
    Morale,
}

/// Раскладка граней кубика.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DieSpec {
    faces: Vec<Face>,
}

impl DieSpec {
    /// # Panics
    /// Если граней нет.
    pub fn new(faces: Vec<Face>) -> Self {
        assert!(!faces.is_empty(), "a die needs at least one face");
        Self { faces }
    }

    /// Боевой кубик игры: шесть граней, три атаки, две защиты, один боевой дух.
    pub fn standard() -> Self {
        use Face::{Defence, Morale, Offence};
        Self::new(vec![Offence, Offence, Offence, Defence, Defence, Morale])
    }

    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    pub fn roll(&self, rng: &mut Rng) -> Face {
        let bound = u32::try_from(self.faces.len()).expect("too many faces");
        self.faces[rng.below(bound) as usize]
    }
}

/// Кубики одного игрока в бою. Следит за пределом в [`MAX_DICE`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DicePool {
    dice: Vec<Face>,
}

impl DicePool {
    /// Стартовый бросок. Если положено больше восьми кубиков, бросается восемь.
    pub fn roll(count: usize, spec: &DieSpec, rng: &mut Rng) -> Self {
        let dice = (0..count.min(MAX_DICE)).map(|_| spec.roll(rng)).collect();
        Self { dice }
    }

    pub fn dice(&self) -> &[Face] {
        &self.dice
    }

    pub fn count(&self, face: Face) -> usize {
        self.dice.iter().filter(|&&f| f == face).count()
    }

    pub fn is_full(&self) -> bool {
        self.dice.len() >= MAX_DICE
    }

    /// Получить кубик с заданной гранью. Сверх предела кубик не выдаётся.
    pub fn gain(&mut self, face: Face) -> bool {
        if self.is_full() {
            return false;
        }
        self.dice.push(face);
        true
    }

    /// Получить кубик и бросить его. Возвращает выпавшую грань либо `None`, если предел достигнут.
    pub fn gain_rolled(&mut self, spec: &DieSpec, rng: &mut Rng) -> Option<Face> {
        if self.is_full() {
            return None;
        }
        let face = spec.roll(rng);
        self.dice.push(face);
        Some(face)
    }

    /// Потерять или потратить до `count` кубиков с заданной гранью.
    /// Возвращает, сколько кубиков ушло на самом деле: теряется столько, сколько есть.
    pub fn remove(&mut self, face: Face, count: usize) -> usize {
        let mut removed = 0;
        self.dice.retain(|&f| {
            if f == face && removed < count {
                removed += 1;
                false
            } else {
                true
            }
        });
        removed
    }

    /// Положить кубик с номером `index` гранью `face` вверх: так кубик перебрасывается
    /// и переворачивается на месте.
    ///
    /// # Panics
    /// Если кубика с таким номером нет.
    pub fn set(&mut self, index: usize, face: Face) {
        self.dice[index] = face;
    }

    /// Перевернуть один кубик с грани `from` на грань `to`. `false`, если такого кубика нет.
    pub fn convert(&mut self, from: Face, to: Face) -> bool {
        match self.dice.iter_mut().find(|f| **f == from) {
            Some(die) => {
                *die = to;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Face::{Defence, Morale, Offence};
    use super::*;

    fn spec() -> DieSpec {
        DieSpec::standard()
    }

    #[test]
    fn roll_is_capped_at_eight() {
        let mut rng = Rng::from_seed(1);
        assert_eq!(DicePool::roll(5, &spec(), &mut rng).dice().len(), 5);
        assert_eq!(DicePool::roll(11, &spec(), &mut rng).dice().len(), MAX_DICE);
    }

    #[test]
    fn roll_is_reproducible() {
        let a = DicePool::roll(8, &spec(), &mut Rng::from_seed(5));
        let b = DicePool::roll(8, &spec(), &mut Rng::from_seed(5));
        assert_eq!(a, b);
    }

    #[test]
    fn cannot_gain_beyond_cap_until_a_die_is_spent() {
        let mut rng = Rng::from_seed(1);
        let mut pool = DicePool::roll(MAX_DICE, &DieSpec::new(vec![Offence]), &mut rng);
        assert!(!pool.gain(Defence));
        assert_eq!(pool.gain_rolled(&spec(), &mut rng), None);

        assert_eq!(pool.remove(Offence, 1), 1);
        assert!(pool.gain(Defence));
        assert_eq!(pool.count(Defence), 1);
        assert_eq!(pool.count(Offence), 7);
    }

    #[test]
    fn remove_takes_only_what_is_there() {
        let mut pool = DicePool::default();
        pool.gain(Offence);
        pool.gain(Morale);
        assert_eq!(pool.remove(Offence, 3), 1);
        assert_eq!(pool.remove(Defence, 1), 0);
        assert_eq!(pool.dice(), &[Morale]);
    }

    #[test]
    fn convert_flips_exactly_one_die() {
        let mut pool = DicePool::default();
        pool.gain(Offence);
        pool.gain(Offence);
        assert!(pool.convert(Offence, Morale));
        assert_eq!((pool.count(Offence), pool.count(Morale)), (1, 1));
        assert!(!pool.convert(Defence, Morale));
    }

    #[test]
    fn faces_serialize_as_snake_case() {
        assert_eq!(serde_json::to_string(&Offence).unwrap(), "\"offence\"");
    }
}
