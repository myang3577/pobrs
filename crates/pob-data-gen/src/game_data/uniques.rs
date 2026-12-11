//! Unique items and rare item templates of a game data bundle (`data.uniques` and `data.rares`
//! upstream).

use serde::{Deserialize, Serialize};

/// A unique item as normalized `PoB` item text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniqueItemDef {
    /// Unique name, for example `Headhunter`.
    pub name: String,
    /// Base item name of the default variant, for example `Leather Belt`.
    pub base_name: String,
    /// Item class of the base, for example `Belt`.
    pub item_type: String,
    /// Item text that starts with `Rarity: UNIQUE`, ready to parse.
    pub raw: String,
    /// Leagues that have the item, separated by commas. `None` when every league has it.
    pub league: Option<String>,
    /// Where the item comes from, for example `Drops from unique{Shaper}`.
    pub source: Option<String>,
    /// Required character level.
    pub req_level: u32,
    /// Required strength.
    pub req_str: u32,
    /// Required dexterity.
    pub req_dex: u32,
    /// Required intelligence.
    pub req_int: u32,
}

/// A template of a rare item: a base with common modifiers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RareTemplateDef {
    /// Title, for example `Armour Helmet`.
    pub name: String,
    /// Base item name.
    pub base_name: String,
    /// Item class of the base.
    pub item_type: String,
    /// Item text, ready to parse.
    pub raw: String,
}
