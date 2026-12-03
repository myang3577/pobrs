//! Legion (timeless jewel) passive tables from `Data/TimelessJewelData` and the node index of the
//! lookup tables.

use serde::{Deserialize, Serialize};

/// Value range of one stat of a Legion passive (`stats[key]` in `LegionPassives.lua`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LegionStat {
    /// Stat id.
    pub key: String,
    /// One-based position of the stat in the lookup table entry.
    pub index: u32,
    /// Lowest roll.
    pub min: f64,
    /// Highest roll.
    pub max: f64,
    /// Format of the stat: `d` or `g`.
    pub fmt: String,
}

/// One passive that a timeless jewel can add or substitute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LegionNodeDef {
    /// Passive id, for example `vaal_keystone_1`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Stat description lines. Rolled stats show as `(min-max)`.
    pub stat_lines: Vec<String>,
    /// Stat ids in the order of the description lines.
    pub sorted_stats: Vec<String>,
    /// Value ranges of the stats.
    pub stats: Vec<LegionStat>,
}

impl LegionNodeDef {
    /// Returns the range of a stat.
    #[must_use]
    pub fn stat(&self, key: &str) -> Option<&LegionStat> {
        self.stats.iter().find(|stat| stat.key == key)
    }
}

/// Passives that timeless jewels add or substitute.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LegionData {
    /// Substitute passives, including the conquered keystones.
    #[serde(default)]
    pub nodes: Vec<LegionNodeDef>,
    /// Additional stats that a jewel gives to a passive.
    #[serde(default)]
    pub additions: Vec<LegionNodeDef>,
}

impl LegionData {
    /// Returns the substitute passive with the given id.
    #[must_use]
    pub fn node_by_id(&self, id: &str) -> Option<&LegionNodeDef> {
        self.nodes.iter().find(|node| node.id == id)
    }
}

/// Position of a tree passive in the lookup tables (`NodeIndexMapping.lua`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelessNodeIndex {
    /// Tree passive id.
    pub id: u32,
    /// Position of the passive in the lookup tables.
    pub index: u32,
    /// Byte size of the Glorious Vanity data of the passive.
    pub size: u32,
}

/// Node index of the timeless jewel lookup tables.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TimelessIndex {
    /// Number of indexed passives.
    #[serde(default)]
    pub size: u32,
    /// Highest index of a notable. Jewels other than Glorious Vanity only change notables.
    #[serde(default)]
    pub size_notable: u32,
    /// All indexed passives.
    #[serde(default)]
    pub nodes: Vec<TimelessNodeIndex>,
    /// For the jewel types 1 to 6, pairs of local and global substitute ids.
    #[serde(default)]
    pub local_to_global: Vec<Vec<[u32; 2]>>,
}

impl TimelessIndex {
    /// Returns the table position of a tree passive.
    #[must_use]
    pub fn node(&self, id: u32) -> Option<&TimelessNodeIndex> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Converts a local id of a lookup table into the global id. Unknown ids stay unchanged.
    #[must_use]
    pub fn global_id(&self, jewel_type: u8, local: u32) -> u32 {
        usize::from(jewel_type)
            .checked_sub(1)
            .and_then(|position| self.local_to_global.get(position))
            .and_then(|pairs| pairs.iter().find(|pair| pair[0] == local))
            .map_or(local, |pair| pair[1])
    }
}
