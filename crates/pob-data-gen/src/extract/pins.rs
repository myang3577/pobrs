//! Pins that determine where exported game data comes from.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use serde::Deserialize;

/// A game data table with a game-file exporter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractedTable {
    /// Base items.
    Bases,
    /// Item modifier pools and modifier value rules.
    Mods,
    /// `PoE` 1 item enchantments by skill and source.
    Enchantments,
    /// `PoE` 1 cluster jewel base definitions and enchantment skills.
    ClusterJewels,
    /// `PoE` 1 Crucible weapon passive modifiers.
    Crucible,
    /// `PoE` 1 tattoos and runegrafts.
    Tattoos,
    /// Timeless jewel substitute and addition passives.
    Legion,
}

impl ExtractedTable {
    /// The table's name in the pins and ledgers.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bases => "bases",
            Self::Mods => "mods",
            Self::Enchantments => "enchantments",
            Self::ClusterJewels => "cluster_jewels",
            Self::Crucible => "crucible",
            Self::Tattoos => "tattoos",
            Self::Legion => "legion",
        }
    }
}

/// Repository and game client pins for an upstream section.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Pin {
    /// Upstream Git commit.
    pub commit: String,
    /// Game client build, when the section pins an installed client.
    pub client_build: Option<u32>,
    #[serde(default)]
    extracted_tables: BTreeSet<ExtractedTable>,
}

impl Pin {
    /// The client build supplying a table, when the table comes from the installed game.
    #[must_use]
    pub fn extracted_build(&self, table: ExtractedTable) -> Option<u32> {
        self.client_build
            .filter(|_| self.extracted_tables.contains(&table))
    }
}

/// File that pins the upstream commits and game client builds.
pub const PINS_PATH: &str = "docs/upstream-pins.toml";

/// Reads and validates the upstream pins.
///
/// # Errors
///
/// Returns an error for invalid TOML, unknown sections or extracted tables, or extracted tables
/// with no matching game client build.
pub fn parse_pins(text: &str) -> Result<BTreeMap<String, Pin>, String> {
    let pins: BTreeMap<String, Pin> =
        toml::from_str(text).map_err(|err| format!("invalid {PINS_PATH}: {err}"))?;
    for (section, pin) in &pins {
        if !matches!(section.as_str(), "poe1" | "poe2" | "parity") {
            return Err(format!("{PINS_PATH}: unknown pin section [{section}]"));
        }
        if !pin.extracted_tables.is_empty() && (section == "parity" || pin.client_build.is_none()) {
            return Err(format!(
                "{PINS_PATH}: [{section}] needs a game client_build for extracted_tables"
            ));
        }
        if section == "poe2"
            && let Some(table) = pin.extracted_tables.iter().find(|t| {
                matches!(
                    t,
                    ExtractedTable::Enchantments
                        | ExtractedTable::ClusterJewels
                        | ExtractedTable::Crucible
                        | ExtractedTable::Tattoos
                )
            })
        {
            return Err(format!(
                "{PINS_PATH}: [poe2] does not support PoE 1 table '{}'",
                table.as_str()
            ));
        }
    }
    Ok(pins)
}

/// Returns the pin of a game.
///
/// # Errors
///
/// Returns an error if the game has no pin.
pub fn game_pin(pins: &BTreeMap<String, Pin>, game: Game) -> Result<&Pin, String> {
    pins.get(game.as_str())
        .ok_or_else(|| format!("{PINS_PATH}: no pin for {game}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_extracted_table_names_and_client_build() {
        for config in [
            "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['unknown']",
            "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['tattoos']",
            "[poe2]\ncommit = 'c'\nextracted_tables = ['bases']",
            "[parity]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['bases']",
            "[other]\ncommit = 'c'",
        ] {
            assert!(parse_pins(config).is_err(), "{config}");
        }
    }
}
