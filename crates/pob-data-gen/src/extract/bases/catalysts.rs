//! The catalysts of jewellery (`AlternateQualityTypes`).

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::tables::{col_key, col_key_list, col_str, read_table, read_table_prefix};
use crate::game_data::CatalystDef;

/// The columns of `ModEffectStats` that the export reads: `Stats` and `Tags`. The `PoE` 2 client
/// rows are one `Bool` narrower than the vendored schema, so the export reads only these.
const EFFECT_STAT_COLUMNS: usize = 2;

/// Reads the catalysts of jewellery. The `PoE` 1 catalysts are sorted by name and the `PoE` 2
/// catalysts are in client row order, as upstream lists them.
pub(super) fn catalysts(
    game: Game,
    files: &GameFiles,
    schema: &SpecSchema,
    base_items: &DatTable,
) -> Result<Vec<CatalystDef>, String> {
    let quality_types = read_table(files, schema, game, "AlternateQualityTypes")?;
    match game {
        Game::Poe1 => {
            let mut catalysts =
                jewellery_catalysts(&quality_types, base_items, |_| Ok(Vec::new()))?;
            catalysts.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(catalysts)
        }
        Game::Poe2 => {
            let effect_stats =
                read_table_prefix(files, schema, game, "ModEffectStats", EFFECT_STAT_COLUMNS)?;
            let tags = read_table(files, schema, game, "Tags")?;
            poe2_catalysts(&quality_types, base_items, &effect_stats, &tags)
        }
    }
}

/// The `PoE` 2 catalysts, with the mod tags of their `ModEffectStats` row.
pub(super) fn poe2_catalysts(
    quality_types: &DatTable,
    base_items: &DatTable,
    effect_stats: &DatTable,
    tags: &DatTable,
) -> Result<Vec<CatalystDef>, String> {
    jewellery_catalysts(quality_types, base_items, |row| {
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
        Ok(tag_ids)
    })
}

/// The rows whose id starts with `Jewellery`. The other `PoE` 1 rows are the quality kinds of
/// maps. The other `PoE` 2 rows are the Refined catalysts of jewels: they have the quality line
/// and the tags of a jewellery row, and item text names them by its name.
fn jewellery_catalysts(
    quality_types: &DatTable,
    base_items: &DatTable,
    tags: impl Fn(DatRow<'_>) -> Result<Vec<String>, String>,
) -> Result<Vec<CatalystDef>, String> {
    let mut catalysts = Vec::new();
    for row in quality_types.rows() {
        let id = col_str(row, "Id")?;
        if !id.starts_with("Jewellery") {
            continue;
        }
        let base = col_key(row, "BaseItemType")?
            .and_then(|key| base_items.row(key))
            .ok_or_else(|| format!("catalyst {id} has no base item"))?;
        let base_name = col_str(base, "Name")?;
        let name = base_name
            .strip_suffix(" Catalyst")
            .ok_or_else(|| format!("catalyst {id} has the base {base_name}"))?
            .to_owned();
        catalysts.push(CatalystDef {
            tags: tags(row)?,
            id,
            name,
            quality_line: col_str(row, "Description")?,
        });
    }
    Ok(catalysts)
}
