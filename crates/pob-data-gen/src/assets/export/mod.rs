//! Orchestration and shared filesystem helpers for `PoE 1` and `PoE 2` visual asset export.

pub(crate) mod frozen;
pub(crate) mod section_icons;

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pob_core::Game;
use serde::Serialize;

use self::frozen::load_frozen_manifest;
use super::manifest::GameAssetManifest;
use super::poe1::export_poe1_assets;
use super::poe2::export_poe2_assets;
use super::shared_files::share_identical_tree_files;
use crate::assets::game_files::{GameInstall, OpenInstall};
use crate::item_art::ITEM_ART_DIR;
use crate::reference::REFERENCE_ART_DIR;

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
    /// Pinned upstream commit hash written to `manifest.json` (from `docs/upstream-pins.toml`).
    pub upstream_commit: String,
    /// Target passive tree version exported live from the local game install (`PoE 2`, from
    /// `docs/upstream-pins.toml` `target_tree`). `None` preserves all `PoE 2` trees from
    /// `frozen_dir`. Unused for `PoE 1`.
    pub target_tree: Option<String>,
    /// Passive tree versions to export (from `docs/upstream-pins.toml` `trees`).
    pub tree_versions: Vec<String>,
    /// Atlas passive tree versions to export (from `docs/upstream-pins.toml` `atlas_trees`).
    pub atlas_tree_versions: Vec<String>,
    /// Committed hand-written data sources directory (for example `data-src`).
    pub data_src: PathBuf,
    /// Committed assets directory holding frozen art and its `manifest.json`
    /// (for example `data/assets/poe1`). May equal [`Self::out_dir`] for in-place export.
    pub frozen_dir: PathBuf,
    /// The game install that the UI images (and the `PoE 2` gem and monster category art) come
    /// from.
    pub install: GameInstall,
    /// Raw `PoE 2` granted-effect icon map (`skill-icons.json` written by
    /// `prepare-extracted-skills`). Required for `PoE 2`; unused for `PoE 1`.
    pub skill_icons: Option<PathBuf>,
    /// The GGG passive tree export (`data.json` and `assets/`) of each `PoE 1` tree version that
    /// takes its art from one (`grindinggear/skilltree-export`), keyed by version. Unused for
    /// `PoE 2`.
    pub tree_art: BTreeMap<String, PathBuf>,
    /// The GGG Atlas passive tree export (`data.json` and `assets/`) of each `PoE 1` Atlas tree
    /// version that takes its art from one (`grindinggear/atlastree-export`), keyed by version.
    pub atlas_tree_art: BTreeMap<String, PathBuf>,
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
    /// The exported Atlas tree versions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub atlas_tree_versions: Vec<String>,
    /// Total sprite entries across all categories of all Atlas tree versions.
    pub atlas_tree_sprite_count: usize,
    /// Number of standalone `ui_icons` entries.
    pub ui_icon_count: usize,
    /// Number of `ascendancy_portraits` entries.
    pub portrait_count: usize,
    /// Number of `gem_icons` entries.
    pub gem_icon_count: usize,
    /// Number of `gem_backgrounds` entries.
    pub gem_background_count: usize,
}

/// Exports visual assets for `PoE 1` or `PoE 2` into a sibling staging directory, preserves frozen
/// files and manifest entries from `frozen_dir`, and atomically swaps staging into `out_dir`.
///
/// # Errors
///
/// Returns an error if reading the frozen manifest, decoding or copying assets, writing
/// `manifest.json`, or swapping the staging directory into `out_dir` fails.
pub fn export_assets(config: &ExportAssetsConfig) -> Result<ExportSummary, String> {
    let frozen = load_frozen_manifest(config.game, &config.frozen_dir)?;
    let install = config.install.open(config.game)?;
    export_staged(&config.out_dir, config.game, |staging| {
        let summary = export_into(config, &frozen, &install, staging)?;
        keep_other_art(&config.out_dir, staging)?;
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

/// Copies the folders of the other art exports into `staging`. `export-item-art` and
/// `export-reference` write them from the game files, and the swap would remove them.
fn keep_other_art(out_dir: &Path, staging: &Path) -> Result<(), String> {
    for folder in [ITEM_ART_DIR, REFERENCE_ART_DIR] {
        let source = out_dir.join(folder);
        if source.is_dir() {
            for (rel_name, path) in sorted_tree_files(&source)? {
                copy_file(&path, &staging.join(folder).join(rel_name))?;
            }
        }
    }
    Ok(())
}

fn export_into(
    config: &ExportAssetsConfig,
    frozen: &GameAssetManifest,
    install: &OpenInstall,
    staging: &Path,
) -> Result<ExportSummary, String> {
    let mut manifest = match config.game {
        Game::Poe1 => export_poe1_assets(config, frozen, install, staging)?,
        Game::Poe2 => export_poe2_assets(config, frozen, install, staging)?,
    };
    let live_tree_dir = match config.game {
        Game::Poe1 => None,
        Game::Poe2 => config
            .target_tree
            .as_ref()
            .map(|tree| format!("tree/{tree}/")),
    };
    share_identical_tree_files(
        &mut manifest.trees,
        "tree",
        live_tree_dir.as_deref(),
        staging,
    )?;
    share_identical_tree_files(&mut manifest.atlas_trees, "atlas", None, staging)?;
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
pub(crate) fn sibling_dir(out_dir: &Path, game: Game, label: &str) -> Result<PathBuf, String> {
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

pub(crate) fn remove_dir_if_present(dir: &Path) -> Result<(), String> {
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
    let atlas_tree_sprite_count = manifest
        .atlas_trees
        .values()
        .flat_map(|art| art.sprites.values())
        .map(BTreeMap::len)
        .sum();
    ExportSummary {
        game: manifest.game,
        tree_versions: manifest.trees.keys().cloned().collect(),
        tree_sprite_count,
        atlas_tree_versions: manifest.atlas_trees.keys().cloned().collect(),
        atlas_tree_sprite_count,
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
