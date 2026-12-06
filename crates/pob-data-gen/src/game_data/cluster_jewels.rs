//! `PoE` 1 cluster jewel definitions exported from `Data/ClusterJewels.lua`.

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
    #[serde(default)]
    pub stats: Vec<String>,
    /// Canonical enchantment lines written onto the item text.
    #[serde(default)]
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
    /// Enchantment skills available for this cluster jewel size.
    #[serde(default)]
    pub skills: Vec<ClusterJewelSkillDef>,
}
