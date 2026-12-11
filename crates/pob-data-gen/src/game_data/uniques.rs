//! Unique item texts of a game data bundle (`data.uniques` upstream).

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
}
