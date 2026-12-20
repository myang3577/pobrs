//! The modifier pools that `prepare-extracted-mods` extracts from the game files, in the shape of
//! the upstream `Data/Mod*.lua` files.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use super::read_json;

/// The fields of an extracted modifier that the rule tables read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PoolMod {
    pub(super) lines: Vec<String>,
    pub(super) group: String,
    pub(super) mod_tags: Vec<String>,
    pub(super) weight_key: Vec<String>,
}

#[derive(Deserialize)]
struct ExtractedMods {
    pools: BTreeMap<String, BTreeMap<String, PoolMod>>,
}

/// Modifier pools by upstream file name, such as `ModItemExclusive`.
pub(super) struct ModPools(BTreeMap<String, BTreeMap<String, PoolMod>>);

impl ModPools {
    pub(super) fn read(path: &Path) -> Result<Self, String> {
        read_json::<ExtractedMods>(path).map(|mods| Self(mods.pools))
    }

    pub(super) fn pool(&self, name: &str) -> Result<&BTreeMap<String, PoolMod>, String> {
        self.0
            .get(name)
            .ok_or_else(|| format!("the extracted modifiers have no pool {name}"))
    }
}
