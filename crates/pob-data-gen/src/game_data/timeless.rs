//! Legion (timeless jewel) passive tables from `Data/TimelessJewelData` and the node index of the
//! lookup tables.

mod abyss;
mod conquest;
mod finder;
mod legion;
mod lut;
mod passives;
mod rng;
// The generator and its commands run in the export only, like the other readers of the game
// files.
#[cfg(feature = "game-files")]
mod cli;
#[cfg(feature = "game-files")]
mod json_text;
#[cfg(feature = "game-files")]
pub mod tables;
#[cfg(feature = "game-files")]
pub use cli::dispatch_timeless_cli;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use self::abyss::{AbyssComponent, AbyssLut, AbyssModifications, TIMELESS_ADDITIONS, ZORATH};
pub use self::conquest::{NotableConquest, OverrideInput, OverrideNotable, PoolNotable};
pub use self::finder::{
    TimelessConqueror, TimelessModRef, TimelessNodeChange, TimelessSeedNode, TimelessSmallPassives,
};
pub use self::legion::{LegionLut, legion_seed_range};
pub use self::lut::TimelessLuts;
pub use self::passives::{LegionTarget, TimelessConquerorDef};
pub use self::rng::TinyMt32;

/// A row of the client table `AlternateTreeVersions`: a kind of timeless jewel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimelessJewelTypeDef {
    /// The `Id` of the row (`ConquerorType` in `PoE` 2), for example `Vaal` or `Kalguuran`.
    pub id: String,
    /// The row number. Upstream and the lookup tables number the jewel types by it.
    pub row: u8,
    /// The keystones that the conquerors of the jewel type give.
    pub keystones: Vec<TimelessKeystoneDef>,
}

/// A keystone row of `AlternatePassiveSkills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimelessKeystoneDef {
    /// `ConquerorIndex`: the conqueror that gives the keystone. 0 when the jewel type has one
    /// keystone for every conqueror.
    pub conqueror_index: u8,
    /// `ConquerorVersion`: 1 for the keystones that replaced a conqueror's original keystone.
    pub conqueror_version: u8,
    /// The Legion passive id, for example `vaal_keystone_2_v2`.
    pub passive: String,
}

impl super::GameDataBundle {
    /// The kind of timeless jewel of the `AlternateTreeVersions` row with the id `id`.
    #[must_use]
    pub fn timeless_jewel_type(&self, id: &str) -> Option<&TimelessJewelTypeDef> {
        self.timeless_jewel_types.iter().find(|kind| kind.id == id)
    }

    /// The Legion passive that the conqueror with `ConquerorIndex` `index` and `ConquerorVersion`
    /// `version` of the jewel type `id` gives to keystones.
    #[must_use]
    pub fn timeless_keystone(&self, id: &str, index: u8, version: u8) -> Option<&LegionNodeDef> {
        let keystone = self
            .timeless_jewel_type(id)?
            .keystones
            .iter()
            .find(|keystone| {
                keystone.conqueror_index == index && keystone.conqueror_version == version
            })?;
        self.legion.node_by_id(&keystone.passive)
    }

    /// Sets the directory of the timeless jewel lookup tables.
    #[must_use]
    pub fn with_timeless_dir(mut self, dir: PathBuf) -> Self {
        self.timeless = TimelessLuts::new(dir);
        self
    }

    /// Returns the lookup table of a Legion jewel type (1 to 6).
    ///
    /// # Errors
    ///
    /// Returns a message that names the table file when it cannot be read.
    pub fn legion_lut(&self, jewel_type: u8) -> Result<LegionLut, String> {
        self.timeless.legion_lut(jewel_type, &self.timeless_index)
    }

    /// Returns the substitute or addition ids that a timeless jewel gives to a passive, or an
    /// empty list when the seed or passive is not in the table. Ids below the number of additions
    /// are additions. Higher ids substitute the passive. For Glorious Vanity the list is the
    /// whole entry, with rolls after the ids.
    #[must_use]
    pub fn timeless_lookup(&self, lut: &LegionLut, seed: u32, node_id: u32) -> Vec<u32> {
        let entry = lut.lookup(&self.timeless_index, seed, node_id);
        self.global_entry(lut.jewel_type(), entry)
    }

    /// Returns the [`Self::timeless_lookup`] entries of a passive for every seed, in seed order:
    /// the entry of the lowest seed first. A passive without data has no entries.
    #[must_use]
    pub fn timeless_node_lookups(&self, lut: &LegionLut, node_id: u32) -> Vec<Vec<u32>> {
        lut.node_entries(&self.timeless_index, node_id)
            .into_iter()
            .map(|entry| self.global_entry(lut.jewel_type(), entry))
            .collect()
    }

    /// Converts the local ids of a raw lookup table entry into global ids.
    fn global_entry(&self, jewel_type: u8, entry: Vec<u8>) -> Vec<u32> {
        let mut values: Vec<u32> = entry.into_iter().map(u32::from).collect();
        let converted = match (jewel_type, values.len()) {
            (1, 2 | 3) => 1,
            (1, 6 | 8) => values.len() / 2,
            (1, _) => 0,
            _ => values.len(),
        };
        for value in values.iter_mut().take(converted) {
            *value = self.timeless_index.global_id(jewel_type, *value);
        }
        values
    }

    /// Returns the lookup table of an Abyss jewel type (7 to 11).
    ///
    /// # Errors
    ///
    /// Returns a message that names the table file when it cannot be read.
    pub fn abyss_lut(&self, jewel_type: u8) -> Result<AbyssLut, String> {
        self.timeless.abyss_lut(jewel_type)
    }
}

/// Value range of one stat of a Legion passive (`stats[key]` in `LegionPassives.lua`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
    /// Only `PoE` 2 has it.
    #[serde(default, skip_serializing_if = "NotableConquest::is_empty")]
    pub conquest: NotableConquest,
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

/// The committed Legion passives of a game (`data-src/<game>/timeless/legion.json`): `legion`
/// without `abyss_notable_names`, which comes from `abyss_notable_names.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegionSource {
    /// Substitute passives in `AlternatePassiveSkills` row order.
    pub nodes: Vec<LegionNodeDef>,
    /// Additional stats in `AlternatePassiveAdditions` row order.
    pub additions: Vec<LegionNodeDef>,
    /// Only `PoE` 2 has it.
    #[serde(default, skip_serializing_if = "NotableConquest::is_empty")]
    pub conquest: NotableConquest,
}

impl LegionSource {
    /// Reads `legion.json`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file does not read, has a field that the app does not know, or has
    /// no node or no addition.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let source: Self = serde_json::from_str(&text)
            .map_err(|err| format!("invalid {}: {err}", path.display()))?;
        if source.nodes.is_empty() {
            return Err(format!("{} has no node", path.display()));
        }
        if source.additions.is_empty() {
            return Err(format!("{} has no addition", path.display()));
        }
        Ok(source)
    }
}

/// Position of a tree passive in the lookup tables (`NodeIndexMapping.lua`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
