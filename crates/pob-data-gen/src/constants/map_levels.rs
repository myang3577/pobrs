//! Monster multipliers by map area level, from the client `MonsterMapDifficulty` and
//! `MonsterMapBossDifficulty` tables.

use std::collections::BTreeMap;

use serde::Deserialize;

/// A multiplier by area level.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "BTreeMap<u32, f64>")]
pub struct LevelMultipliers(BTreeMap<u32, f64>);

impl TryFrom<BTreeMap<u32, f64>> for LevelMultipliers {
    type Error = String;

    fn try_from(values: BTreeMap<u32, f64>) -> Result<Self, Self::Error> {
        if values.is_empty() {
            return Err("a map level table is empty".to_owned());
        }
        Ok(Self(values))
    }
}

impl LevelMultipliers {
    /// The multiplier at area `level`, or 1 for a level that the table does not list.
    #[must_use]
    pub fn at_level(&self, level: u32) -> f64 {
        self.0.get(&level).copied().unwrap_or(1.0)
    }
}

/// Upstream `data.mapLevelLifeMult`, `data.mapLevelBossLifeMult`, and
/// `data.mapLevelBossAilmentMult`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MapLevelMultipliers {
    /// Life of a monster (`MonsterMapDifficulty.LifePercentIncrease`).
    #[serde(rename = "mapLevelLifeMult")]
    pub life: LevelMultipliers,
    /// Life of a boss (`MonsterMapBossDifficulty.BossLifePercentIncrease`).
    #[serde(rename = "mapLevelBossLifeMult")]
    pub boss_life: LevelMultipliers,
    /// Ailment threshold of a boss (`MonsterMapBossDifficulty.BossAilmentPercentDecrease`).
    #[serde(rename = "mapLevelBossAilmentMult")]
    pub boss_ailment: LevelMultipliers,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_out_of_the_table_has_no_multiplier() -> Result<(), String> {
        let life = LevelMultipliers::try_from(BTreeMap::from([(66, 1.01), (90, 2.66)]))?;
        assert_eq!(life.at_level(66), 1.01);
        assert_eq!(life.at_level(90), 2.66);
        assert_eq!(life.at_level(65), 1.0);
        assert_eq!(life.at_level(91), 1.0);
        assert!(LevelMultipliers::try_from(BTreeMap::new()).is_err());
        Ok(())
    }
}
