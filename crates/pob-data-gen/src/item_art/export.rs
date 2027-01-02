//! Exports the art of base items and unique items from a local game install into
//! `assets/{game}/items/`, with its manifest. It only reads the install.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_game_files::GameFiles;
use serde::Serialize;

use super::files::{file_key, write_art};
use super::manifest::ItemArtManifest;
use super::map_art::MapBackground;
use super::tables::{ArtSources, art_sources};
use crate::assets::export::export_staged;
use crate::assets::game_files::GameInstall;

/// Configuration of the item art export.
#[derive(Debug, Clone)]
pub struct ItemArtConfig {
    /// Target game.
    pub game: Game,
    /// The game install that the art comes from.
    pub install: GameInstall,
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
    /// Number of unique item names with art.
    pub unique_count: usize,
    /// Unique item names with more than one art, one for each base or variant.
    pub multi_art_uniques: Vec<String>,
    /// Number of image files written.
    pub image_count: usize,
    /// Art paths that the tables name but the game files do not hold.
    pub missing: Vec<String>,
    /// Art paths whose bundle is not downloaded on disk (skipped; next sync fills them in).
    pub not_downloaded: Vec<String>,
}

/// Reads the item art of a game install and writes it as lossy `WebP` files with
/// `manifest.json` into a staging folder, then swaps it into `out_dir`.
///
/// # Errors
///
/// Returns an error if the installed client build differs from the pin, or reading the game
/// files, decoding the art, or writing the output fails.
pub fn export_item_art(config: &ItemArtConfig) -> Result<ItemArtSummary, String> {
    let install = config.install.open(config.game)?;
    let sources = art_sources(&install)?;
    let map = MapBackground::load(&install)?;
    export_staged(&config.out_dir, config.game, |staging| {
        write_items(config, &install.files, &sources, &map, staging)
    })
}

fn write_items(
    config: &ItemArtConfig,
    files: &GameFiles,
    sources: &ArtSources,
    map: &MapBackground,
    staging: &Path,
) -> Result<ItemArtSummary, String> {
    let dds_paths: Vec<&str> = sources
        .bases
        .values()
        .chain(sources.uniques.values().flatten())
        .map(String::as_str)
        .collect();
    let written = write_art(files, &dds_paths, map, staging)?;
    // Art paths that differ only in case share the file of the first path.
    let file_of = |art: &String| written.files.get(&file_key(art)).cloned();
    let bases: BTreeMap<String, String> = sources
        .bases
        .iter()
        .filter_map(|(id, art)| Some((id.clone(), file_of(art)?)))
        .collect();
    let cells = sources
        .cells
        .iter()
        .filter(|(id, _)| bases.contains_key(*id))
        .map(|(id, cells)| (id.clone(), *cells))
        .collect();
    let mut uniques = BTreeMap::new();
    for (name, arts) in &sources.uniques {
        let mut unique_files: Vec<String> = Vec::new();
        for file in arts.iter().filter_map(file_of) {
            if !unique_files.contains(&file) {
                unique_files.push(file);
            }
        }
        if !unique_files.is_empty() {
            uniques.insert(name.clone(), unique_files);
        }
    }
    let manifest = ItemArtManifest {
        game: config.game,
        client_build: config.install.client_build,
        bases,
        cells,
        uniques,
    };
    let manifest_path = staging.join("manifest.json");
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| format!("failed to serialize item art manifest: {err}"))?;
    fs::write(&manifest_path, format!("{text}\n"))
        .map_err(|err| format!("failed to write {}: {err}", manifest_path.display()))?;
    Ok(ItemArtSummary {
        game: config.game,
        client_build: config.install.client_build,
        base_count: manifest.bases.len(),
        unique_count: manifest.uniques.len(),
        multi_art_uniques: manifest
            .uniques
            .iter()
            .filter(|(_, files)| files.len() > 1)
            .map(|(name, _)| name.clone())
            .collect(),
        image_count: written.files.len(),
        missing: written.missing,
        not_downloaded: written.not_downloaded,
    })
}
