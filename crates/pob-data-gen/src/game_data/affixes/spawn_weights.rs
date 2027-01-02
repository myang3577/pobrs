//! Estimated spawn weights of a game whose client only says which modifiers an item can roll.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The estimated spawn weights of the `PoE` 2 modifiers, which Craft of Exile publishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnWeights {
    /// The game patch that the weights are for.
    pub patch: String,
    /// The weights of each class of items.
    pub classes: Vec<SpawnWeightClass>,
}

/// The base items with the same spawn weights.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnWeightClass {
    /// The IDs of the base items.
    pub bases: BTreeSet<String>,
    /// The weight of each modifier, by the ID of the affix. A modifier that the bases can roll and
    /// that is not here has no known weight.
    pub weights: BTreeMap<String, u32>,
}

impl SpawnWeights {
    /// The weights of the modifiers of the base item `base_id`.
    #[must_use]
    pub fn of_base(&self, base_id: &str) -> Option<&BTreeMap<String, u32>> {
        let mut classes = self.classes.iter();
        let class = classes.find(|class| class.bases.contains(base_id))?;
        Some(&class.weights)
    }
}
