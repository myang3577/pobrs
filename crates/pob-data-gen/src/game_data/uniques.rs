//! Unique item texts of a game data bundle (`Data/Uniques/*.lua` upstream).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::BaseItemDef;

/// A unique item as normalized `PoB` item text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniqueItemDef {
    /// Unique name, for example `Headhunter`.
    pub name: String,
    /// Base item name, for example `Leather Belt`.
    pub base_name: String,
    /// Item class of the base, for example `Belt`.
    pub item_type: String,
    /// Item text that starts with `Rarity: UNIQUE`, ready to parse.
    pub raw: String,
}

/// Returns the texts of all `[[...]]` long strings of a Lua file.
fn long_strings(lua: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut rest = lua;
    while let Some(start) = rest.find("[[") {
        let body = &rest[start + 2..];
        let Some(end) = body.find("]]") else { break };
        blocks.push(&body[..end]);
        rest = &body[end + 2..];
    }
    blocks
}

/// Builds a unique from one block. Returns `None` for a block without a name and a base line, and
/// for a block whose base is not in `base_types`. Upstream drops such uniques (`Main.lua`).
fn unique_from_block(block: &str, base_types: &HashMap<&str, &str>) -> Option<UniqueItemDef> {
    let lines: Vec<&str> = block
        .lines()
        .map(str::trim_end)
        .skip_while(|line| line.trim().is_empty())
        .collect();
    let name = lines.first()?.trim();
    let base_name = lines.get(1)?.trim();
    let item_type = base_types.get(base_name).copied()?;
    let mut raw = String::from("Rarity: UNIQUE");
    for line in &lines {
        raw.push('\n');
        raw.push_str(line);
    }
    Some(UniqueItemDef {
        name: name.to_owned(),
        base_name: base_name.to_owned(),
        item_type: item_type.to_owned(),
        raw: raw.trim_end().to_owned(),
    })
}

/// Parses the unique item texts of one Lua file. Blocks whose base is not in `bases` are skipped.
#[must_use]
pub fn parse_uniques_lua(lua: &str, bases: &[BaseItemDef]) -> Vec<UniqueItemDef> {
    let base_types: HashMap<&str, &str> = bases
        .iter()
        .map(|base| (base.name.as_str(), base.item_type.as_str()))
        .collect();
    long_strings(lua)
        .into_iter()
        .filter_map(|block| unique_from_block(block, &base_types))
        .collect()
}

/// Parses all `*.lua` files of an upstream `Data/Uniques` directory, in file name order, and then
/// `Special/race.lua` when present.
///
/// Other files of `Special` are not read. `Generated.lua` and `New.lua` build uniques in code.
///
/// # Errors
///
/// Returns a message if the directory or a file in it cannot be read.
pub fn parse_uniques_dir(dir: &Path, bases: &[BaseItemDef]) -> Result<Vec<UniqueItemDef>, String> {
    let entries =
        fs::read_dir(dir).map_err(|err| format!("failed to read {}: {err}", dir.display()))?;
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "lua"))
        .collect();
    files.sort();
    let mut uniques = Vec::new();
    for path in files {
        let lua = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        uniques.extend(parse_uniques_lua(&lua, bases));
    }
    let race = dir.join("Special").join("race.lua");
    if race.is_file() {
        let lua = fs::read_to_string(&race)
            .map_err(|err| format!("failed to read {}: {err}", race.display()))?;
        uniques.extend(parse_uniques_lua(&lua, bases));
    }
    Ok(uniques)
}
