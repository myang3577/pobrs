//! Pins that determine where exported game data comes from.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use serde::Deserialize;

/// A game data table with an exporter or a data parity check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractedTable {
    /// Base items.
    Bases,
    /// Item modifier pools and modifier value rules.
    Mods,
    /// Game constants and per-level monster tables (upstream `Data/Misc.lua`).
    Misc,
    /// Names of the currency base items (upstream `Data/CurrencyNames.lua`).
    CurrencyNames,
    /// `PoE` 2 default attack skills by weapon class (upstream `Data/CharacterMeleeSkills.lua`).
    CharacterMeleeSkills,
    /// `PoE` 2 skills that equipment implicits grant (upstream
    /// `Data/CharacterSkillDisplayMods.lua`).
    CharacterSkillDisplayMods,
    /// `PoE` 2 Wildwood Empowerments of the charms (upstream `Data/CharmEmpowerments.lua`).
    CharmEmpowerments,
    /// `PoE` 2 affinity bonuses (upstream `Data/Affinities.lua`).
    Affinities,
    /// `PoE` 2 names that stat description functions look up by stat value (upstream
    /// `Data/StatLookups.lua`).
    StatLookups,
    /// `PoE` 1 crafting bench modifiers (upstream `Data/ModMaster.lua`).
    MasterMods,
    /// `PoE` 2 runes and soul cores (upstream `Data/ModRunes.lua`).
    Runes,
    /// `PoE` 1 Viscera items (upstream `Data/Viscera.lua`).
    Viscera,
    /// `PoE` 1 pantheon gods and their souls (upstream `Data/Pantheons.lua`).
    Pantheons,
    /// Skill cost resources (`Data/Costs.lua`).
    Costs,
    /// Unique item flavour text and `PoE` 2 origins (`Data/FlavourText.lua`).
    FlavourText,
    /// Essence crafting mappings (`Data/Essence.lua`).
    Essence,
    /// `PoE` 2 Liquid Emotion jewel crafting mappings (`Data/LiquidEmotions.lua`).
    LiquidEmotions,
    /// `PoE` 1 item enchantments by skill and source.
    Enchantments,
    /// `PoE` 1 cluster jewel base definitions with their ring layouts, enchantment skills, and
    /// the notables and keystones that cluster jewels add.
    ClusterJewels,
    /// `PoE` 1 Crucible weapon passive modifiers.
    Crucible,
    /// `PoE` 1 tattoos and runegrafts.
    Tattoos,
    /// Timeless jewel substitute and addition passives. Data parity checks it, but the export
    /// keeps upstream's table, which matches the committed timeless jewel tables.
    Legion,
    /// Stat description scopes of skills and the names of value functions.
    StatDescriptions,
    /// Gems and granted effects (upstream `Data/Gems.lua` and `Data/Skills/*.lua`).
    Skills,
    /// Minions and spectres (upstream `Data/Minions.lua` and `Data/Spectres.lua`).
    Minions,
    /// `PoE` 1 boss skill presets (upstream `Data/BossSkills.lua`).
    BossSkills,
    /// Hand-written global skill stat mappings (`Data/SkillStatMap.lua`).
    SkillStatMap,
    /// Trade query modifiers and pseudo stats (`Data/QueryMods.lua`, `Data/TradeSiteStats.lua`).
    Trade,
    /// `PoE` 2 passive skill tree (`TreeData/<version>/tree.json`).
    Tree,
}

impl ExtractedTable {
    /// The table's name in the pins and ledgers.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bases => "bases",
            Self::Mods => "mods",
            Self::Misc => "misc",
            Self::CurrencyNames => "currency_names",
            Self::CharacterMeleeSkills => "character_melee_skills",
            Self::CharacterSkillDisplayMods => "character_skill_display_mods",
            Self::CharmEmpowerments => "charm_empowerments",
            Self::Affinities => "affinities",
            Self::StatLookups => "stat_lookups",
            Self::MasterMods => "master_mods",
            Self::Runes => "runes",
            Self::Viscera => "viscera",
            Self::Pantheons => "pantheons",
            Self::Costs => "costs",
            Self::FlavourText => "flavour_text",
            Self::Essence => "essence",
            Self::LiquidEmotions => "liquid_emotions",
            Self::Enchantments => "enchantments",
            Self::ClusterJewels => "cluster_jewels",
            Self::Crucible => "crucible",
            Self::Tattoos => "tattoos",
            Self::Legion => "legion",
            Self::StatDescriptions => "stat_descriptions",
            Self::Skills => "skills",
            Self::Minions => "minions",
            Self::BossSkills => "boss_skills",
            Self::SkillStatMap => "skill_stat_map",
            Self::Trade => "trade",
            Self::Tree => "tree",
        }
    }

    /// The table with this name in the pins and ledgers.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|table| table.as_str() == name)
    }

    /// Whether the game has the table.
    #[must_use]
    pub const fn exists_in(self, game: Game) -> bool {
        match self {
            Self::Bases
            | Self::Mods
            | Self::Misc
            | Self::CurrencyNames
            | Self::Costs
            | Self::FlavourText
            | Self::Essence
            | Self::Legion
            | Self::StatDescriptions
            | Self::Skills
            | Self::Minions
            | Self::SkillStatMap
            | Self::Trade => true,
            Self::CharacterMeleeSkills
            | Self::CharacterSkillDisplayMods
            | Self::CharmEmpowerments
            | Self::Affinities
            | Self::StatLookups
            | Self::Runes
            | Self::LiquidEmotions
            | Self::Tree => matches!(game, Game::Poe2),
            Self::MasterMods
            | Self::Viscera
            | Self::Pantheons
            | Self::Enchantments
            | Self::ClusterJewels
            | Self::Crucible
            | Self::Tattoos
            | Self::BossSkills => matches!(game, Game::Poe1),
        }
    }

    const ALL: [Self; 29] = [
        Self::Bases,
        Self::Mods,
        Self::Misc,
        Self::CurrencyNames,
        Self::CharacterMeleeSkills,
        Self::CharacterSkillDisplayMods,
        Self::CharmEmpowerments,
        Self::Affinities,
        Self::StatLookups,
        Self::MasterMods,
        Self::Runes,
        Self::Viscera,
        Self::Pantheons,
        Self::Costs,
        Self::FlavourText,
        Self::Essence,
        Self::LiquidEmotions,
        Self::Enchantments,
        Self::ClusterJewels,
        Self::Crucible,
        Self::Tattoos,
        Self::Legion,
        Self::StatDescriptions,
        Self::Skills,
        Self::Minions,
        Self::BossSkills,
        Self::SkillStatMap,
        Self::Trade,
        Self::Tree,
    ];
}

/// Repository and game client pins for an upstream section.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Pin {
    /// Upstream Git commit.
    pub commit: String,
    /// Game client build, when the section pins an installed client.
    pub client_build: Option<u32>,
    /// Target passive tree version of new builds (for example `3_30` or `1_0`).
    #[serde(default)]
    pub target_tree: Option<String>,
    /// Exported passive tree versions in upstream order.
    #[serde(default)]
    pub trees: Vec<String>,
    /// Exported Atlas passive trees: `PoE 1` `<version>=<tag>` entries (e.g. `3_30=3.30.0`), and
    /// `PoE 2` versions (e.g. `1_0`) whose newest version comes from the client at `client_build`.
    #[serde(default)]
    pub atlas_trees: Vec<String>,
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

    /// Returns the Atlas tree `(version, tag)` pairs in pin order.
    ///
    /// # Errors
    ///
    /// Returns an error if an entry does not have the `<version>=<tag>` form or duplicates a
    /// version.
    pub fn atlas_tree_tags(&self) -> Result<Vec<(String, String)>, String> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::with_capacity(self.atlas_trees.len());
        for entry in &self.atlas_trees {
            let (version, tag) = entry
                .split_once('=')
                .filter(|(version, tag)| !version.is_empty() && !tag.is_empty())
                .ok_or_else(|| {
                    format!(
                        "{PINS_PATH}: invalid atlas_trees entry '{entry}': expected <version>=<tag>"
                    )
                })?;
            if !seen.insert(version) {
                return Err(format!(
                    "{PINS_PATH}: duplicate atlas_trees version '{version}'"
                ));
            }
            out.push((version.to_owned(), tag.to_owned()));
        }
        Ok(out)
    }

    /// Returns the pinned Atlas tree versions in pin order, without the `PoE 1` tags.
    ///
    /// # Errors
    ///
    /// Returns an error if an `atlas_trees` entry has no version or duplicates a version.
    pub fn atlas_tree_versions(&self) -> Result<Vec<String>, String> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::with_capacity(self.atlas_trees.len());
        for entry in &self.atlas_trees {
            let version = entry.split_once('=').map_or(entry.as_str(), |(v, _)| v);
            if version.is_empty() {
                return Err(format!(
                    "{PINS_PATH}: invalid atlas_trees entry '{entry}': expected a version"
                ));
            }
            if !seen.insert(version) {
                return Err(format!(
                    "{PINS_PATH}: duplicate atlas_trees version '{version}'"
                ));
            }
            out.push(version.to_owned());
        }
        Ok(out)
    }
}

/// File that pins the upstream commits and game client builds.
pub const PINS_PATH: &str = "docs/upstream-pins.toml";

/// Start of the reason of a ledger entry where `pobrs` follows the game client and upstream
/// differs. A branch can add such an entry without a change to the pins.
pub const CLIENT_DATA_REASON: &str = "Client data:";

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
        check_atlas_trees(section, pin)?;
        check_extracted_tables(section, pin)?;
    }
    Ok(pins)
}

/// `PoE 1` pins a GGG export tag for each Atlas tree. `PoE 2` pins bare versions, and the export
/// reads the newest from the client at `client_build`.
fn check_atlas_trees(section: &str, pin: &Pin) -> Result<(), String> {
    if pin.atlas_trees.is_empty() {
        return Ok(());
    }
    match section {
        "poe1" => pin.atlas_tree_tags().map(drop),
        "poe2" if pin.client_build.is_none() => Err(format!(
            "{PINS_PATH}: [poe2] needs a game client_build for atlas_trees"
        )),
        "poe2" => match pin.atlas_trees.iter().find(|entry| entry.contains('=')) {
            Some(entry) => Err(format!(
                "{PINS_PATH}: [poe2] atlas_trees entry '{entry}' has a tag, but the PoE 2 \
                 Atlas tree comes from the game client"
            )),
            None => pin.atlas_tree_versions().map(drop),
        },
        _ => Err(format!("{PINS_PATH}: [{section}] cannot pin atlas_trees")),
    }
}

/// Rejects tables that the section's game does not have, and `legion`, which stays synced with
/// the committed timeless jewel tables via `task export:legion` and `task export:timeless`.
fn check_extracted_tables(section: &str, pin: &Pin) -> Result<(), String> {
    let game = match section {
        "poe1" => Game::Poe1,
        "poe2" => Game::Poe2,
        _ => return Ok(()),
    };
    for &table in &pin.extracted_tables {
        if table == ExtractedTable::Legion {
            return Err(format!(
                "{PINS_PATH}: [{section}] cannot extract legion: the timeless jewel tables \
                 index legion.json; regenerate both with task export:legion and task export:timeless"
            ));
        }
        if !table.exists_in(game) {
            return Err(format!(
                "{PINS_PATH}: [{section}] extracts {}, which {game} does not have",
                table.as_str()
            ));
        }
    }
    Ok(())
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
            "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = ['liquid_emotions']",
            "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = ['legion']",
            "[poe2]\ncommit = 'c'\nextracted_tables = ['bases']",
            "[parity]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['bases']",
            "[other]\ncommit = 'c'",
            "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = ['runes']",
            "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['viscera']",
            "[poe2]\ncommit = 'c'\nclient_build = 334416\natlas_trees = ['1_0=1.0.0']",
            "[poe2]\ncommit = 'c'\natlas_trees = ['1_0']",
            "[poe2]\ncommit = 'c'\nclient_build = 334416\natlas_trees = ['1_0', '1_0']",
            "[parity]\ncommit = 'c'\natlas_trees = ['1_0']",
            "[poe1]\ncommit = 'c'\natlas_trees = ['bad-entry']",
            "[poe1]\ncommit = 'c'\natlas_trees = ['3_30=3.30.0', '3_30=3.30.1']",
        ] {
            assert!(parse_pins(config).is_err(), "{config}");
        }
    }

    #[test]
    fn atlas_tree_versions_drop_poe1_tags() -> Result<(), String> {
        let pins = parse_pins(
            "[poe1]\ncommit = 'c'\natlas_trees = ['3_30=3.30.0']\n\
             [poe2]\ncommit = 'c'\nclient_build = 334416\natlas_trees = ['1_0']",
        )?;
        assert_eq!(
            game_pin(&pins, Game::Poe1)?.atlas_tree_versions()?,
            ["3_30"]
        );
        assert_eq!(game_pin(&pins, Game::Poe2)?.atlas_tree_versions()?, ["1_0"]);
        Ok(())
    }

    #[test]
    fn table_names_round_trip() {
        for table in ExtractedTable::ALL {
            assert_eq!(ExtractedTable::from_name(table.as_str()), Some(table));
        }
        assert_eq!(ExtractedTable::from_name("unknown"), None);
    }
}
