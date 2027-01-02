//! Normalized item affix definitions exported from upstream `PoB` `Data/Mod*.lua` tables.

mod crucible;
mod enchantments;
mod spawn_weights;
mod vestigial;
pub use crucible::{CrucibleCatalog, CrucibleMod};
pub use enchantments::{EnchantmentCatalog, EnchantmentSourceDef};
pub use spawn_weights::{SpawnWeightClass, SpawnWeights};
pub use vestigial::VestigialModDef;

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
    /// Searing Exarch implicit modifier.
    Exarch,
    /// Eater of Worlds implicit modifier.
    Eater,
    /// Implicit modifier of a synthesized item.
    Synthesis,
    /// Beneficial Scourge modifier.
    ScourgeUpside,
    /// Harmful Scourge modifier.
    ScourgeDownside,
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
    /// Tincture modifiers (`ModTincture.lua` in `PoE` 1).
    Tincture,
    /// Graft modifiers (`ModGraft.lua` in `PoE` 1).
    Graft,
    /// Charm modifiers (`ModJewelCharm.lua` in `PoE` 1, `ModCharm.lua` in `PoE` 2).
    Charm,
    /// Prospero's Coin modifiers (`ModAssassinCoin.lua` in `PoE` 2).
    ProsperosCoin,
    /// Essence modifiers (`Essence.lua`).
    Essence,
    /// Corruption implicit modifiers (`PoE` 1) or enchantments (`PoE` 2).
    Corrupted,
    /// Corruption modifiers of the unique helmet Glimpse of Chaos.
    GlimpseOfChaos,
    /// Scourge modifiers (`ModScourge.lua` in `PoE` 1).
    Scourge,
    /// Searing Exarch and Eater of Worlds implicit modifiers (`ModEldritch.lua` in `PoE` 1).
    Eldritch,
    /// Veiled modifiers (`ModVeiled.lua` in `PoE` 1).
    Veiled,
    /// Aspect skills (`BeastCraft.lua` in `PoE` 1).
    Beastcraft,
    /// Modifiers that only drop in the Azurite Mine (`DelveDropOnly.lua` in `PoE` 1).
    Delve,
    /// Modifiers that only fossils give (`ModDelve.lua` and the Delve jewel modifiers in `PoE` 1).
    Fossil,
    /// Modifiers that only drop in the Temple of Atzoatl (`IncursionDropOnly.lua` in `PoE` 1).
    Incursion,
    /// Necropolis modifiers (`ModNecropolis.lua` in `PoE` 1).
    Necropolis,
    /// Implicit modifiers of synthesized items (`ModSynthesis.lua` in `PoE` 1).
    Synthesis,
    /// Well of Souls modifiers (`ModVeiled.lua` in `PoE` 2).
    Desecrated,
    /// Bloodmarked modifiers (`ModBloodmarked.lua` in `PoE` 2). Items always have them fractured.
    Bloodmarked,
    /// Modifiers that influence runes allow (`ModItem.lua` in `PoE` 2).
    RuneInfluenced,
    /// Liquid Emotion modifiers (`LiquidEmotions.lua` in `PoE` 2).
    Emotion,
}

/// One tier of a rollable or craftable item affix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemAffixDef {
    /// Unique identifier within the game data bundle.
    pub id: String,
    /// Prefix, suffix, or special affix type.
    pub affix_type: AffixType,
    /// Source pool table.
    pub source: AffixSource,
    /// Affix name shown on magic items, for example `of the Brute` or `Upgraded`.
    pub affix_name: String,
    /// Modifier text lines with roll ranges intact.
    pub lines: Vec<String>,
    /// Required item level.
    pub level: u16,
    /// Mutual-exclusion modifier group, for example `Strength` or `IncreasedLife`.
    pub group: String,
    /// Families of the modifier (`PoE` 2). An item has at most one modifier of a family, also when
    /// the groups differ.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub families: Vec<String>,
    /// Semantic modifier tags, for example `resource`, `life`, `attribute`.
    pub mod_tags: Vec<String>,
    /// Upstream stat display order per modifier line (`statOrder`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stat_order: Vec<f64>,
    /// Ordered spawn-weight tag keys checked against item tags.
    pub weight_keys: Vec<String>,
    /// Spawn weights corresponding positionally to [`Self::weight_keys`].
    pub weight_vals: Vec<u32>,
    /// Optional spawn-weight multiplier tag keys (`weightMultiplierKey`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weight_multiplier_keys: Vec<String>,
    /// Percent weight multipliers corresponding positionally to [`Self::weight_multiplier_keys`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weight_multiplier_vals: Vec<u32>,
    /// Item types that allow the modifier, for sources without spawn weights: an item type, a
    /// `<type>: <sub type>` pair, or a base name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_types: Vec<String>,
}
