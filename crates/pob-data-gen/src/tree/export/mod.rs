//! Builds the committed tree bundles from tagged GGG passive tree exports.

mod atlas;
mod cli;
mod graph;
mod poe1;
pub(crate) mod poe2;
mod poe2_atlas;
mod source;

use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use serde_json::value::RawValue;

pub use self::cli::dispatch_tree_export_cli;
pub(crate) use self::poe2_atlas::build as build_poe2_atlas_tree;
use super::atlas::AtlasVariant;
use crate::assets::{game_files::GameInstall, manifest::read_json};
use crate::extract::pins::{Pin, parse_pins};

fn load_game_pin(pins: &Path, game: Game) -> Result<Pin, String> {
    let mut all = parse_pins(&read_text(pins)?)?;
    all.remove(game.as_str())
        .ok_or_else(|| format!("missing [{game}] section in {}", pins.display()))
}

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
}

// Coordinates must round trip through the 17 significant digits of the historical exporter.
fn coordinate<'de, D: Deserializer<'de>>(input: D) -> Result<f64, D::Error> {
    let number = Box::<RawValue>::deserialize(input)?;
    let coordinate = number.get().parse::<f64>().map_err(D::Error::custom)?;
    if coordinate.is_finite() {
        Ok(coordinate)
    } else {
        Err(D::Error::custom("passive tree coordinate must be finite"))
    }
}

fn write_json<T: Serialize>(value: &T, path: &Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|err| err.to_string())?;
    fs::write(path, format!("{text}\n"))
        .map_err(|err| format!("failed to write {}: {err}", path.display()))
}

/// Builds a `PoE 1` passive tree bundle from a local copy of a tagged GGG export.
///
/// # Errors
/// Returns an error if the inputs cannot be read, the tree is invalid, or it cannot be written.
pub fn export_poe1_tree(
    version: &str,
    pins: &Path,
    data_src: &Path,
    input: &Path,
    output: &Path,
) -> Result<(), String> {
    let pin = load_game_pin(pins, Game::Poe1)?;
    let tree = poe1::build(version, &pin.commit, data_src, input)?;
    write_json(&tree, output)
}

/// Builds a `PoE 2` passive tree bundle directly from the pinned local game install.
///
/// # Errors
/// Returns an error if the install does not match the pinned build, any required game file fails
/// to parse, the tree is invalid, or the output cannot be written.
pub fn export_poe2_tree(
    version: &str,
    pins: &Path,
    install: &Path,
    output: &Path,
) -> Result<(), String> {
    let pin = load_game_pin(pins, Game::Poe2)?;
    let build = pin
        .client_build
        .ok_or("PoE 2 tree export requires a client_build pin")?;
    let tree = poe2::build(
        version,
        &pin.commit,
        &GameInstall::vendored(install.to_owned(), build),
    )?;
    write_json(&tree, output)
}

/// Builds a `PoE 2` passive tree from a game install (used by data parity).
///
/// # Errors
/// Returns an error if the install or any required game file fails to parse.
pub(crate) fn extract_poe2_tree(
    version: &str,
    commit: &str,
    install: &GameInstall,
) -> Result<super::PassiveTreeData, String> {
    poe2::build(version, commit, install)
}

/// Builds one `PoE 1` Atlas tree bundle from a local copy of a tagged GGG `atlastree-export`.
///
/// # Errors
///
/// Returns an error if the pins lack the Atlas tree version, the inputs cannot be read, the tree
/// is invalid, or the output cannot be written.
pub fn export_poe1_atlas_tree(
    version: &str,
    variant: AtlasVariant,
    pins: &Path,
    input: &Path,
    output: &Path,
) -> Result<(), String> {
    let pin = load_game_pin(pins, Game::Poe1)?;
    let tag = pin
        .atlas_tree_tags()?
        .into_iter()
        .find_map(|(pinned_version, tag)| (pinned_version == version).then_some(tag))
        .ok_or_else(|| {
            format!("atlas tree version '{version}' is not pinned in [poe1].atlas_trees")
        })?;
    let atlas = atlas::build(version, variant, &tag, input)?;
    write_json(&atlas, output)
}

/// Builds the `PoE 2` Atlas tree bundle from the local game client at the pinned
/// `client_build`. The client holds only its own Atlas tree, so `version` must be the newest
/// version of `[poe2].atlas_trees`.
///
/// # Errors
///
/// Returns an error if the version is not the newest pinned version, the installed client differs
/// from the pin, the game files do not read, the tree is invalid, or the output cannot be written.
pub fn export_poe2_atlas_tree(
    version: &str,
    pins: &Path,
    install: &Path,
    output: &Path,
) -> Result<(), String> {
    let pin = load_game_pin(pins, Game::Poe2)?;
    if pin.atlas_tree_versions()?.last().map(String::as_str) != Some(version) {
        return Err(format!(
            "atlas tree version '{version}' is not the newest version of [poe2].atlas_trees"
        ));
    }
    let build = pin
        .client_build
        .ok_or("PoE 2 atlas tree export requires a client_build pin")?;
    let install = GameInstall::vendored(install.to_owned(), build).open(Game::Poe2)?;
    let atlas = poe2_atlas::build(version, &build.to_string(), &install)?;
    write_json(&atlas, output)
}
