//! Builds the committed tree bundles from tagged GGG passive tree exports.

mod graph;
mod poe1;

use std::fs;
use std::path::Path;

use pob_core::Game;

use super::PassiveTreeData;
use crate::assets::manifest::read_json;
use crate::extract::pins::{game_pin, parse_pins};

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
}

fn write_tree(tree: &PassiveTreeData, path: &Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(tree).map_err(|err| err.to_string())?;
    fs::write(path, format!("{text}\n"))
        .map_err(|err| format!("failed to write {}: {err}", path.display()))
}

/// Builds one `PoE` 1 tree from a local copy of a tagged GGG export.
///
/// # Errors
/// Returns an error if the inputs cannot be read, the tree is invalid or it cannot be written.
pub fn export_poe1_tree(
    version: &str,
    pins: &Path,
    data_src: &Path,
    input: &Path,
    output: &Path,
) -> Result<(), String> {
    let pins = parse_pins(&read_text(pins)?)?;
    let pin = game_pin(&pins, Game::Poe1)?;
    let tree = poe1::build(version, &pin.commit, data_src, input)?;
    write_tree(&tree, output)
}
