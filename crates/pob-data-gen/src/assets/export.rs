//! Orchestration and shared filesystem helpers for `PoE 1` and `PoE 2` visual asset export.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Serialize;

use super::export_poe1::export_poe1_assets;
use super::export_poe2::export_poe2_assets;
use super::manifest::GameAssetManifest;

/// Configuration for exporting visual assets and generating `manifest.json`.
#[derive(Debug, Clone)]
pub struct ExportAssetsConfig {
    /// Target game (`poe1` or `poe2`).
    pub game: Game,
    /// Path to upstream `PoB` `src/` directory.
    pub pob_src: PathBuf,
    /// Path to intermediate raw JSON emitted by `tools/data-gen/export_assets.lua`.
    pub raw_json: PathBuf,
    /// Output directory for this game's assets (for example `<out>/assets/poe1`).
    pub out_dir: PathBuf,
}

/// Summary statistics returned after a successful visual asset export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportSummary {
    /// Target game.
    pub game: Game,
    /// Tree version.
    pub tree_version: String,
    /// Number of normalized sprite categories in `tree_sprites`.
    pub tree_sprite_categories: usize,
    /// Total sprite entries across all `tree_sprites` categories.
    pub tree_sprite_count: usize,
    /// Number of standalone `ui_icons` entries.
    pub ui_icon_count: usize,
    /// Number of `ascendancy_portraits` entries.
    pub portrait_count: usize,
    /// Number of `gem_icons` entries.
    pub gem_icon_count: usize,
    /// Number of `gem_backgrounds` entries.
    pub gem_background_count: usize,
}

/// Exports visual assets for `PoE 1` or `PoE 2` and writes `manifest.json` atomically.
///
/// # Errors
///
/// Returns an error if reading the intermediate JSON, decoding or copying assets, or writing
/// `manifest.json` fails.
pub fn export_assets(config: &ExportAssetsConfig) -> Result<ExportSummary, String> {
    fs::create_dir_all(&config.out_dir)
        .map_err(|err| format!("failed to create {}: {err}", config.out_dir.display()))?;
    let raw_text = fs::read_to_string(&config.raw_json)
        .map_err(|err| format!("failed to read {}: {err}", config.raw_json.display()))?;
    let manifest = match config.game {
        Game::Poe1 => export_poe1_assets(&raw_text, &config.pob_src, &config.out_dir)?,
        Game::Poe2 => export_poe2_assets(&raw_text, &config.pob_src, &config.out_dir)?,
    };
    let manifest_path = config.out_dir.join("manifest.json");
    let json_text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| format!("failed to serialize asset manifest: {err}"))?;
    replace_file_atomic(&manifest_path, &format!("{json_text}\n"))?;
    let reloaded = GameAssetManifest::from_path(&manifest_path)?;
    Ok(summarize_manifest(&reloaded))
}

/// Summarizes counts from a [`GameAssetManifest`].
#[must_use]
pub fn summarize_manifest(manifest: &GameAssetManifest) -> ExportSummary {
    let tree_sprite_count: usize = manifest.tree_sprites.values().map(BTreeMap::len).sum();
    ExportSummary {
        game: manifest.game,
        tree_version: manifest.tree_version.clone(),
        tree_sprite_categories: manifest.tree_sprites.len(),
        tree_sprite_count,
        ui_icon_count: manifest.ui_icons.len(),
        portrait_count: manifest.ascendancy_portraits.len(),
        gem_icon_count: manifest.gem_icons.len(),
        gem_background_count: manifest.gem_backgrounds.len(),
    }
}

/// Replaces `path` atomically through a temporary file in the same directory so an existing
/// read-only file owned by another user can still be replaced when the directory is writable.
///
/// # Errors
///
/// Returns an error if `path` has no file name or writing/renaming the temporary file fails.
pub fn replace_file_atomic(path: &Path, text: &str) -> Result<(), String> {
    let base = path
        .file_name()
        .ok_or_else(|| format!("target path {} has no file name", path.display()))?;
    let mut temp_name = base.to_os_string();
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp_path = path.with_file_name(temp_name);
    let outcome = fs::write(&temp_path, text).and_then(|()| fs::rename(&temp_path, path));
    if let Err(err) = outcome {
        let _ = fs::remove_file(&temp_path);
        return Err(format!("failed to write {}: {err}", path.display()));
    }
    Ok(())
}

/// Copies a single file from `src` to `dst`, creating parent directories as needed.
pub(crate) fn copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    fs::copy(src, dst).map_err(|err| {
        format!(
            "failed to copy {} to {}: {err}",
            src.display(),
            dst.display()
        )
    })?;
    Ok(())
}

/// Returns true when `path` has a supported raster image extension.
pub(crate) fn is_image_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp"
    )
}

/// Lists regular files in `dir` in deterministic filename order.
pub(crate) fn sorted_dir_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    let iter =
        fs::read_dir(dir).map_err(|err| format!("failed to read {}: {err}", dir.display()))?;
    for entry in iter {
        let entry =
            entry.map_err(|err| format!("failed to read entry in {}: {err}", dir.display()))?;
        let path = entry.path();
        if path.is_file() {
            entries.push(path);
        }
    }
    entries.sort();
    Ok(entries)
}

/// Lists image files directly inside `dir` as `(path, file_name, stem)` in deterministic order.
pub(crate) fn sorted_dir_images(dir: &Path) -> Result<Vec<(PathBuf, String, String)>, String> {
    let mut images = Vec::new();
    for path in sorted_dir_files(dir)? {
        if !is_image_file(&path) {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        images.push((path.clone(), file_name.to_owned(), stem.to_owned()));
    }
    Ok(images)
}

/// Copies all image files directly inside `src_dir` into `dst_dir`, inserting `key -> rel_path`.
pub(crate) fn copy_dir_images(
    src_dir: &Path,
    dst_dir: &Path,
    rel_prefix: &str,
    key_prefix: Option<&str>,
    lowercase_key: bool,
    target: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    for (src, file_name, stem) in sorted_dir_images(src_dir)? {
        copy_file(&src, &dst_dir.join(&file_name))?;
        let stem_key = if lowercase_key {
            stem.to_ascii_lowercase()
        } else {
            stem
        };
        let key = match key_prefix {
            Some(prefix) => format!("{prefix}/{stem_key}"),
            None => stem_key,
        };
        target.insert(key, format!("{rel_prefix}/{file_name}"));
    }
    Ok(())
}
