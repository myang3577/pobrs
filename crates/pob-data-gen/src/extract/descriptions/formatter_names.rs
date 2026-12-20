//! `PoE` 1 names of the stat description functions that turn a value into a name (3.30 replaced
//! the per-value descriptions of these stats), from upstream `getDescriptionFormatterNames` in
//! `Export/statdesc.lua`. The stat value is a row number of the table.

use std::collections::HashMap;

use pob_core::Game::Poe1;
use pob_game_files::{DatTable, GameFiles, SpecSchema};

use crate::extract::tables::{col_key, col_str, read_optional_table};

/// The names of each formatter function, by function name.
pub(in crate::extract) fn poe1_formatter_names(
    files: &GameFiles,
    schema: &SpecSchema,
    client_strings: Option<&DatTable>,
) -> Result<HashMap<String, Vec<String>>, String> {
    let mut names = HashMap::new();
    if let Some(cs) = client_strings {
        names.insert("pelagic_pearl_slot".to_owned(), collect_pearl_slots(cs)?);
        if let Some(radii) = read_optional_table(files, schema, Poe1, "PassiveJewelRadii")? {
            names.insert(
                "passive_jewel_radius".to_owned(),
                collect_radii_names(&radii, cs)?,
            );
        }
    }
    for (formatter, table_name, col) in [
        ("fishing_lure_type", "FishingLureTypes", "Name"),
        ("fishing_hook_type", "FishingHookTypes", "Name"),
        (
            "shaper_apparition_ability",
            "ShaperApparitionAbility",
            "Name",
        ),
        ("minion_doubling_type", "MinionDoublingStatTypes", "Name"),
        ("atlas_exile_citadel_index", "AtlasExiles", "CitadelName"),
        ("elder_guardian_index", "ElderGuardians", "Name"),
    ] {
        if let Some(table) = read_optional_table(files, schema, Poe1, table_name)? {
            names.insert(formatter.to_owned(), collect_column_strings(&table, col)?);
        }
    }
    Ok(names)
}

fn collect_pearl_slots(cs: &DatTable) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for row in cs.rows() {
        if col_str(row, "Id")?.starts_with("PelagicPearlSlotType") {
            out.push(col_str(row, "Text")?);
        }
    }
    Ok(out)
}

fn collect_radii_names(radii: &DatTable, cs: &DatTable) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(radii.row_count());
    for row in radii.rows() {
        if let Some(cs_row) = col_key(row, "Name")?.and_then(|k| cs.row(k)) {
            out.push(col_str(cs_row, "Text")?);
        }
    }
    Ok(out)
}

fn collect_column_strings(table: &DatTable, col: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(table.row_count());
    for row in table.rows() {
        out.push(col_str(row, col)?);
    }
    Ok(out)
}
