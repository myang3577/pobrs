//! Builds the `PoE` 1 Foulborn unique modifier table from `data-src/poe1/foulborn.toml` and the
//! extracted `ModItemExclusive` and `ModFoulborn` modifier pools.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::FoulbornModDef;
use super::mods::ModsFile;

/// Upstream excludes Might of the Meek because its Foulborn variant changes jewel radius.
const EXCLUDED_UNIQUE: &str = "Might of the Meek";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FoulbornConfig {
    uniques: BTreeMap<String, BTreeMap<String, String>>,
}

/// Builds the sorted `foulborn` table for `PoE` 1.
pub(super) fn build_foulborn(
    config_path: &Path,
    mods: &ModsFile,
) -> Result<Vec<FoulbornModDef>, String> {
    let text = fs::read_to_string(config_path)
        .map_err(|err| format!("failed to read {}: {err}", config_path.display()))?;
    let config: FoulbornConfig = toml::from_str(&text)
        .map_err(|err| format!("invalid TOML in {}: {err}", config_path.display()))?;
    let exclusive = mods.pool("ModItemExclusive")?;
    let foulborn_pool = mods.pool("ModFoulborn")?;

    let mut entries: Vec<(String, String, FoulbornModDef)> = Vec::new();
    for (unique, mapping) in config.uniques {
        if unique == EXCLUDED_UNIQUE {
            continue;
        }
        for (original_id, mutated_id) in mapping {
            let original = exclusive.get(&original_id).ok_or_else(|| {
                format!("foulborn original mod '{original_id}' not found in ModItemExclusive")
            })?;
            let mutated = foulborn_pool.get(&mutated_id).ok_or_else(|| {
                format!("foulborn mutated mod '{mutated_id}' not found in ModFoulborn")
            })?;
            entries.push((
                unique.clone(),
                mutated_id,
                FoulbornModDef {
                    unique: unique.clone(),
                    original: original.lines.clone(),
                    mutated: mutated.lines.clone(),
                },
            ));
        }
    }
    entries.sort_by(|(ua, ma, _), (ub, mb, _)| ua.cmp(ub).then_with(|| ma.cmp(mb)));
    Ok(entries.into_iter().map(|(_, _, entry)| entry).collect())
}
