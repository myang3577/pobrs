//! `PoE` 1 cluster jewel definitions exported from `Data/ClusterJewels.lua`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One enchantment skill option on a cluster jewel base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterJewelSkillDef {
    /// Upstream skill identifier, for example `affliction_maximum_life`.
    pub id: String,
    /// Human-readable skill label, for example `Life`.
    pub name: String,
    /// Spawn-weight tag checked against `ModJewelCluster.lua`.
    pub tag: String,
    /// Small-passive stat lines granted by this skill.
    pub stats: Vec<String>,
    /// Canonical enchantment lines written onto the item text.
    pub enchant: Vec<String>,
}

/// Definition of a Small, Medium, or Large Cluster Jewel base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterJewelDef {
    /// Base item name, for example `Large Cluster Jewel`.
    pub base_name: String,
    /// Size label: `Small`, `Medium`, or `Large`.
    pub size: String,
    /// Minimum number of added passive skills.
    pub min_nodes: u8,
    /// Maximum number of added passive skills.
    pub max_nodes: u8,
    /// Maximum number of notable passives craftable on this size.
    pub max_notables: u8,
    /// Maximum number of jewel sockets craftable on this size.
    pub max_sockets: u8,
    /// Row of the size in `PassiveTreeExpansionJewelSizes`: 0 for Small, 1 for Medium, and 2 for
    /// Large.
    pub size_index: u8,
    /// Ring positions of the small passives, in the order that they fill.
    pub small_indices: Vec<u8>,
    /// Ring positions of the notables, in the order that they fill.
    pub notable_indices: Vec<u8>,
    /// Ring positions of the jewel sockets, in the order that they fill.
    pub socket_indices: Vec<u8>,
    /// Number of positions on the ring.
    pub total_indices: u8,
    /// Enchantment skills available for this cluster jewel size.
    pub skills: Vec<ClusterJewelSkillDef>,
}

/// The notables and keystones that cluster jewels add (`PassiveTreeExpansionSpecialSkills`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterSpecialSkills {
    /// The sort key of each notable by name: the 1-based row of its stat in `Stats` (upstream
    /// `notableSortOrder`). A jewel places its notables in this order.
    pub notable_sort_order: BTreeMap<String, u32>,
    /// Keystone names in table order.
    pub keystones: Vec<String>,
}

impl ClusterSpecialSkills {
    /// Whether the table has no notable and no keystone, as in `PoE` 2.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.notable_sort_order.is_empty() && self.keystones.is_empty()
    }
}
