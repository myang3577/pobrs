//! The options of the configuration tab (`data-src/<game>/config_options/`), from upstream
//! `Modules/ConfigOptions.lua`. Each option keeps the effects of its `apply` function as data:
//! the modifiers that it adds, and for a number the line that gives their value.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::read_json;
use crate::game_data::ConfigSection;

/// The section files in upstream order: one `<position>_<name>.json` file for each section.
fn section_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|err| format!("failed to read {}: {err}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|err| format!("failed to read {}: {err}", dir.display()))?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The sections of the configuration tab, after a check that the app can read them.
pub(super) fn read(game_dir: &Path) -> Result<Vec<Value>, String> {
    let dir = game_dir.join("config_options");
    let sections = section_files(&dir)?
        .iter()
        .map(|path| read_json::<Value>(path))
        .collect::<Result<Vec<_>, _>>()?;
    if sections.is_empty() {
        return Err(format!("{} has no configuration section", dir.display()));
    }
    serde_json::from_value::<Vec<ConfigSection>>(Value::Array(sections.clone()))
        .map_err(|err| format!("invalid configuration options in {}: {err}", dir.display()))?;
    Ok(sections)
}
