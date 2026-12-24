//! Crafting rules of the game client: currencies, essences, fossils, Harvest crafts, bench crafts,
//! omens, and the modifier facts that the game data bundle does not hold.
//!
//! The JSON file is `crafting-<game>.json` next to the game data bundle. The modifiers themselves,
//! with their spawn weights, are the [`crate::game_data::ItemAffixDef`] entries of the bundle.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};

/// The crafting rules of one game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftingData {
    /// Game the data belongs to.
    pub game: Game,
    /// Build of the game client that the data comes from.
    pub client_build: u32,
    /// Modifier limits by rarity.
    pub rarities: RarityLimits,
    /// Facts of each modifier of the bundle's item affixes ([`mod_id`]) and of each other modifier
    /// that a craft names, by `Mods.Id`.
    pub mods: BTreeMap<String, CraftMod>,
    /// Currency items that change the modifiers, rarity, or quality of an item, in client order.
    pub currencies: Vec<CurrencyDef>,
    /// Essences, in client order.
    pub essences: Vec<EssenceDef>,
    /// Fossils. Only `PoE` 1 has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fossils: Vec<FossilDef>,
    /// Resonators. Only `PoE` 1 has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resonators: Vec<ResonatorDef>,
    /// Harvest crafts that change the modifiers of an item. Only `PoE` 1 has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harvest: Vec<HarvestDef>,
    /// Crafting bench options that add a modifier. Only `PoE` 1 has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bench: Vec<BenchDef>,
    /// Omens that change the next use of a currency. Only `PoE` 2 has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omens: Vec<OmenDef>,
    /// Bones that desecrate an item. Only `PoE` 2 has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bones: Vec<BoneDef>,
}

/// Modifier limits of magic and rare items (`Rarity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RarityLimits {
    /// Limits of a magic item.
    pub magic: ModLimits,
    /// Limits of a rare item.
    pub rare: ModLimits,
}

/// Modifier limits of one rarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModLimits {
    /// Fewest modifiers of a new item.
    pub min_mods: u8,
    /// Most modifiers.
    pub max_mods: u8,
    /// Most prefixes.
    pub max_prefixes: u8,
    /// Most suffixes.
    pub max_suffixes: u8,
}

/// Facts of one modifier that crafting needs and [`crate::game_data::ItemAffixDef`] does not hold.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftMod {
    /// Mutual-exclusion families (`Mods.Family`). An item cannot have two modifiers that share one.
    /// `ItemAffixDef::group` is the modifier type, which is narrower.
    pub families: Vec<String>,
    /// Tags that the modifier adds to its item (`Mods.Tags`), which later spawn weights read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adds_tags: Vec<String>,
}

/// A currency item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurrencyDef {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Item name.
    pub name: String,
    /// `CurrencyItems.Action`, for example `add_mod_to_rare`.
    pub action: String,
    /// Client description without markup.
    pub description: String,
    /// Lowest level of the modifiers it adds (`TieredCurrency.MinimumModLevel`), or 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_mod_level: u16,
}

/// What an essence does to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EssenceUse {
    /// Upgrades a normal item to a rare item (`PoE` 1).
    UpgradeNormal,
    /// Upgrades a normal item to a rare item, or reforges a rare item (`PoE` 1).
    UpgradeNormalOrReforgeRare,
    /// Upgrades a magic item to a rare item and adds the modifier (`PoE` 2).
    UpgradeMagic,
    /// Removes a random modifier of a rare item and adds the modifier (`PoE` 2).
    ReplaceOnRare,
}

/// An essence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EssenceDef {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Item name.
    pub name: String,
    /// What the essence does.
    pub usage: EssenceUse,
    /// Highest level of the other modifiers it adds (`Essences.ItemLevelRestriction`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_mod_level: Option<u16>,
    /// The guaranteed modifiers by item class.
    pub outcomes: Vec<EssenceOutcome>,
}

/// The modifiers that an essence can guarantee on some item classes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EssenceOutcome {
    /// `ItemClasses.Name`, sorted.
    pub item_classes: Vec<String>,
    /// `Mods.Id` and weight of each possible modifier. The item gets one of them.
    pub mods: Vec<(String, u32)>,
    /// Whether only the modifiers that can spawn on the item are possible (their spawn weight on it
    /// is not 0). The client gives no weights for these lists, so each weight is 1 (`PoE` 2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub only_spawnable: bool,
}

/// A fossil (`DelveCraftingModifiers`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FossilDef {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Item name.
    pub name: String,
    /// Client description lines.
    pub descriptions: Vec<String>,
    /// Modifiers it adds to the pool (`Mods.Id`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_mods: Vec<String>,
    /// Modifiers it always adds (`Mods.Id`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forced_mods: Vec<String>,
    /// Percent spawn weight by modifier tag: 1000 is ten times the weight, and 0 excludes the
    /// modifiers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tag_weights: Vec<(String, u32)>,
    /// Base tags that the item must have one of, if not empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_tags: Vec<String>,
    /// Base tags that the item must not have.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_tags: Vec<String>,
    /// Percent chance of a modifier of a corrupted essence.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub corrupted_essence_chance: u16,
    /// Other effects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<FossilEffect>,
}

/// An effect of a fossil besides its weights and modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FossilEffect {
    /// Excludes modifiers without tags.
    NoTaglessMods,
    /// Numeric values are lucky, and high level modifiers are more common. The client does not say
    /// how much more common.
    LuckyRolls,
    /// Fractures a random modifier.
    Fractures,
    /// Corrupts the item and adds a corrupted implicit modifier.
    Corrupts,
    /// Makes a random modifier type more likely and excludes another one.
    RandomWeights,
}

/// A resonator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResonatorDef {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Item name.
    pub name: String,
    /// Fossil sockets.
    pub sockets: u8,
    /// Whether it reforges a rare item. Otherwise it upgrades a normal item.
    pub reforges_rare: bool,
}

/// A Harvest craft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarvestDef {
    /// `HarvestCraftOptions.Id`.
    pub id: String,
    /// Client description without markup.
    pub description: String,
    /// What the craft does (`Command` and `Parameters`).
    pub action: HarvestAction,
    /// `BaseItemTypes.Id` and count of each lifeforce.
    pub cost: Vec<(String, u32)>,
}

/// What a Harvest craft does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum HarvestAction {
    /// Reforges a rare item with at least one modifier that has the tag.
    ReforgeWithTag {
        /// Modifier tag.
        tag: String,
    },
    /// Reforges a rare item with other weights for modifiers that share a tag with its modifiers.
    ReforgeTagAffinity {
        /// Percent added to the weight: 900 is ten times the weight, -90 is a tenth.
        added_percent: i32,
    },
    /// Reforges an influenced rare item with at least one influence modifier.
    ReforgeWithInfluence,
    /// Randomises the influences of an item and reforges it.
    RerollInfluences,
    /// Removes a random modifier of an item without influence and adds one that has the tag.
    ReplaceWithTag {
        /// Modifier tag.
        tag: String,
    },
    /// Changes a modifier of one damage type into the similar tier of another.
    ConvertTag {
        /// Modifier types that it can change (`ModType.Id`, as in `ItemAffixDef::group`).
        groups: Vec<String>,
        /// Modifier tag to change.
        from: String,
        /// Modifier tag of the result.
        to: String,
    },
}

/// A crafting bench option that adds a modifier (`CraftingBenchOptions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchDef {
    /// `Mods.Id`.
    pub mod_id: String,
    /// `ItemAffixDef::id` of the modifier in the bundle, which numbers the bench modifiers.
    pub affix_id: String,
    /// `ItemClasses.Name` of the items that can have it, sorted.
    pub item_classes: Vec<String>,
    /// `BaseItemTypes.Id` and count of each currency.
    pub cost: Vec<(String, u32)>,
}

/// An omen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmenDef {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Item name.
    pub name: String,
    /// Client description without markup.
    pub description: String,
    /// Whether the current league does not have it (the currency exchange does not trade it).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}

/// A bone that desecrates an item (`AbyssBenchTicketTypes`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoneDef {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Item name.
    pub name: String,
    /// `ItemClasses.Name` of the items that take it, sorted.
    pub item_classes: Vec<String>,
    /// Highest item level that it works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_item_level: Option<u16>,
    /// Lowest level of the modifiers it adds, or 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_mod_level: u16,
    /// Spawn tag that the item has while the bone adds the modifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde calls skip_serializing_if with a reference."
)]
const fn is_zero(value: &u16) -> bool {
    *value == 0
}

/// The `Mods.Id` of a bundle affix id. The affix ids of essences and Liquid Emotions put the item
/// before it: `CurrencyEssenceHatred1:ColdDamage1`. The affix ids of the crafting bench do not hold
/// it: see [`BenchDef::affix_id`].
#[must_use]
pub fn mod_id(affix_id: &str) -> &str {
    affix_id.rsplit(':').next().unwrap_or(affix_id)
}

impl CraftingData {
    /// The file name of the crafting rules of `game`.
    #[must_use]
    pub fn file_name(game: Game) -> String {
        format!("crafting-{game}.json")
    }

    /// Reads the crafting rules of `game` from the data directory `dir`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file does not read or parse, or belongs to the other game.
    pub fn from_data_dir(dir: &Path, game: Game) -> Result<Self, String> {
        let path = dir.join(Self::file_name(game));
        let text = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let data: Self = serde_json::from_str(&text)
            .map_err(|err| format!("failed to parse {}: {err}", path.display()))?;
        if data.game != game {
            return Err(format!("{} holds {} data", path.display(), data.game));
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::mod_id;

    #[test]
    fn affix_ids_name_their_modifier() {
        assert_eq!(mod_id("Strength6"), "Strength6");
        assert_eq!(mod_id("CurrencyEssenceHatred1:ColdDamage1"), "ColdDamage1");
    }
}
