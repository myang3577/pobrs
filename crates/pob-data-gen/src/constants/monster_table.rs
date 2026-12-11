//! Per-level monster tables.

use serde::Deserialize;

/// Monster values by level. The first entry holds level 1.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Vec<f64>")]
pub struct MonsterTable {
    first: f64,
    rest: Vec<f64>,
}

impl TryFrom<Vec<f64>> for MonsterTable {
    type Error = String;

    fn try_from(values: Vec<f64>) -> Result<Self, Self::Error> {
        let mut values = values.into_iter();
        let first = values
            .next()
            .ok_or_else(|| "a monster table is empty".to_owned())?;
        Ok(Self {
            first,
            rest: values.collect(),
        })
    }
}

impl MonsterTable {
    /// Returns the value at a character or monster level.
    ///
    /// Levels start at 1. Level 0 uses level 1, and levels past the end use the last entry.
    #[must_use]
    pub fn at_level(&self, level: u32) -> f64 {
        let index = usize::try_from(level).unwrap_or(usize::MAX);
        let Some(index) = index.checked_sub(2) else {
            return self.first;
        };
        self.rest
            .get(index)
            .or_else(|| self.rest.last())
            .copied()
            .unwrap_or(self.first)
    }
}
