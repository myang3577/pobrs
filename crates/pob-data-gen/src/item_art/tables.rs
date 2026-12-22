//! Finds the art of each base item and unique item in the game tables.

use std::collections::BTreeMap;

use pob_game_files::{DatRow, DatTable, Value};

use super::manifest::ItemCells;
use crate::assets::game_files::{OpenInstall, key, read_table, text};
use crate::extract::tables::col_int;

/// The `DDS` art path of each item, as `ItemVisualIdentity.DDSFile` names it (for example
/// `Art/2DItems/Rings/Basetypes/IronRing.dds`).
pub(super) struct ArtSources {
    /// Base item metadata path to its art.
    pub(super) bases: BTreeMap<String, String>,
    /// Base item metadata path to its inventory size, for each base of `bases`.
    pub(super) cells: BTreeMap<String, ItemCells>,
    /// Unique item name to each distinct art of its stash rows, in stash order. Some uniques
    /// have one row for each base or variant (for example Grand Spectrum).
    pub(super) uniques: BTreeMap<String, Vec<String>>,
}

/// Reads the base items through `ItemVisualIdentity`, and the uniques through
/// `UniqueStashLayout` and `Words`.
pub(super) fn art_sources(install: &OpenInstall) -> Result<ArtSources, String> {
    let table = |name: &str| read_table(install, name);
    let visuals = table("ItemVisualIdentity")?;
    let mut bases = BTreeMap::new();
    let mut cells = BTreeMap::new();
    for row in table("BaseItemTypes")?.rows() {
        let name = text(row, "Name")?;
        let art = art_of(row, "ItemVisualIdentityKey", &visuals)?;
        if let (false, Some(art)) = (name.is_empty(), art) {
            let id = text(row, "Id")?;
            cells.insert(id.clone(), item_cells(row)?);
            bases.insert(id, art);
        }
    }
    let words = table("Words")?;
    let mut uniques: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in table("UniqueStashLayout")?.rows() {
        if row.get("IsAlternateArt").map_err(|err| err.to_string())? == Value::Bool(true) {
            continue;
        }
        let name = match key(row, "WordsKey")?.and_then(|key| words.row(key)) {
            Some(word) => text(word, "Text")?,
            None => continue,
        };
        if let (false, Some(art)) = (
            name.is_empty(),
            art_of(row, "ItemVisualIdentity", &visuals)?,
        ) {
            let arts = uniques.entry(name).or_default();
            if !arts.contains(&art) {
                arts.push(art);
            }
        }
    }
    Ok(ArtSources {
        bases,
        cells,
        uniques,
    })
}

fn item_cells(row: DatRow<'_>) -> Result<ItemCells, String> {
    let cells = |column: &str| {
        let value = col_int(row, column)?;
        u8::try_from(value).map_err(|_| format!("{column} {value} is not a cell count"))
    };
    Ok(ItemCells {
        width: cells("Width")?,
        height: cells("Height")?,
    })
}

/// The `DDSFile` of the `ItemVisualIdentity` row that `column` refers to, or `None` if the row
/// has no art.
fn art_of(row: DatRow<'_>, column: &str, visuals: &DatTable) -> Result<Option<String>, String> {
    let Some(visual) = key(row, column)?.and_then(|key| visuals.row(key)) else {
        return Ok(None);
    };
    let art = text(visual, "DDSFile")?;
    Ok((!art.is_empty()).then_some(art))
}
