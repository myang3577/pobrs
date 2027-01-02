//! The modifiers that an essence or a `PoE` 2 Liquid Emotion guarantees.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::DatRow;

use super::super::ModText;
use super::lines;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::mods::pools::{poe2_radius_jewel_extra, read_poe2_node_type};
use crate::extract::small::essence::poe1_essence_mods;
use crate::extract::small::liquid_emotions::extract_liquid_emotions_from_files;
use crate::extract::tables::{base_id_and_name, col_key, col_str, index_by_str};
use crate::reference::ReferenceTable;

const MODIFIER: &str = "Modifier";

/// The table of each item that guarantees a modifier, by base item ID.
pub(super) fn tables(
    install: &OpenInstall,
    mods: &ModText,
) -> Result<BTreeMap<String, ReferenceTable>, String> {
    let mut tables = match install.game {
        Game::Poe1 => poe1_essences(install, mods)?,
        Game::Poe2 => poe2_essences(install, mods)?,
    };
    if install.game == Game::Poe2 {
        tables.extend(liquid_emotions(install, mods)?);
    }
    tables.retain(|_, table| !table.rows.is_empty());
    Ok(tables)
}

fn table(columns: &[&str], rows: Vec<Vec<String>>) -> ReferenceTable {
    ReferenceTable {
        title: "Guaranteed modifiers".to_owned(),
        columns: columns.iter().map(|&column| column.to_owned()).collect(),
        rows,
    }
}

/// Item types that get the same modifier share a row.
fn poe1_essences(
    install: &OpenInstall,
    mods: &ModText,
) -> Result<BTreeMap<String, ReferenceTable>, String> {
    let rows = index_by_str(mods.mods(), "Id")?;
    let bases = read_table(install, "BaseItemTypes")?;
    let mut tables = BTreeMap::new();
    for essence in read_table(install, "Essences")?.rows() {
        let Some((id, _)) = base_id_and_name(essence, &bases)? else {
            continue;
        };
        let mut types: Vec<(String, Vec<String>)> = Vec::new();
        for (item_type, mod_id) in poe1_essence_mods(essence, mods.mods())? {
            let text = describe(install.game, mods, &rows, &mod_id)?;
            match types.iter_mut().find(|(known, _)| *known == text) {
                Some((_, types)) => types.push(item_type),
                None => types.push((text, vec![item_type])),
            }
        }
        let rows = types
            .into_iter()
            .map(|(text, types)| vec![types.join(", "), text]);
        let _ = tables.insert(id, table(&["Item", MODIFIER], rows.collect()));
    }
    Ok(tables)
}

fn poe2_essences(
    install: &OpenInstall,
    mods: &ModText,
) -> Result<BTreeMap<String, ReferenceTable>, String> {
    let essences = read_table(install, "Essences")?;
    let bases = read_table(install, "BaseItemTypes")?;
    let targets = read_table(install, "EssenceTargetItemCategories")?;
    let mut tables: BTreeMap<String, ReferenceTable> = BTreeMap::new();
    for row in read_table(install, "EssenceMods")?.rows() {
        let essence = col_key(row, "Essence")?.and_then(|key| essences.row(key));
        let target = col_key(row, "TargetItemCategory")?.and_then(|key| targets.row(key));
        let (Some(essence), Some(target)) = (essence, target) else {
            continue;
        };
        let Some((id, _)) = base_id_and_name(essence, &bases)? else {
            continue;
        };
        let Some(text) = poe2_effect(row, mods)? else {
            continue;
        };
        let target = lines(&col_str(target, "Text")?).join(" ");
        tables
            .entry(id)
            .or_insert_with(|| table(&["Item", MODIFIER], Vec::new()))
            .rows
            .push(vec![target, text]);
    }
    Ok(tables)
}

/// The text of the game, or the modifier when the game has no text for it.
fn poe2_effect(row: DatRow<'_>, mods: &ModText) -> Result<Option<String>, String> {
    let text = lines(&col_str(row, "Text")?).join("\n");
    if !text.is_empty() {
        return Ok(Some(text));
    }
    let key = col_key(row, "Mod1")?.or(col_key(row, "Mod2")?);
    key.map(|key| describe_row(Game::Poe2, mods, key))
        .transpose()
}

fn liquid_emotions(
    install: &OpenInstall,
    mods: &ModText,
) -> Result<BTreeMap<String, ReferenceTable>, String> {
    let rows = index_by_str(mods.mods(), "Id")?;
    let emotions = extract_liquid_emotions_from_files(&install.files, &install.schema)?;
    let mut tables = BTreeMap::new();
    for (id, emotion) in emotions {
        let mut cells = Vec::new();
        for (jewel, affixes) in emotion.mods {
            let jewel = if emotion.radius_jewel {
                format!("Time-Lost {jewel}")
            } else {
                jewel
            };
            for (affix, mod_id) in affixes {
                let text = describe(install.game, mods, &rows, &mod_id)?;
                cells.push(vec![jewel.clone(), affix, text]);
            }
        }
        let _ = tables.insert(id, table(&["Jewel", "Affix", MODIFIER], cells));
    }
    Ok(tables)
}

fn describe(
    game: Game,
    mods: &ModText,
    rows: &HashMap<String, usize>,
    mod_id: &str,
) -> Result<String, String> {
    let row = rows
        .get(mod_id)
        .ok_or_else(|| format!("no modifier {mod_id}"))?;
    describe_row(game, mods, *row)
}

/// The lines of the modifier. One of a Time-Lost Jewel names the passive skills that get it.
fn describe_row(game: Game, mods: &ModText, index: usize) -> Result<String, String> {
    let row = mods.mods().row(index);
    let row = row.ok_or_else(|| format!("no Mods row {index}"))?;
    let radius = poe2_radius_jewel_extra(read_poe2_node_type(game, row)?);
    let prefix = radius.map_or("", |(_, prefix)| prefix);
    let described = mods.describe(game, index)?.lines;
    let described = lines(&described.join("\n")).into_iter();
    let described: Vec<_> = described.map(|line| format!("{prefix}{line}")).collect();
    Ok(described.join("\n"))
}
