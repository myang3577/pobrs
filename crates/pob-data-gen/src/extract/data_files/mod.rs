//! Extracts the game-file tables that replace upstream `Data/*.lua` files read by the exports:
//! `Misc`, `CurrencyNames`, `CharacterMeleeSkills`, `CharacterSkillDisplayMods`,
//! `CharmEmpowerments`, `Affinities`, `StatLookups`, `ModMaster`, `ModRunes`, `Viscera`, and
//! `Pantheons`. Each table has the shape of its upstream file, so the Lua exports read the
//! extracted JSON in place of the file. Runes and pantheons have the shape of the game data bundle.

mod characters;
pub(super) mod cli;
mod currency_names;
mod item_bonuses;
pub(crate) mod keywords;
pub(in crate::extract) mod master_mods;
mod melee_skills;
mod misc;
mod pantheons;
pub(in crate::extract) mod reference;
pub(in crate::extract) mod runes;
pub(in crate::extract) mod trade;
mod viscera;

pub(crate) use self::characters::extract as extract_characters;
pub(crate) use self::misc::boss_stats::extract as extract_boss_stats;
pub(crate) use self::misc::shapeshift::extract as extract_shapeshift_forms;
pub(crate) use self::misc::{MapLevels, Misc, extract as extract_misc};

use pob_core::Game;
use pob_game_files::DatTable;
use serde::Serialize;
use serde_json::Value;

use super::bases::extract_bases_from_files;
use super::descriptions::csd::StatDescriptorTable;
use super::descriptions::csd_format::FormatterLookups;
use super::descriptions::mod_stats::load_item_class_names;
use super::descriptions::poe2_lookups::{self, Poe2Names};
use super::mods::pools::{DescribedMod, ModExtractor};
use super::pins::ExtractedTable;
use crate::assets::game_files::OpenInstall;
use crate::game_data::RuneDef;

/// The tables of this module, in the order that the export and data parity process them.
pub(super) const DATA_FILE_TABLES: [ExtractedTable; 11] = [
    ExtractedTable::Misc,
    ExtractedTable::CurrencyNames,
    ExtractedTable::CharacterMeleeSkills,
    ExtractedTable::CharacterSkillDisplayMods,
    ExtractedTable::CharmEmpowerments,
    ExtractedTable::Affinities,
    ExtractedTable::StatLookups,
    ExtractedTable::MasterMods,
    ExtractedTable::Runes,
    ExtractedTable::Viscera,
    ExtractedTable::Pantheons,
];

/// Extracts `table` of the install's game as JSON in the shape of its upstream `Data/*.lua` file.
/// Runes and pantheons have the shape of the game data bundle.
pub(super) fn extract_table(
    table: ExtractedTable,
    install: &OpenInstall,
    client_build: u32,
) -> Result<Value, String> {
    if !table.exists_in(install.game) {
        return Err(format!("{} has no {} table", install.game, table.as_str()));
    }
    match table {
        ExtractedTable::Misc => json(&misc::extract(install)?),
        ExtractedTable::CurrencyNames => json(&currency_names::extract(install)?),
        ExtractedTable::CharacterMeleeSkills => json(&melee_skills::extract(install)?),
        ExtractedTable::CharacterSkillDisplayMods => json(
            &extract_bases_from_files(&install.files, &install.schema, install.game, client_build)?
                .display_skills,
        ),
        ExtractedTable::CharmEmpowerments => json(&extract_charm_empowerments(install)?),
        ExtractedTable::Affinities => json(&extract_affinities(install)?),
        ExtractedTable::StatLookups => json(&extract_stat_lookups(install)?),
        ExtractedTable::MasterMods => {
            json(&master_mods::extract(install, &ModText::load(install)?)?)
        }
        ExtractedTable::Runes => json(&extract_runes(install)?),
        ExtractedTable::Viscera => json(&viscera::extract(install, &ModText::load(install)?)?),
        ExtractedTable::Pantheons => json(&pantheons::extract(install)?),
        _ => Err(format!("{} is not a data file table", table.as_str())),
    }
}

/// Extracts the runes and soul cores of `PoE` 2 in the shape of the game data bundle.
pub(super) fn extract_runes(install: &OpenInstall) -> Result<Vec<RuneDef>, String> {
    Ok(extract_runes_for_trade(install)?.runes)
}

/// Extracts `PoE` 2 runes along with per-slot trade hashes for the trade query generator.
pub(in crate::extract) fn extract_runes_for_trade(
    install: &OpenInstall,
) -> Result<runes::ExtractedRunes, String> {
    let (descriptors, lookups) = load_stat_descriptions(install)?;
    runes::extract_with_trade(install, &descriptors, &lookups)
}

/// The path of `stat_descriptions.csd` in the files of `game`.
const fn stat_descriptions_path(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Metadata/StatDescriptions/stat_descriptions.csd",
        Game::Poe2 => "Data/StatDescriptions/stat_descriptions.csd",
    }
}

/// Loads `stat_descriptions.csd` of the install, with the item class names that its descriptions
/// read.
fn load_stat_descriptions(
    install: &OpenInstall,
) -> Result<(StatDescriptorTable, FormatterLookups), String> {
    let path = stat_descriptions_path(install.game);
    let descriptors = StatDescriptorTable::load_files(&install.files, install.game, &[path])?;
    let lookups = FormatterLookups {
        item_classes: load_item_class_names(&install.files, &install.schema, install.game)?,
        ..FormatterLookups::default()
    };
    Ok((descriptors, lookups))
}

/// Extracts the `PoE` 2 Wildwood Empowerment lines of each charm.
pub(in crate::extract) fn extract_charm_empowerments(
    install: &OpenInstall,
) -> Result<std::collections::BTreeMap<String, Vec<String>>, String> {
    item_bonuses::charm_empowerments(&item_bonuses::Describer::load(install)?)
}

/// Extracts the `PoE` 2 affinity bonuses.
pub(in crate::extract) fn extract_affinities(
    install: &OpenInstall,
) -> Result<std::collections::BTreeMap<String, crate::game_data::AffinityDef>, String> {
    item_bonuses::affinities(&item_bonuses::Describer::load(install)?)
}

/// Extracts the `PoE` 2 names that stat description functions look up by stat value.
pub(in crate::extract) fn extract_stat_lookups(install: &OpenInstall) -> Result<Poe2Names, String> {
    poe2_lookups::names(&install.files, &install.schema)
}

/// Extracts the names of the currency and of each other item on the currency exchange.
pub(in crate::extract) fn extract_currency_names(
    install: &OpenInstall,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    currency_names::extract_with_exchange(install)
}

/// Extracts `PoE` 1 crafting bench modifiers for the trade query generator.
pub(in crate::extract) fn extract_master_mods(
    install: &OpenInstall,
) -> Result<Vec<master_mods::MasterMod>, String> {
    master_mods::extract(install, &ModText::load(install)?)
}

fn json(table: &impl Serialize) -> Result<Value, String> {
    serde_json::to_value(table).map_err(|err| format!("failed to encode table: {err}"))
}

/// A number as Lua writes it with `tostring`: 14 significant digits. Upstream writes these numbers
/// into its `Data/*.lua` files.
pub(crate) fn lua_number(value: f64) -> f64 {
    format!("{value:.13e}").parse().unwrap_or(value)
}

/// Mod descriptions as upstream `describeMod` gives them with `stat_descriptions.csd`.
struct ModText {
    extractor: ModExtractor,
    descriptors: StatDescriptorTable,
}

impl ModText {
    fn load(install: &OpenInstall) -> Result<Self, String> {
        let path = stat_descriptions_path(install.game);
        Ok(Self {
            extractor: ModExtractor::load(install.game, &install.files, &install.schema)?,
            descriptors: StatDescriptorTable::load_files(&install.files, install.game, &[path])?,
        })
    }

    const fn mods(&self) -> &DatTable {
        &self.extractor.mods
    }

    fn describe(&self, game: Game, index: usize) -> Result<DescribedMod, String> {
        self.extractor
            .describe_row(game, index, &self.descriptors)
            .map_err(|err| format!("Mods row {index}: {err}"))
    }

    /// The lines of `stats`, each an ID with its value.
    fn describe_stats(&self, stats: &[(String, f64)]) -> Vec<String> {
        self.extractor.describe_values(stats, &self.descriptors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_numbers_as_lua_writes_them() {
        assert_eq!(lua_number(f64::from(4.99_f32)), 4.989_999_771_118_2);
        assert_eq!(lua_number(1.0 / 3.0), 0.333_333_333_333_33);
        assert_eq!(lua_number(6.7), 6.7);
    }
}
