//! Typed reader for the extracted modifier pool JSON written by `prepare-extracted-mods`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

/// Deserialized modifier pools from `mods.json`.
#[derive(Debug, Default, Deserialize)]
pub(super) struct ModsFile {
    pub(super) pools: BTreeMap<String, BTreeMap<String, ModEntry>>,
}

/// One modifier entry inside a pool of `mods.json`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModEntry {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) affix: String,
    pub(super) lines: Vec<String>,
    pub(super) stat_order: Vec<f64>,
    pub(super) level: i32,
    #[serde(default)]
    pub(super) mod_tags: Vec<String>,
    #[serde(default)]
    pub(super) unscalable: bool,
    pub(super) node_type: Option<i32>,
}

impl ModsFile {
    /// Reads `mods.json` from disk.
    pub(super) fn from_path(path: &Path) -> Result<Self, String> {
        let bytes =
            fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        serde_json::from_slice(&bytes)
            .map_err(|err| format!("invalid mods JSON in {}: {err}", path.display()))
    }

    /// Returns a required pool by name.
    pub(super) fn pool(&self, name: &str) -> Result<&BTreeMap<String, ModEntry>, String> {
        self.pools
            .get(name)
            .ok_or_else(|| format!("mods JSON is missing pool '{name}'"))
    }
}
