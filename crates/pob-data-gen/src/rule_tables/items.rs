//! The small item maps: `PoE` 1 Crucible unique lists, vestigial modifiers, rare-like unique bases,
//! and drop-only modifiers, and the `PoE` 2 renamed bases.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::mod_pools::ModPools;
use super::rare_like::unique_valid_bases;
use super::read_toml;
use crate::assets::export::replace_file_atomic;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CrucibleUniques {
    caster_uniques: Vec<String>,
    minion_uniques: Vec<String>,
}

/// A vestigial modifier in the order of fields of the bundle.
#[derive(Serialize)]
struct VestigialMod<'a> {
    id: &'a str,
    unique_title: &'a str,
    group: &'a str,
    lines: &'a [String],
    mod_tags: &'a [String],
}

/// The vestigial modifiers: the Divergent modifiers of `ModItemExclusive` with the first unique
/// of `vestigial.toml` that has each.
fn vestigial_mods(dir: &Path, mods: &ModPools) -> Result<Value, String> {
    let titles: BTreeMap<String, Vec<String>> = read_toml(&dir.join("vestigial.toml"))?;
    let exclusive = mods.pool("ModItemExclusive")?;
    let mut list = Vec::new();
    for (id, titles) in &titles {
        let Some(title) = titles.first().filter(|title| !title.is_empty()) else {
            continue;
        };
        let Some(entry) = exclusive.get(id).filter(|_| id.starts_with("Divergent")) else {
            continue;
        };
        if !entry.lines.is_empty() {
            list.push(VestigialMod {
                id,
                unique_title: title,
                group: &entry.group,
                lines: &entry.lines,
                mod_tags: &entry.mod_tags,
            });
        }
    }
    if list.is_empty() {
        return Err("no vestigial modifier matches the extracted modifiers".to_owned());
    }
    serde_json::to_value(list).map_err(|err| format!("failed to encode vestigial mods: {err}"))
}

/// Writes the `PoE` 1 item maps into `bundle`. The rare-like unique bases read the bases of the
/// bundle.
pub(super) fn merge_poe1(
    dir: &Path,
    mods_path: &Path,
    bundle: &mut Map<String, Value>,
) -> Result<(), String> {
    let mods = ModPools::read(mods_path)?;
    let valid_bases = unique_valid_bases(dir, bundle, &mods)?;
    bundle.insert("unique_valid_bases".to_owned(), valid_bases);
    bundle.insert("vestigial_mods".to_owned(), vestigial_mods(dir, &mods)?);
    let crucible = bundle
        .entry("crucible")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("game data field 'crucible' is not a JSON object")?;
    merge_crucible_uniques(dir, crucible)
}

/// Writes the uniques of `crucible.toml` into the `crucible` object of the bundle.
pub(super) fn merge_crucible_uniques(
    dir: &Path,
    crucible: &mut Map<String, Value>,
) -> Result<(), String> {
    let uniques: CrucibleUniques = read_toml(&dir.join("crucible.toml"))?;
    crucible.insert("caster_uniques".to_owned(), json!(uniques.caster_uniques));
    crucible.insert("minion_uniques".to_owned(), json!(uniques.minion_uniques));
    Ok(())
}

/// The `PoE` 2 bases that 1.0 renamed, by their old name.
pub(super) fn renamed_bases(dir: &Path) -> Result<Value, String> {
    let renamed: BTreeMap<String, String> = read_toml(&dir.join("renamed_bases.toml"))?;
    Ok(json!(renamed))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DropOnly {
    pub(crate) delve: BTreeMap<String, Vec<String>>,
    pub(crate) incursion: BTreeMap<String, Vec<String>>,
}

/// Reads `data-src/poe1/drop_only.toml`.
pub(crate) fn read_drop_only(dir: &Path) -> Result<DropOnly, String> {
    read_toml(&dir.join("drop_only.toml"))
}

/// Writes the `PoE` 1 drop-only modifiers of `dir` for the Lua export of the item affixes, in the
/// shape of upstream `Data/DelveDropOnly.lua` and `Data/IncursionDropOnly.lua`.
pub(super) fn prepare_drop_only(dir: &Path, out: &Path) -> Result<Value, String> {
    let source = read_drop_only(dir)?;
    let table = |mods: &BTreeMap<String, Vec<String>>| -> Value {
        mods.iter()
            .map(|(id, categories)| (id.clone(), json!({ "categories": categories })))
            .collect::<Map<_, _>>()
            .into()
    };
    let text = json!({ "delve": table(&source.delve), "incursion": table(&source.incursion) });
    replace_file_atomic(out, &text.to_string())?;
    Ok(json!({ "delve": source.delve.len(), "incursion": source.incursion.len() }))
}
