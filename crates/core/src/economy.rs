//! Запасы игрока: снабжение и жетоны ресурсов.

use serde::{Deserialize, Serialize};

/// Снабжения не бывает больше четырнадцати; излишек при получении сгорает.
pub const MAX_MATERIEL: u8 = 14;
/// Жетонов каждого вида не бывает больше трёх.
pub const MAX_ASSETS_PER_KIND: u8 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Materiel(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotEnough;

impl Materiel {
    pub fn new(amount: u8) -> Self {
        Self(amount.min(MAX_MATERIEL))
    }

    pub fn amount(self) -> u8 {
        self.0
    }

    pub fn gain(&mut self, amount: u8) {
        self.0 = self.0.saturating_add(amount).min(MAX_MATERIEL);
    }

    /// Списать снабжение. При нехватке ничего не списывается.
    pub fn spend(&mut self, amount: u8) -> Result<(), NotEnough> {
        self.0 = self.0.checked_sub(amount).ok_or(NotEnough)?;
        Ok(())
    }
}

/// Вид жетона ресурса.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    /// Нужен для покупки некоторых войск и снижает требование к уровню командования.
    Forge,
    /// Снижает цену одного отряда или постройки на два.
    Cache,
    /// Дополнительный отряд нулевого уровня на один бой.
    Reinforcement,
}

impl AssetKind {
    pub const ALL: [AssetKind; 3] = [AssetKind::Forge, AssetKind::Cache, AssetKind::Reinforcement];
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assets {
    forge: u8,
    cache: u8,
    reinforcement: u8,
}

impl Assets {
    fn slot(&mut self, kind: AssetKind) -> &mut u8 {
        match kind {
            AssetKind::Forge => &mut self.forge,
            AssetKind::Cache => &mut self.cache,
            AssetKind::Reinforcement => &mut self.reinforcement,
        }
    }

    pub fn count(self, kind: AssetKind) -> u8 {
        match kind {
            AssetKind::Forge => self.forge,
            AssetKind::Cache => self.cache,
            AssetKind::Reinforcement => self.reinforcement,
        }
    }

    /// Получить жетон. Если их уже три, жетон не выдаётся и возвращается `false`.
    pub fn gain(&mut self, kind: AssetKind) -> bool {
        let slot = self.slot(kind);
        if *slot >= MAX_ASSETS_PER_KIND {
            return false;
        }
        *slot += 1;
        true
    }

    pub fn spend(&mut self, kind: AssetKind) -> Result<(), NotEnough> {
        let slot = self.slot(kind);
        *slot = slot.checked_sub(1).ok_or(NotEnough)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materiel_gain_is_capped() {
        let mut m = Materiel::new(12);
        m.gain(5);
        assert_eq!(m.amount(), MAX_MATERIEL);
        assert_eq!(Materiel::new(200).amount(), MAX_MATERIEL);
    }

    #[test]
    fn materiel_spend_is_all_or_nothing() {
        let mut m = Materiel::new(6);
        assert_eq!(m.spend(7), Err(NotEnough));
        assert_eq!(m.amount(), 6);
        assert_eq!(m.spend(6), Ok(()));
        assert_eq!(m.amount(), 0);
    }

    #[test]
    fn fourth_asset_of_a_kind_is_not_gained() {
        let mut a = Assets::default();
        assert!((0..3).all(|_| a.gain(AssetKind::Cache)));
        assert!(!a.gain(AssetKind::Cache));
        assert_eq!(a.count(AssetKind::Cache), 3);
        // Предел считается по каждому виду отдельно.
        assert!(a.gain(AssetKind::Forge));
    }

    #[test]
    fn cannot_spend_missing_asset() {
        let mut a = Assets::default();
        assert_eq!(a.spend(AssetKind::Reinforcement), Err(NotEnough));
        a.gain(AssetKind::Reinforcement);
        assert_eq!(a.spend(AssetKind::Reinforcement), Ok(()));
        assert_eq!(a.count(AssetKind::Reinforcement), 0);
    }
}
