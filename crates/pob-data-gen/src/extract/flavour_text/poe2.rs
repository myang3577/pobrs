//! `PoE` 2 unique flavour text extraction (ports upstream `Export/Scripts/flavourText.lua`).

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};

use super::stash_row_name_and_visual_id;
use crate::extract::descriptions::csd_format::sanitise_text;
use crate::extract::tables::{col_key, col_str, read_table};
use crate::game_data::FlavourTextDef;

const FORCED_NAME_MAP: &[(&str, &str)] = &[
    ("FourUniqueSceptre6", "Guiding Palm"),
    ("FourUniqueSceptre6a", "Guiding Palm of the Heart"),
    ("FourUniqueSceptre6b", "Guiding Palm of the Eye"),
    ("FourUniqueSceptre6c", "Guiding Palm of the Mind"),
    ("VaalLimbReplacements", "Transcendent Limb"),
];

pub(super) fn extract(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<Vec<FlavourTextDef>, String> {
    let stash_layout = read_table(files, schema, Game::Poe2, "UniqueStashLayout")?;
    let words = read_table(files, schema, Game::Poe2, "Words")?;
    let visuals = read_table(files, schema, Game::Poe2, "ItemVisualIdentity")?;
    let unique_origins = read_table(files, schema, Game::Poe2, "UniqueOrigins")?;
    let origins = read_table(files, schema, Game::Poe2, "Origin")?;
    let flavour_table = read_table(files, schema, Game::Poe2, "FlavourText")?;

    let mut origin_by_name: HashMap<String, String> =
        HashMap::with_capacity(unique_origins.row_count());
    for row in unique_origins.rows() {
        let Some(word_row) = col_key(row, "Unique")?.and_then(|key| words.row(key)) else {
            continue;
        };
        let Some(origin_row) = col_key(row, "Origin")?.and_then(|key| origins.row(key)) else {
            continue;
        };
        let unique_name = sanitise_text(&col_str(word_row, "Text2")?);
        let origin_id = col_str(origin_row, "Id")?;
        origin_by_name.entry(unique_name).or_insert(origin_id);
    }

    let mut unique_name_lookup: HashMap<String, String> =
        HashMap::with_capacity(stash_layout.row_count());
    let mut origin_lookup: HashMap<String, String> = HashMap::new();
    for row in stash_layout.rows() {
        let Some((raw_name, raw_id)) = stash_row_name_and_visual_id(row, &words, &visuals)? else {
            continue;
        };
        let name = sanitise_text(&raw_name);
        let id = normalize_id(&raw_id).to_owned();
        if let Some(origin) = origin_by_name.get(&name) {
            origin_lookup.insert(id.clone(), origin.clone());
        }
        unique_name_lookup.insert(id, name);
    }

    let mut out = Vec::new();
    for row in flavour_table.rows() {
        let raw_id = col_str(row, "Id")?;
        let norm_id = normalize_id(&raw_id);
        let name = forced_name(norm_id)
            .map(str::to_owned)
            .or_else(|| unique_name_lookup.get(norm_id).cloned());
        if let Some(name) = name {
            let origin = origin_lookup.get(norm_id).cloned();
            let text = clean_and_split(&col_str(row, "Text")?);
            out.push(FlavourTextDef {
                id: raw_id,
                name,
                origin,
                text,
            });
        }
    }
    Ok(out)
}

fn forced_name(id: &str) -> Option<&'static str> {
    FORCED_NAME_MAP
        .iter()
        .find_map(|&(key, name)| (key == id).then_some(name))
}

fn normalize_id(id: &str) -> &str {
    id.split('_').next().unwrap_or(id)
}

fn clean_and_split(raw: &str) -> Vec<String> {
    raw.replace("\r\n", "\n")
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}
