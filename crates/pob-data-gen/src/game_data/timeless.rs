//! Legion (timeless jewel) passive tables from `Data/TimelessJewelData` and the node index of the
//! lookup tables.

mod abyss;
mod legion;
mod lut;
// The generator and its commands run in the export only, like the other readers of the game
// files.
#[cfg(feature = "game-files")]
mod cli;
#[cfg(feature = "game-files")]
pub mod tables;
#[cfg(feature = "game-files")]
pub use cli::dispatch_timeless_cli;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use self::abyss::{AbyssComponent, AbyssLut, AbyssModifications, TIMELESS_ADDITIONS, ZORATH};
pub use self::legion::{LegionLut, legion_seed_range};
pub use self::lut::TimelessLuts;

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
    pub nodes: Vec<LegionNodeDef>,
    /// Additional stats that a jewel gives to a passive.
    pub additions: Vec<LegionNodeDef>,
    /// Display names of the Abyss notable additions by their first stat id
    /// (`AbyssNotableNames.lua`). Only `PoE` 1 has them.
    pub abyss_notable_names: BTreeMap<String, String>,
}

impl LegionData {
    /// Gives names to the Abyss notable additions, which the game only calls `Notable N`. The
    /// name comes from the first stat, else the first stat line (`PassiveTree.lua:771-777`).
    #[must_use]
    pub fn with_abyss_notable_names(mut self) -> Self {
        for addition in &mut self.additions {
            if !is_numbered_abyss_notable(addition) {
                continue;
            }
            let name = addition
                .sorted_stats
                .first()
                .and_then(|stat| self.abyss_notable_names.get(stat))
                .or_else(|| addition.stat_lines.first());
            if let Some(name) = name {
                addition.name.clone_from(name);
            }
        }
        self
    }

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
    pub size: u32,
    /// Highest index of a notable. Jewels other than Glorious Vanity only change notables.
    pub size_notable: u32,
    /// All indexed passives.
    pub nodes: Vec<TimelessNodeIndex>,
    /// For the jewel types 1 to 11, pairs of local and global substitute ids.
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

/// True for an addition with an `abyss_<kind>_notable_<n>` id and a `Notable <n>` name.
fn is_numbered_abyss_notable(def: &LegionNodeDef) -> bool {
    let numbered = |text: &str, prefix: &str| {
        text.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let id_number = def
        .id
        .strip_prefix("abyss_")
        .and_then(|rest| rest.rsplit_once("_notable_"))
        .is_some_and(|(kind, n)| !kind.is_empty() && numbered(n, ""));
    id_number && numbered(&def.name, "Notable ")
}
