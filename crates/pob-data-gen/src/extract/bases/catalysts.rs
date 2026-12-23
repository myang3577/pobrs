//! The catalysts of jewellery (`AlternateQualityTypes`).

use std::collections::BTreeSet;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use super::shared::CommonTables;
use crate::extract::tables::{col_key, col_key_list, col_str, read_table, read_table_prefix};
use crate::game_data::CatalystDef;

/// The columns of `ModEffectStats` that the export reads: `Stats` and `Tags`. The `PoE` 2 client
/// rows are one `Bool` narrower than the vendored schema, so the export reads only these.
const EFFECT_STAT_COLUMNS: usize = 2;

/// The facts of a catalyst that only the `PoE` 2 client has.
#[derive(Default)]
struct Poe2Facts {
    tags: Vec<String>,
    item_classes: Vec<String>,
    jewel_base_id: Option<String>,
}

/// Reads the catalysts of jewellery. The `PoE` 1 catalysts are sorted by name and the `PoE` 2
/// catalysts are in client row order, as upstream lists them.
pub(super) fn catalysts(
    game: Game,
    files: &GameFiles,
    schema: &SpecSchema,
    common: &CommonTables,
) -> Result<Vec<CatalystDef>, String> {
    let base_items = &common.base_items;
    let quality_types = read_table(files, schema, game, "AlternateQualityTypes")?;
    match game {
        Game::Poe1 => {
            let mut catalysts =
                jewellery_catalysts(&quality_types, base_items, |_| Ok(Poe2Facts::default()))?;
            catalysts.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(catalysts)
        }
        Game::Poe2 => {
            let effect_stats =
                read_table_prefix(files, schema, game, "ModEffectStats", EFFECT_STAT_COLUMNS)?;
            let tags = read_table(files, schema, game, "Tags")?;
            poe2_catalysts(
                &quality_types,
                base_items,
                &common.item_classes,
                &effect_stats,
                &tags,
            )
        }
    }
}

/// The `PoE` 2 catalysts, with the mod tags of their `ModEffectStats` row and the item classes
/// that take them.
pub(super) fn poe2_catalysts(
    quality_types: &DatTable,
    base_items: &DatTable,
    item_classes: &DatTable,
    effect_stats: &DatTable,
    tags: &DatTable,
) -> Result<Vec<CatalystDef>, String> {
    let catalysts = jewellery_catalysts(quality_types, base_items, |row| {
        let id = col_str(row, "Id")?;
        let effect = col_key(row, "ModEffectStat")?
            .and_then(|key| effect_stats.row(key))
            .ok_or_else(|| format!("catalyst {id} has no ModEffectStats row"))?;
        let tag_ids = col_key_list(effect, "Tags")?
            .into_iter()
            .map(|key| {
                let tag = tags
                    .row(key)
                    .ok_or_else(|| format!("catalyst {id} has no Tags row {key}"))?;
                col_str(tag, "Id")
            })
            .collect::<Result<Vec<_>, _>>()?;
        if tag_ids.is_empty() {
            return Err(format!("catalyst {id} has no mod tags"));
        }
        Ok(Poe2Facts {
            tags: tag_ids,
            item_classes: poe2_item_classes(quality_types, item_classes, row)?,
            jewel_base_id: Some(refined_base_id(quality_types, base_items, row)?),
        })
    })?;
    // Each other row must be the Refined catalyst of a jewellery row, or its item classes would
    // be lost.
    for row in quality_types.rows() {
        let line = col_str(row, "Description")?;
        if !catalysts
            .iter()
            .any(|catalyst| catalyst.quality_line == line)
        {
            let id = col_str(row, "Id")?;
            return Err(format!(
                "catalyst {id} has the quality line of no jewellery catalyst"
            ));
        }
    }
    Ok(catalysts)
}

/// The `ItemClasses.Name` of every row with the quality line of the jewellery row `row`: the
/// jewellery classes, and the jewel class of its Refined catalyst. Sorted.
fn poe2_item_classes(
    quality_types: &DatTable,
    item_classes: &DatTable,
    row: DatRow<'_>,
) -> Result<Vec<String>, String> {
    let line = col_str(row, "Description")?;
    let mut names = BTreeSet::new();
    for other in quality_types.rows() {
        if col_str(other, "Description")? != line {
            continue;
        }
        for key in col_key_list(other, "ItemClass")? {
            let Some(class) = item_classes.row(key) else {
                let id = col_str(other, "Id")?;
                return Err(format!("catalyst {id} has no ItemClasses row {key}"));
            };
            names.insert(col_str(class, "Name")?);
        }
    }
    if names.is_empty() {
        return Err(format!(
            "catalyst {} has no item classes",
            col_str(row, "Id")?
        ));
    }
    Ok(names.into_iter().collect())
}

/// The base item ID of the Refined catalyst of the jewellery row `row`: the other row with its
/// quality line.
fn refined_base_id(
    quality_types: &DatTable,
    base_items: &DatTable,
    row: DatRow<'_>,
) -> Result<String, String> {
    let line = col_str(row, "Description")?;
    for other in quality_types.rows() {
        if col_str(other, "Description")? == line && !is_jewellery(other)? {
            return col_str(base_item(base_items, other)?, "Id");
        }
    }
    Err(format!(
        "catalyst {} has no Refined catalyst",
        col_str(row, "Id")?
    ))
}

fn is_jewellery(row: DatRow<'_>) -> Result<bool, String> {
    Ok(col_str(row, "Id")?.starts_with("Jewellery"))
}

/// The base item of the `AlternateQualityTypes` row `row`.
fn base_item<'a>(base_items: &'a DatTable, row: DatRow<'_>) -> Result<DatRow<'a>, String> {
    col_key(row, "BaseItemType")?
        .and_then(|key| base_items.row(key))
        .ok_or_else(|| {
            let id = col_str(row, "Id").unwrap_or_default();
            format!("catalyst {id} has no base item")
        })
}

/// The rows whose id starts with `Jewellery`. The other `PoE` 1 rows are the quality kinds of
/// maps. The other `PoE` 2 rows are the Refined catalysts of jewels: they have the quality line
/// and the tags of a jewellery row, and item text names them by its name.
fn jewellery_catalysts(
    quality_types: &DatTable,
    base_items: &DatTable,
    poe2_facts: impl Fn(DatRow<'_>) -> Result<Poe2Facts, String>,
) -> Result<Vec<CatalystDef>, String> {
    let mut catalysts = Vec::new();
    for row in quality_types.rows() {
        if !is_jewellery(row)? {
            continue;
        }
        let id = col_str(row, "Id")?;
        let base = base_item(base_items, row)?;
        let base_name = col_str(base, "Name")?;
        let name = base_name
            .strip_suffix(" Catalyst")
            .ok_or_else(|| format!("catalyst {id} has the base {base_name}"))?
            .to_owned();
        let Poe2Facts {
            tags,
            item_classes,
            jewel_base_id,
        } = poe2_facts(row)?;
        catalysts.push(CatalystDef {
            tags,
            item_classes,
            base_id: col_str(base, "Id")?,
            jewel_base_id,
            id,
            name,
            quality_line: col_str(row, "Description")?,
        });
    }
    Ok(catalysts)
}
