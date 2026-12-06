//! Normalized item affix definitions exported from upstream `PoB` `Data/Mod*.lua` tables.

use serde::{Deserialize, Serialize};

/// Slot kind of an item affix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AffixType {
    /// Prefix modifier.
    Prefix,
    /// Suffix modifier.
    Suffix,
    /// Vaal corruption implicit modifier.
    Corrupted,
    /// Base implicit modifier.
    Implicit,
    /// Enchantment modifier.
    Enchant,
}

/// Upstream modifier table an affix originates from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AffixSource {
    /// Standard item explicit pool (`ModExplicit.lua` in `PoE` 1, `ModItem.lua` in `PoE` 2).
    Explicit,
    /// Crafting bench modifiers (`ModMaster.lua` in `PoE` 1).
    Master,
    /// Regular jewel modifiers (`ModJewel.lua`).
    Jewel,
    /// Abyss jewel modifiers (`ModJewelAbyss.lua` in `PoE` 1).
    AbyssJewel,
    /// Cluster jewel modifiers (`ModJewelCluster.lua` in `PoE` 1).
    ClusterJewel,
    /// Flask modifiers (`ModFlask.lua`).
    Flask,
    /// Charm modifiers (`ModCharm.lua` in `PoE` 2).
    Charm,
}

/// One tier of a rollable or craftable item affix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemAffixDef {
    /// Unique identifier within the game data bundle.
    pub id: String,
    /// Prefix, suffix, or special affix type.
    pub affix_type: AffixType,
    /// Source pool table.
    pub source: AffixSource,
    /// Affix name shown on magic items, for example `of the Brute` or `Upgraded`.
    #[serde(default)]
    pub affix_name: String,
    /// Modifier text lines with roll ranges intact.
    pub lines: Vec<String>,
    /// Required item level.
    pub level: u16,
    /// Mutual-exclusion modifier group, for example `Strength` or `IncreasedLife`.
    #[serde(default)]
    pub group: String,
    /// Semantic modifier tags, for example `resource`, `life`, `attribute`.
    #[serde(default)]
    pub mod_tags: Vec<String>,
    /// Ordered spawn-weight tag keys checked against item tags.
    #[serde(default)]
    pub weight_keys: Vec<String>,
    /// Spawn weights corresponding positionally to [`Self::weight_keys`].
    #[serde(default)]
    pub weight_vals: Vec<u32>,
    /// Optional spawn-weight multiplier tag keys (`weightMultiplierKey`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weight_multiplier_keys: Vec<String>,
    /// Percent weight multipliers corresponding positionally to [`Self::weight_multiplier_keys`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weight_multiplier_vals: Vec<u32>,
    /// Item classes allowed for crafting-bench modifiers (`ModMaster.lua`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_types: Vec<String>,
}
