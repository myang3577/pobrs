//! Finds the art of each base item and unique item in the game tables.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema, Value};

/// The `DDS` art path of each item, as `ItemVisualIdentity.DDSFile` names it (for example
/// `Art/2DItems/Rings/Basetypes/IronRing.dds`).
pub(super) struct ArtSources {
    /// Base item metadata path to its art.
    pub(super) bases: BTreeMap<String, String>,
    /// Unique item name to each distinct art of its stash rows, in stash order. Some uniques
    /// have one row for each base or variant (for example Grand Spectrum).
    pub(super) uniques: BTreeMap<String, Vec<String>>,
}

/// The folder of the game tables: upstream `GGPKData.lua` reads `PoE 1` tables from `Data/` and
/// `PoE 2` tables from `Data/Balance/`.
const fn table_folder(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Data",
        Game::Poe2 => "Data/Balance",
    }
}

/// Reads the base items through `ItemVisualIdentity`, and the uniques through
/// `UniqueStashLayout` and `Words`.
pub(super) fn art_sources(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
) -> Result<ArtSources, String> {
    let table = |name: &str| read_table(files, schema, game, name);
    let visuals = table("ItemVisualIdentity")?;
    let mut bases = BTreeMap::new();
    for row in table("BaseItemTypes")?.rows() {
        let name = text(row, "Name")?;
        let art = art_of(row, "ItemVisualIdentityKey", &visuals)?;
        if let (false, Some(art)) = (name.is_empty(), art) {
            bases.insert(text(row, "Id")?, art);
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
    Ok(ArtSources { bases, uniques })
}

fn read_table(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    name: &str,
) -> Result<DatTable, String> {
    let path = format!("{}/{name}.datc64", table_folder(game));
    let data = files
        .read(&path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    let columns = schema.columns(name).map_err(|err| err.to_string())?;
    DatTable::parse(data, columns).map_err(|err| format!("failed to parse {path}: {err}"))
}

fn text(row: DatRow<'_>, column: &str) -> Result<String, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::String(text) => Ok(text),
        other => Err(format!("column {column} holds {other:?}, not a string")),
    }
}

fn key(row: DatRow<'_>, column: &str) -> Result<Option<usize>, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Key(key) => Ok(key),
        other => Err(format!("column {column} holds {other:?}, not a key")),
    }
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
