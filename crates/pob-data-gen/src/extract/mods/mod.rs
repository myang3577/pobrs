//! Extracts modifier pools and scaling rules from the game install.

pub(super) mod cli;
mod poe1;
mod poe2;
pub(super) mod pools;
mod scalability;

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, Value};
use serde::Serialize;

use super::descriptions::csd::StatDescriptorTable;
use super::tables::{col_key_list, col_str};
use crate::assets::game_files::{GameInstall, OpenInstall};

#[derive(Serialize)]
pub(in crate::extract) struct ExtractedMods {
    pub(in crate::extract) pools: BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
    scalability: BTreeMap<String, Vec<scalability::Rule>>,
}

impl ExtractedMods {
    pub(in crate::extract) fn lookup_formats(&self) -> BTreeMap<&str, &str> {
        self.scalability
            .iter()
            .filter_map(|(line, rules)| match rules.as_slice() {
                [rule] => Some((line.as_str(), rule.first_format()?)),
                _ => None,
            })
            .collect()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::extract) struct ExportedMod {
    #[serde(rename = "type")]
    pub(in crate::extract) kind: Option<String>,
    pub(in crate::extract) affix: String,
    pub(in crate::extract) lines: Vec<String>,
    pub(in crate::extract) stat_order: Vec<f64>,
    pub(in crate::extract) level: i32,
    pub(in crate::extract) group: String,
    /// `ModFamily` IDs of a `PoE` 2 modifier. An item has at most one modifier of a family.
    pub(in crate::extract) families: Vec<String>,
    pub(in crate::extract) weight_key: Vec<String>,
    pub(in crate::extract) weight_val: Vec<i32>,
    pub(in crate::extract) weight_multiplier_key: Vec<String>,
    pub(in crate::extract) weight_multiplier_val: Vec<i32>,
    pub(in crate::extract) tags: Vec<String>,
    pub(in crate::extract) mod_tags: Vec<String>,
    pub(in crate::extract) unscalable: bool,
    pub(in crate::extract) node_type: Option<i32>,
    /// Trade stat hash -> described lines (`PoE` 2 `tradeHashes` of `Export/Scripts/mods.lua`).
    #[serde(skip)]
    pub(in crate::extract) trade_hashes: BTreeMap<u32, Vec<String>>,
}

struct ModRow {
    id: String,
    name: String,
    domain: i32,
    generation: i32,
    family: Vec<String>,
    spawn_tags: Vec<String>,
    has_aura_flags: bool,
}

impl ModRow {
    fn has_spawn_tag(&self, tag: &str) -> bool {
        self.spawn_tags.iter().any(|value| value == tag)
    }

    fn read(
        row: DatRow<'_>,
        family: &DatTable,
        tags: &DatTable,
        game: Game,
    ) -> Result<Self, String> {
        let has_aura_flags = if game == Game::Poe1 {
            match row.get("AuraFlags").map_err(|err| err.to_string())? {
                Value::List(flags) => !flags.is_empty(),
                other => return Err(format!("invalid AuraFlags cell: {other:?}")),
            }
        } else {
            false
        };
        Ok(Self {
            id: col_str(row, "Id")?,
            name: col_str(row, "Name")?,
            domain: read_number(row, "Domain")?,
            generation: read_number(row, "GenerationType")?,
            family: read_ids(row, "Family", family)?,
            spawn_tags: read_ids(row, "SpawnTags", tags)?,
            has_aura_flags,
        })
    }
}

fn read_number(row: DatRow<'_>, field: &str) -> Result<i32, String> {
    match row.get(field).map_err(|err| err.to_string())? {
        Value::Int(value) => Ok(value),
        Value::UInt(value) => i32::try_from(value).map_err(|err| format!("{field}: {err}")),
        other => Err(format!("invalid {field} number: {other:?}")),
    }
}

fn read_ids(row: DatRow<'_>, field: &str, table: &DatTable) -> Result<Vec<String>, String> {
    col_key_list(row, field)?
        .into_iter()
        .map(|index| lookup_id(table, index, field))
        .collect()
}

fn lookup_id(table: &DatTable, index: usize, field: &str) -> Result<String, String> {
    let row = table
        .row(index)
        .ok_or_else(|| format!("{field} references missing row {index}"))?;
    col_str(row, "Id")
}

impl ExportedMod {
    fn kind(game: Game, info: &ModRow) -> Option<String> {
        let kind = match info.generation {
            1 => "Prefix",
            2 => "Suffix",
            3 if game == Game::Poe1 => return poe1::intrinsic_type(info),
            3 if info.id.contains("SpecialCorruption") => "SpecialCorrupted",
            5 => "Corrupted",
            24 if game == Game::Poe1 => "ScourgeUpside",
            25 if game == Game::Poe1 => "ScourgeDownside",
            28 if game == Game::Poe1 => "Exarch",
            29 if game == Game::Poe1 => "Eater",
            _ => return None,
        };
        Some(kind.to_owned())
    }
}

pub(super) fn extract_mods(game: Game, install: &GameInstall) -> Result<ExtractedMods, String> {
    let open = install.open(game)?;
    extract_mods_from_open(&open)
}

/// Extracts modifier pools and scalability from an already-opened game install.
pub(in crate::extract) fn extract_mods_from_open(
    open: &OpenInstall,
) -> Result<ExtractedMods, String> {
    let game = open.game;
    let extractor = pools::ModExtractor::load(game, &open.files, &open.schema)?;
    let path = match game {
        Game::Poe1 => "Metadata/StatDescriptions/stat_descriptions.csd",
        Game::Poe2 => "Data/StatDescriptions/stat_descriptions.csd",
    };
    let descriptors = StatDescriptorTable::load_files(&open.files, game, &[path])?;
    let scalability = scalability::describe(&descriptors, &extractor.stats)?;
    let pools = extractor.extract(game, &descriptors)?;
    Ok(ExtractedMods { pools, scalability })
}
