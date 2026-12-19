//! Exports the art of base items and unique items from a local game install into
//! `assets/{game}/items/`, with its manifest. It only reads the install.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema, client_build};
use serde::Serialize;

use super::files::{art_file, file_key, write_art};
use super::manifest::ItemArtManifest;
use super::tables::{ArtSources, art_sources};
use crate::assets::export::export_staged;

/// Configuration of the item art export.
#[derive(Debug, Clone)]
pub struct ItemArtConfig {
    /// Target game.
    pub game: Game,
    /// The `Content.ggpk` pack of the game, or the Steam folder that holds `Bundles2`.
    pub install: PathBuf,
    /// Upstream `src/Export/spec.lua` at the pinned commit: the layouts of the game tables.
    pub spec: PathBuf,
    /// The pinned client build. The export fails if the installed client differs.
    pub client_build: u32,
    /// Output folder (for example `data/assets/poe2/items`).
    pub out_dir: PathBuf,
}

/// Summary of an item art export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemArtSummary {
    /// Target game.
    pub game: Game,
    /// The build number of the game client.
    pub client_build: u32,
    /// Number of base items with art.
    pub base_count: usize,
    /// Number of unique items with art.
    pub unique_count: usize,
    /// Number of image files written.
    pub image_count: usize,
    /// Art paths that the tables name but the game files do not hold.
    pub missing: Vec<String>,
}

/// Reads the item art of a game install and writes it as lossy `WebP` files with
/// `manifest.json` into a staging folder, then swaps it into `out_dir`.
///
/// # Errors
///
/// Returns an error if the installed client build differs from the pin, or reading the game
/// files, decoding the art, or writing the output fails.
pub fn export_item_art(config: &ItemArtConfig) -> Result<ItemArtSummary, String> {
    let installed = client_build(&config.install).map_err(|err| err.to_string())?;
    if installed != config.client_build {
        return Err(format!(
            "the installed {} client is build {installed}, but docs/upstream-pins.toml pins \
             client_build {}. Update the client, or update the pin with the upstream sync",
            config.game, config.client_build
        ));
    }
    let files = GameFiles::open(&config.install)
        .map_err(|err| format!("failed to open {}: {err}", config.install.display()))?;
    let spec = fs::read_to_string(&config.spec)
        .map_err(|err| format!("failed to read {}: {err}", config.spec.display()))?;
    let schema = SpecSchema::parse(&spec)
        .map_err(|err| format!("failed to parse {}: {err}", config.spec.display()))?;
    let sources = art_sources(&files, &schema, config.game)?;
    export_staged(&config.out_dir, config.game, |staging| {
        write_items(config, &files, &sources, staging)
    })
}

fn write_items(
    config: &ItemArtConfig,
    files: &GameFiles,
    sources: &ArtSources,
    staging: &Path,
) -> Result<ItemArtSummary, String> {
    let dds_paths: Vec<&str> = sources
        .bases
        .values()
        .chain(sources.uniques.values())
        .map(String::as_str)
        .collect();
    let missing = write_art(files, &dds_paths, staging)?;
    let missing_files: BTreeSet<String> = missing.iter().map(|art| file_key(art)).collect();
    let to_files = |items: &BTreeMap<String, String>| {
        items
            .iter()
            .filter(|(_, art)| !missing_files.contains(&file_key(art)))
            .map(|(key, art)| (key.clone(), art_file(art)))
            .collect()
    };
    let manifest = ItemArtManifest {
        game: config.game,
        client_build: config.client_build,
        bases: to_files(&sources.bases),
        uniques: to_files(&sources.uniques),
    };
    let manifest_path = staging.join("manifest.json");
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| format!("failed to serialize item art manifest: {err}"))?;
    fs::write(&manifest_path, format!("{text}\n"))
        .map_err(|err| format!("failed to write {}: {err}", manifest_path.display()))?;
    let image_count = manifest
        .bases
        .values()
        .chain(manifest.uniques.values())
        .map(|file| file.to_ascii_lowercase())
        .collect::<BTreeSet<_>>()
        .len();
    Ok(ItemArtSummary {
        game: config.game,
        client_build: config.client_build,
        base_count: manifest.bases.len(),
        unique_count: manifest.uniques.len(),
        image_count,
        missing,
    })
}
