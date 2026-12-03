//! Golden snapshot and manifest data structures for parity verification.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};

/// Scalar stat value recorded in a golden Lua `PoB` `mainOutput` dump.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StatValue {
    /// Boolean stat flag.
    Bool(bool),
    /// Numeric stat value.
    Number(f64),
    /// Textual stat value.
    Text(String),
}

/// Metadata and calculated scalar outputs captured from Lua `PoB` 1 or `PoB` 2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoldenSnapshot {
    /// Unique build identifier (matches the `.xml` filename stem).
    pub build_id: String,
    /// Target game (`poe1` or `poe2`).
    pub game: Game,
    /// Upstream `PathOfBuilding` or `PathOfBuilding-PoE2` commit SHA used for capture.
    pub upstream_commit: String,
    /// Passive tree version recorded on the build (if present).
    pub tree_version: Option<String>,
    /// Character class name (if present).
    pub class_name: Option<String>,
    /// Ascendancy class name (if present).
    pub ascendancy_name: Option<String>,
    /// Character level (if present).
    pub level: Option<u32>,
    /// Sorted map of scalar `build.calcsTab.mainOutput` entries.
    pub output: BTreeMap<String, StatValue>,
}

impl GoldenSnapshot {
    /// Loads a [`GoldenSnapshot`] from a JSON file on disk.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or fails JSON deserialization.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        serde_json::from_str(&raw)
            .map_err(|err| format!("failed to parse {}: {err}", path.display()))
    }
}
