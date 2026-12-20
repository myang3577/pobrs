//! Orchestration and shared filesystem helpers for `PoE 1` and `PoE 2` visual asset export.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pob_core::Game;
use serde::Serialize;

use super::manifest::GameAssetManifest;
use super::poe1::export_poe1_assets;
use super::poe2::export_poe2_assets;
use super::shared_files::share_identical_tree_files;
use crate::assets::game_files::{GameInstall, OpenInstall};
use crate::item_art::ITEM_ART_DIR;

/// Makes staging and backup directory names unique across concurrent exports in one process.
static SIBLING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// FNV-1a 64-bit offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a 64-bit prime.
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// Configuration for exporting visual assets and generating `manifest.json`.
#[derive(Debug, Clone)]
pub struct ExportAssetsConfig {
    /// Target game (`poe1` or `poe2`).
    pub game: Game,
    /// Path to upstream `PoB` `src/` directory.
    pub pob_src: PathBuf,
    /// Path to intermediate raw JSON emitted by `tools/data-gen/export_assets.lua`.
    pub raw_json: PathBuf,
    /// The game install that the `PoE 2` gem, monster category, and UI art comes from. `PoE 1`
    /// takes all of its UI art from upstream, so it has none.
    pub install: Option<GameInstall>,
    /// The GGG passive tree export (`data.json` and `assets/`) of each tree version that takes its
    /// art from one, keyed by version: `grindinggear/skilltree-export` for `PoE 1` and
    /// `grindinggear/poe2-skilltree-export` for `PoE 2`.
    pub tree_art: BTreeMap<String, PathBuf>,
    /// Output directory for this game's assets (for example `<out>/assets/poe1`).
    pub out_dir: PathBuf,
}

/// Summary statistics returned after a successful visual asset export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportSummary {
    /// Target game.
    pub game: Game,
    /// The exported tree versions.
    pub tree_versions: Vec<String>,
    /// Total sprite entries across all categories of all tree versions.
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

/// Exports visual assets for `PoE 1` or `PoE 2` into a sibling staging directory, then swaps it
/// into `out_dir` after `manifest.json` is written and reloads cleanly.
///
/// The swap replaces the whole directory, so files from an earlier export (stale multi-page
/// sheets or renamed upstream images) never remain next to the new manifest.
///
/// # Errors
///
/// Returns an error if reading the intermediate JSON, decoding or copying assets, writing
/// `manifest.json`, or swapping the staging directory into `out_dir` fails.
pub fn export_assets(config: &ExportAssetsConfig) -> Result<ExportSummary, String> {
    let raw_text = fs::read_to_string(&config.raw_json)
        .map_err(|err| format!("failed to read {}: {err}", config.raw_json.display()))?;
    let install = match (config.game, &config.install) {
        (Game::Poe1, None) => None,
        (Game::Poe2, Some(install)) => Some(install.open(Game::Poe2)?),
        (Game::Poe1, Some(_)) => return Err("the PoE 1 asset export reads no game install".into()),
        (Game::Poe2, None) => return Err("the PoE 2 asset export needs the game install".into()),
    };
    export_staged(&config.out_dir, config.game, |staging| {
        let summary = export_into(config, &raw_text, install.as_ref(), staging)?;
        keep_item_art(&config.out_dir, staging)?;
        Ok(summary)
    })
}

/// Runs `write` on a new staging directory next to `out_dir`, then swaps it into `out_dir`.
/// Removes the staging directory if a step fails.
///
/// # Errors
///
/// Returns the error of `write`, or an error if creating or swapping the directory fails.
pub(crate) fn export_staged<T>(
    out_dir: &Path,
    game: Game,
    write: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let staging = sibling_dir(out_dir, game, "tmp")?;
    remove_dir_if_present(&staging)?;
    fs::create_dir_all(&staging)
        .map_err(|err| format!("failed to create {}: {err}", staging.display()))?;
    let outcome =
        write(&staging).and_then(|value| swap_into_place(&staging, out_dir, game).map(|()| value));
    if outcome.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    outcome
}

/// Copies the item art folder of the previous export into `staging`. `export-item-art` writes it
/// from the game files, and the swap of the other assets would remove it.
fn keep_item_art(out_dir: &Path, staging: &Path) -> Result<(), String> {
    let items = out_dir.join(ITEM_ART_DIR);
    if !items.is_dir() {
        return Ok(());
    }
    for (rel_name, path) in sorted_tree_files(&items)? {
        copy_file(&path, &staging.join(ITEM_ART_DIR).join(rel_name))?;
    }
    Ok(())
}

fn export_into(
    config: &ExportAssetsConfig,
    raw_text: &str,
    install: Option<&OpenInstall>,
    staging: &Path,
) -> Result<ExportSummary, String> {
    let mut manifest = match install {
        None => export_poe1_assets(raw_text, &config.pob_src, &config.tree_art, staging)?,
        Some(install) => export_poe2_assets(
            raw_text,
            &config.pob_src,
            install,
            &config.tree_art,
            staging,
        )?,
    };
    share_identical_tree_files(&mut manifest.trees, staging)?;
    let unhashed = serde_json::to_vec(&manifest)
        .map_err(|err| format!("failed to serialize asset manifest: {err}"))?;
    manifest.export_hash = Some(export_hash(&unhashed, staging)?);
    let manifest_path = staging.join("manifest.json");
    let json_text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| format!("failed to serialize asset manifest: {err}"))?;
    fs::write(&manifest_path, format!("{json_text}\n"))
        .map_err(|err| format!("failed to write {}: {err}", manifest_path.display()))?;
    let reloaded = GameAssetManifest::from_path(&manifest_path)?;
    Ok(summarize_manifest(&reloaded))
}

/// Returns `<parent of out_dir>/.assets-<out_dir name>-<game>-<label>-<pid>-<sequence>`.
fn sibling_dir(out_dir: &Path, game: Game, label: &str) -> Result<PathBuf, String> {
    let parent = out_dir
        .parent()
        .ok_or_else(|| format!("output directory {} has no parent", out_dir.display()))?;
    let name = out_dir
        .file_name()
        .map_or_default(|name| name.to_string_lossy());
    let sequence = SIBLING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    Ok(parent.join(format!(
        ".assets-{name}-{game}-{label}-{}-{sequence}",
        std::process::id()
    )))
}

/// Folds `bytes` into an FNV-1a 64-bit hash state.
fn fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Hashes the manifest JSON and the relative path and bytes of every exported file into 16 hex
/// characters, so asset caches can tell apart two exports of the same upstream commit.
fn export_hash(manifest_json: &[u8], staging: &Path) -> Result<String, String> {
    let mut hash = fnv1a(FNV_OFFSET, manifest_json);
    hash = fnv1a(hash, &[0]);
    for (rel_name, path) in sorted_tree_files(staging)? {
        let bytes =
            fs::read(&path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        hash = fnv1a(hash, rel_name.as_bytes());
        hash = fnv1a(hash, &[0]);
        hash = fnv1a(
            hash,
            &u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_le_bytes(),
        );
        hash = fnv1a(hash, &bytes);
    }
    Ok(format!("{hash:016x}"))
}

/// Lists regular files under `dir`, recursively, sorted by normalized relative UTF-8 path.
fn sorted_tree_files(dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let iter = fs::read_dir(&current)
            .map_err(|err| format!("failed to read {}: {err}", current.display()))?;
        for entry in iter {
            let entry = entry
                .map_err(|err| format!("failed to read entry in {}: {err}", current.display()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|err| format!("failed to inspect {}: {err}", path.display()))?;
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() {
                let rel = path.strip_prefix(dir).map_err(|err| {
                    format!(
                        "exported file {} is outside {}: {err}",
                        path.display(),
                        dir.display()
                    )
                })?;
                let rel_name = rel
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                files.push((rel_name, path));
            }
        }
    }
    files.sort_by(|(a, _), (b, _)| a.cmp(b));
    Ok(files)
}

fn remove_dir_if_present(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("failed to remove {}: {err}", dir.display())),
    }
}

/// Moves `staging` to `out_dir`, replacing any previous export. Restores the previous export if
/// the final rename fails.
fn swap_into_place(staging: &Path, out_dir: &Path, game: Game) -> Result<(), String> {
    let backup = sibling_dir(out_dir, game, "old")?;
    remove_dir_if_present(&backup)?;
    let had_previous = out_dir.exists();
    if had_previous {
        fs::rename(out_dir, &backup)
            .map_err(|err| format!("failed to move aside {}: {err}", out_dir.display()))?;
    }
    if let Err(err) = fs::rename(staging, out_dir) {
        if had_previous {
            let _ = fs::rename(&backup, out_dir);
        }
        return Err(format!(
            "failed to move {} to {}: {err}",
            staging.display(),
            out_dir.display()
        ));
    }
    if had_previous {
        remove_dir_if_present(&backup)?;
    }
    Ok(())
}

/// Summarizes counts from a [`GameAssetManifest`].
#[must_use]
pub fn summarize_manifest(manifest: &GameAssetManifest) -> ExportSummary {
    let tree_sprite_count = manifest
        .trees
        .values()
        .flat_map(|art| art.sprites.values())
        .map(BTreeMap::len)
        .sum();
    ExportSummary {
        game: manifest.game,
        tree_versions: manifest.trees.keys().cloned().collect(),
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
