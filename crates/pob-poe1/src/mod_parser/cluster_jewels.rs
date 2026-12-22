//! The cluster jewels of the game data that the item text of a cluster jewel names: the bases
//! with their ring layouts and enchantment skills, and the sort order of the notables.

use std::collections::HashMap;

use pob_data_gen::game_data::{ClusterJewelDef, GameDataBundle};

#[derive(Default)]
pub(super) struct ClusterJewelTables {
    pub(super) jewels: Vec<ClusterJewelDef>,
    /// Lowercase notable name -> sort key (`notableSortOrder`).
    notable_sort_order: HashMap<String, u32>,
}

impl ClusterJewelTables {
    pub(super) fn new(data: &GameDataBundle) -> Self {
        let notable_sort_order = data
            .cluster_special_skills
            .notable_sort_order
            .iter()
            .map(|(name, &order)| (name.to_lowercase(), order))
            .collect();
        Self {
            jewels: data.cluster_jewels.clone(),
            notable_sort_order,
        }
    }

    pub(super) fn notable_sort_order(&self, name: &str) -> Option<u32> {
        self.notable_sort_order.get(&name.to_lowercase()).copied()
    }
}
