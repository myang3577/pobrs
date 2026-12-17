//! Visual asset manifests and files.

pub mod resolvers;
mod sprites;

pub use pob_data_gen::assets::dds::RgbaImage;

#[cfg(test)]
mod tests;

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;

use crate::{Workbench, WorkbenchError};

/// Errors produced when loading desktop visual assets.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AssetError {
    /// Asset path syntax or file extension is invalid.
    #[error("{0}")]
    InvalidPath(&'static str),
    /// Path attempts directory traversal or escapes the game's asset root.
    #[error("{0}")]
    PathOutsideRoot(&'static str),
    /// Game data is not loaded or the requested asset file does not exist.
    #[error("not found")]
    NotFound,
    /// Unexpected I/O error while reading an existing asset file.
    #[error("{0}")]
    Internal(String),
    /// The asset registry is unavailable.
    #[error("asset registry lock poisoned")]
    RegistryUnavailable,
    /// An asset manifest is invalid or cannot be read.
    #[error("{0}")]
    Manifest(String),
    /// The sprite sheet could not be opened or decoded.
    #[error("cannot decode sprite sheet {}: {message}", path.display())]
    SpriteDecode {
        /// Resolved path of the sprite sheet.
        path: PathBuf,
        /// Error reported by the decoder.
        message: String,
    },
}

#[derive(Debug, Clone)]
struct CachedManifest {
    data_dir: PathBuf,
    manifest: Option<Arc<GameAssetManifest>>,
}

#[derive(Debug, Default)]
struct AssetRegistry {
    poe1_dir: Option<PathBuf>,
    poe2_dir: Option<PathBuf>,
    poe1_manifest: Option<CachedManifest>,
    poe2_manifest: Option<CachedManifest>,
}

impl AssetRegistry {
    fn data_dir(&self, game: Game) -> Option<&Path> {
        match game {
            Game::Poe1 => self.poe1_dir.as_deref(),
            Game::Poe2 => self.poe2_dir.as_deref(),
        }
    }

    fn cached_manifest(&self, game: Game) -> Option<&CachedManifest> {
        match game {
            Game::Poe1 => self.poe1_manifest.as_ref(),
            Game::Poe2 => self.poe2_manifest.as_ref(),
        }
    }

    fn set_data_dir(&mut self, game: Game, dir: PathBuf) {
        match game {
            Game::Poe1 => {
                self.poe1_dir = Some(dir);
                self.poe1_manifest = None;
            }
            Game::Poe2 => {
                self.poe2_dir = Some(dir);
                self.poe2_manifest = None;
            }
        }
    }

    fn set_cached_manifest(&mut self, game: Game, cached: CachedManifest) {
        match game {
            Game::Poe1 => self.poe1_manifest = Some(cached),
            Game::Poe2 => self.poe2_manifest = Some(cached),
        }
    }
}

/// Tracks the loaded game data directory and cached visual asset manifest per game.
#[derive(Debug, Clone, Default)]
pub(crate) struct AssetStore {
    inner: Arc<Mutex<AssetRegistry>>,
}

impl AssetStore {
    fn lock(&self) -> Result<MutexGuard<'_, AssetRegistry>, WorkbenchError> {
        self.inner
            .lock()
            .map_err(|_| AssetError::RegistryUnavailable.into())
    }

    /// Records the loaded game data directory for `game` and invalidates any cached manifest.
    pub(crate) fn set_data_dir(&self, game: Game, dir: &Path) {
        let stored = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        if let Ok(mut guard) = self.inner.lock() {
            guard.set_data_dir(game, stored);
        }
    }

    /// Returns the loaded game data directory for `game`, if any.
    pub(crate) fn data_dir(&self, game: Game) -> Option<PathBuf> {
        self.inner
            .lock()
            .ok()
            .and_then(|guard| guard.data_dir(game).map(Path::to_path_buf))
    }

    /// Loads and caches `<data_dir>/assets/<game>/manifest.json` for `game`.
    ///
    /// Returns `Ok(None)` when game data is not loaded or `manifest.json` does not exist.
    pub(crate) fn manifest(
        &self,
        game: Game,
    ) -> Result<Option<Arc<GameAssetManifest>>, WorkbenchError> {
        let data_dir = {
            let guard = self.lock()?;
            let Some(dir) = guard.data_dir(game) else {
                return Ok(None);
            };
            if let Some(cached) = guard.cached_manifest(game)
                && cached.data_dir == *dir
            {
                return Ok(cached.manifest.clone());
            }
            dir.to_path_buf()
        };
        let manifest_path = data_dir
            .join("assets")
            .join(game.to_string())
            .join("manifest.json");
        let loaded = match std::fs::metadata(&manifest_path) {
            Ok(meta) if meta.is_file() => {
                let manifest =
                    GameAssetManifest::from_path(&manifest_path).map_err(AssetError::Manifest)?;
                if manifest.game != game {
                    return Err(AssetError::Manifest(format!(
                        "{} belongs to {}, expected {game}",
                        manifest_path.display(),
                        manifest.game
                    ))
                    .into());
                }
                Some(Arc::new(manifest))
            }
            Ok(_) => None,
            Err(err) if err.kind() == ErrorKind::NotFound => None,
            Err(err) => {
                return Err(AssetError::Manifest(format!(
                    "failed to read {}: {err}",
                    manifest_path.display()
                ))
                .into());
            }
        };
        let mut guard = self.lock()?;
        if guard.data_dir(game) == Some(data_dir.as_path()) {
            guard.set_cached_manifest(
                game,
                CachedManifest {
                    data_dir,
                    manifest: loaded.clone(),
                },
            );
        }
        Ok(loaded)
    }
}

/// Returns the MIME content type for a supported asset extension.
#[must_use]
pub fn content_type_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "json" => Some("application/json"),
        _ => None,
    }
}

fn has_windows_drive_prefix(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn validate_path_segments(rel_path: &str) -> Result<(), AssetError> {
    if rel_path.starts_with('/') || rel_path.ends_with('/') {
        return Err(AssetError::InvalidPath("invalid asset path"));
    }
    for segment in rel_path.split('/') {
        if segment.is_empty() {
            return Err(AssetError::InvalidPath("invalid asset path"));
        }
        if segment == "." || segment == ".." {
            return Err(AssetError::PathOutsideRoot("path traversal is not allowed"));
        }
    }
    Ok(())
}

fn validate_path_components(rel_path: &str) -> Result<(), AssetError> {
    for component in Path::new(rel_path).components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir | Component::ParentDir | Component::Prefix(_) => {
                return Err(AssetError::PathOutsideRoot("path traversal is not allowed"));
            }
            Component::RootDir => {
                return Err(AssetError::InvalidPath("invalid asset path"));
            }
        }
    }
    Ok(())
}

fn validate_rel_path(rel_path: &str) -> Result<(), AssetError> {
    if rel_path.is_empty() || rel_path.contains('\0') {
        return Err(AssetError::InvalidPath("invalid asset path"));
    }
    if rel_path.contains('\\') || has_windows_drive_prefix(rel_path) {
        return Err(AssetError::PathOutsideRoot("path traversal is not allowed"));
    }
    validate_path_segments(rel_path)?;
    validate_path_components(rel_path)?;
    if content_type_for_path(Path::new(rel_path)).is_none() {
        return Err(AssetError::InvalidPath("unsupported asset extension"));
    }
    Ok(())
}

/// Resolves and validates `<data_dir>/assets/<game>/<rel_path>` against traversal and symlink
/// escapes, returning the canonical file path when valid.
pub(crate) fn resolve_asset_file(
    data_dir: &Path,
    game: Game,
    rel_path: &str,
) -> Result<PathBuf, AssetError> {
    validate_rel_path(rel_path)?;
    let asset_root = data_dir.join("assets").join(game.to_string());
    let canonical_root = std::fs::canonicalize(&asset_root).map_err(|err| {
        if err.kind() == ErrorKind::NotFound {
            AssetError::NotFound
        } else {
            AssetError::Internal(format!("failed to access asset root: {err}"))
        }
    })?;
    let candidate = asset_root.join(rel_path);
    let canonical_target = std::fs::canonicalize(&candidate).map_err(|err| {
        if err.kind() == ErrorKind::NotFound {
            AssetError::NotFound
        } else {
            AssetError::Internal(format!("failed to access asset file: {err}"))
        }
    })?;
    if !canonical_target.starts_with(&canonical_root) {
        return Err(AssetError::PathOutsideRoot("asset path escapes asset root"));
    }
    if content_type_for_path(&canonical_target).is_none() {
        return Err(AssetError::InvalidPath("unsupported asset extension"));
    }
    if !canonical_target.is_file() {
        return Err(AssetError::NotFound);
    }
    Ok(canonical_target)
}

impl Workbench {
    /// Returns the cached visual asset manifest for `game`, or `None` when unloaded or absent.
    ///
    /// # Errors
    ///
    /// Returns an error if a manifest cannot be read or belongs to another game.
    pub fn game_asset_manifest(
        &self,
        game: Game,
    ) -> Result<Option<Arc<GameAssetManifest>>, WorkbenchError> {
        self.assets.manifest(game)
    }
}

impl Workbench {
    /// Resolves an asset path in the loaded data directory of `game`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, escapes the asset root, or cannot be read.
    pub fn resolve_asset(&self, game: Game, path: &str) -> Result<PathBuf, AssetError> {
        validate_rel_path(path)?;
        let data_dir = self.assets.data_dir(game).ok_or(AssetError::NotFound)?;
        resolve_asset_file(&data_dir, game, path)
    }
}
