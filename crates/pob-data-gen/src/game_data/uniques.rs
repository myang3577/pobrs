//! Unique items, their flavour text, and rare item templates of a game data bundle
//! (`data.uniques`, `data.flavourText`, and `data.rares` upstream).

#[cfg(feature = "game-files")]
mod build;
#[cfg(feature = "game-files")]
mod foulborn;
#[cfg(feature = "game-files")]
mod generated_poe1;
#[cfg(feature = "game-files")]
mod generated_poe2;
#[cfg(feature = "game-files")]
mod mods;
#[cfg(feature = "game-files")]
mod range;
#[cfg(feature = "game-files")]
mod rares;
#[cfg(feature = "game-files")]
mod rares_format;
#[cfg(all(test, feature = "game-files"))]
mod tests;
#[cfg(feature = "game-files")]
mod text;
#[cfg(feature = "game-files")]
mod unique_parse;
#[cfg(feature = "game-files")]
mod viscera;
#[cfg(feature = "game-files")]
mod watchers_eye;

#[cfg(feature = "game-files")]
pub use build::{check_unique_texts, dispatch_uniques_cli};

use serde::{Deserialize, Serialize};

use super::GameDataBundle;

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

/// A modifier of a unique item and the Foulborn modifier that it can become.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoulbornModDef {
    /// Name of the unique item.
    pub unique: String,
    /// Lines of the normal modifier.
    pub original: Vec<String>,
    /// Lines of the Foulborn modifier.
    pub mutated: Vec<String>,
}

/// The flavour text of a unique item (`Data/FlavourText.lua`). Some names have several entries,
/// such as the variants of Grand Spectrum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlavourTextDef {
    /// Upstream id, such as `UniqueJewel165`.
    pub id: String,
    /// Name of the unique item.
    pub name: String,
    /// `PoE` 2 origin that prefixes the item type line, such as `Ezomyte`. `None` when the
    /// entry has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// Lines of the text.
    pub text: Vec<String>,
}

impl GameDataBundle {
    /// Returns the flavour text entries of the unique item `name`, in upstream order.
    pub fn flavour_texts(&self, name: &str) -> impl Iterator<Item = &FlavourTextDef> {
        self.flavour_text
            .iter()
            .filter(move |entry| entry.name == name)
    }
}
