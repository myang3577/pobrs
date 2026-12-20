//! Reads modifier stats and lookup names used to render stat descriptions.

use std::collections::{HashMap, HashSet};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::tables::{col_interval, col_key, col_key_list, col_str, read_optional_table};

use super::csd_format::StatRange;

/// Reads `Stat1..Stat6` and `Stat1Value..Stat6Value` from a `Mods` row.
pub(in crate::extract) fn read_mod_stats(
    mod_row: DatRow<'_>,
    stats_table: &DatTable,
    skip_stat_ids: &HashSet<String>,
) -> Result<HashMap<String, StatRange>, String> {
    let mut out = HashMap::new();
    for i in 1..=6 {
        let Some(stat_key) = col_key(mod_row, &format!("Stat{i}"))? else {
            continue;
        };
        let Some(stat_row) = stats_table.row(stat_key) else {
            continue;
        };
        let stat_id = col_str(stat_row, "Id")?;
        if skip_stat_ids.contains(&stat_id) {
            continue;
        }
        let (min, max) = col_interval(mod_row, &format!("Stat{i}Value"))?;
        out.insert(
            stat_id,
            StatRange {
                min: f64::from(min),
                max: f64::from(max),
            },
        );
    }
    Ok(out)
}

/// Reads `ImplicitTags` of a `Mods` row as a list of tag IDs.
pub(in crate::extract) fn read_mod_implicit_tags(
    mod_row: DatRow<'_>,
    tags_table: &DatTable,
) -> Result<Vec<String>, String> {
    let keys = col_key_list(mod_row, "ImplicitTags")?;
    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        if let Some(tag_row) = tags_table.row(key) {
            out.push(col_str(tag_row, "Id")?);
        }
    }
    Ok(out)
}

/// Loads `ItemClasses.Name` rows for `mod_value_to_item_class`.
pub(in crate::extract) fn load_item_class_names(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
) -> Result<Vec<String>, String> {
    let Some(table) = read_optional_table(files, schema, game, "ItemClasses")? else {
        return Ok(Vec::new());
    };
    let mut names = Vec::with_capacity(table.row_count());
    for row in table.rows() {
        names.push(col_str(row, "Name")?);
    }
    Ok(names)
}
