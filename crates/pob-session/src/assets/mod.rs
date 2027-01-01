//! Visual asset manifests and files.

pub mod item_art;
pub mod resolvers;
mod sprites;

pub use pob_data_gen::assets::dds::RgbaImage;

#[cfg(test)]
mod committed_art_tests;
#[cfg(test)]
mod item_art_tests;
mod named_art;
#[cfg(test)]
mod resolve_tests;
#[cfg(test)]
mod tests;

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use pob_core::Game;
use pob_data_gen::assets::{GameAssetManifest, SpriteRect, TreeVersionArt};
use pob_data_gen::item_art::{ITEM_ART_DIR, ItemArtManifest};

use self::resolvers::{resolve_atlas_sprite, resolve_atlas_tree_art};
use crate::SessionError;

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
struct CachedManifest<T> {
    data_dir: PathBuf,
    manifest: Option<Arc<T>>,
}

#[derive(Debug, Default)]
struct AssetRegistry {
    poe1_dir: Option<PathBuf>,
    poe2_dir: Option<PathBuf>,
    poe1_manifest: Option<CachedManifest<GameAssetManifest>>,
    poe2_manifest: Option<CachedManifest<GameAssetManifest>>,
    poe1_item_art: Option<CachedManifest<ItemArtManifest>>,
    poe2_item_art: Option<CachedManifest<ItemArtManifest>>,
}

impl AssetRegistry {
    fn data_dir(&self, game: Game) -> Option<&Path> {
        match game {
            Game::Poe1 => self.poe1_dir.as_deref(),
            Game::Poe2 => self.poe2_dir.as_deref(),
        }
    }

    fn cached_manifest(&self, game: Game) -> Option<&CachedManifest<GameAssetManifest>> {
        match game {
            Game::Poe1 => self.poe1_manifest.as_ref(),
            Game::Poe2 => self.poe2_manifest.as_ref(),
        }
    }

    fn cached_item_art(&self, game: Game) -> Option<&CachedManifest<ItemArtManifest>> {
        match game {
            Game::Poe1 => self.poe1_item_art.as_ref(),
            Game::Poe2 => self.poe2_item_art.as_ref(),
        }
    }

    fn set_data_dir(&mut self, game: Game, dir: PathBuf) {
        match game {
            Game::Poe1 => {
                self.poe1_dir = Some(dir);
                self.poe1_manifest = None;
                self.poe1_item_art = None;
            }
            Game::Poe2 => {
                self.poe2_dir = Some(dir);
                self.poe2_manifest = None;
                self.poe2_item_art = None;
            }
        }
    }

    fn set_cached_manifest(&mut self, game: Game, cached: CachedManifest<GameAssetManifest>) {
        match game {
            Game::Poe1 => self.poe1_manifest = Some(cached),
            Game::Poe2 => self.poe2_manifest = Some(cached),
        }
    }

    fn set_cached_item_art(&mut self, game: Game, cached: CachedManifest<ItemArtManifest>) {
        match game {
            Game::Poe1 => self.poe1_item_art = Some(cached),
            Game::Poe2 => self.poe2_item_art = Some(cached),
        }
    }
}

fn load_manifest_file<T>(
    manifest_path: &Path,
    expected: Game,
    load: fn(&Path) -> Result<T, String>,
    manifest_game: fn(&T) -> Game,
) -> Result<Option<Arc<T>>, SessionError> {
    match std::fs::metadata(manifest_path) {
        Ok(meta) if meta.is_file() => {
            let manifest = load(manifest_path).map_err(AssetError::Manifest)?;
            if manifest_game(&manifest) != expected {
                return Err(AssetError::Manifest(format!(
                    "{} belongs to {}, expected {expected}",
                    manifest_path.display(),
                    manifest_game(&manifest)
                ))
                .into());
            }
            Ok(Some(Arc::new(manifest)))
        }
        Ok(_) => Ok(None),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(err) => Err(AssetError::Manifest(format!(
            "failed to read {}: {err}",
            manifest_path.display()
        ))
        .into()),
    }
}

/// The loaded game data directory and the cached visual asset manifest of each game. One store
/// serves every session of the process. Clones share the same store.
#[derive(Debug, Clone, Default)]
pub struct AssetStore {
    inner: Arc<Mutex<AssetRegistry>>,
}

impl AssetStore {
    fn lock(&self) -> Result<MutexGuard<'_, AssetRegistry>, SessionError> {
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

    fn cached_or_load_manifest<T>(
        &self,
        game: Game,
        subpath: &[&str],
        get_cached: fn(&AssetRegistry, Game) -> Option<&CachedManifest<T>>,
        set_cached: fn(&mut AssetRegistry, Game, CachedManifest<T>),
        load: fn(&Path) -> Result<T, String>,
        manifest_game: fn(&T) -> Game,
    ) -> Result<Option<Arc<T>>, SessionError> {
        let data_dir = {
            let guard = self.lock()?;
            let Some(dir) = guard.data_dir(game) else {
                return Ok(None);
            };
            if let Some(cached) = get_cached(&guard, game)
                && cached.data_dir == *dir
            {
                return Ok(cached.manifest.clone());
            }
            dir.to_path_buf()
        };
        let mut manifest_path = data_dir.join("assets").join(game.to_string());
        for segment in subpath {
            manifest_path.push(segment);
        }
        let loaded = load_manifest_file(&manifest_path, game, load, manifest_game)?;
        let mut guard = self.lock()?;
        if guard.data_dir(game) == Some(data_dir.as_path()) {
            set_cached(
                &mut guard,
                game,
                CachedManifest {
                    data_dir,
                    manifest: loaded.clone(),
                },
            );
        }
        Ok(loaded)
    }

    /// Loads and caches `<data_dir>/assets/<game>/manifest.json` for `game`.
    ///
    /// Returns `Ok(None)` when game data is not loaded or `manifest.json` does not exist.
    ///
    /// # Errors
    ///
    /// Returns an error if a manifest cannot be read or belongs to another game.
    pub fn game_asset_manifest(
        &self,
        game: Game,
    ) -> Result<Option<Arc<GameAssetManifest>>, SessionError> {
        self.cached_or_load_manifest(
            game,
            &["manifest.json"],
            AssetRegistry::cached_manifest,
            AssetRegistry::set_cached_manifest,
            GameAssetManifest::from_path,
            |manifest| manifest.game,
        )
    }

    /// Loads and caches `<data_dir>/assets/<game>/items/manifest.json` for `game`.
    ///
    /// Returns `Ok(None)` silently when game data is not loaded or the item art manifest does not
    /// exist (for example before `PoE` 1 art is exported).
    ///
    /// # Errors
    ///
    /// Returns an error if an existing manifest cannot be read or belongs to another game.
    pub fn item_art_manifest(
        &self,
        game: Game,
    ) -> Result<Option<Arc<ItemArtManifest>>, SessionError> {
        self.cached_or_load_manifest(
            game,
            &[ITEM_ART_DIR, "manifest.json"],
            AssetRegistry::cached_item_art,
            AssetRegistry::set_cached_item_art,
            ItemArtManifest::from_path,
            |manifest| manifest.game,
        )
    }
}

/// Returns whether `path` has a supported asset file extension.
fn is_supported_asset_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp"
    )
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
    if !is_supported_asset_extension(Path::new(rel_path)) {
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
    if !is_supported_asset_extension(&canonical_target) {
        return Err(AssetError::InvalidPath("unsupported asset extension"));
    }
    if !canonical_target.is_file() {
        return Err(AssetError::NotFound);
    }
    Ok(canonical_target)
}

impl AssetStore {
    /// Resolves an asset path in the loaded data directory of `game`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, escapes the asset root, or cannot be read.
    pub fn resolve_asset(&self, game: Game, path: &str) -> Result<PathBuf, AssetError> {
        validate_rel_path(path)?;
        let data_dir = self.data_dir(game).ok_or(AssetError::NotFound)?;
        resolve_asset_file(&data_dir, game, path)
    }

    /// Returns the Atlas passive tree art entry of `version` (for example `"3_30"` or `"3.30"`)
    /// from the cached visual asset manifest of `game`.
    ///
    /// Returns `Ok(None)` when no manifest is loaded or `version` has no Atlas art entry.
    ///
    /// # Errors
    ///
    /// Returns an error if the manifest cannot be read or belongs to another game.
    pub fn atlas_tree_art(
        &self,
        game: Game,
        version: &str,
    ) -> Result<Option<TreeVersionArt>, SessionError> {
        let Some(manifest) = self.game_asset_manifest(game)? else {
            return Ok(None);
        };
        Ok(resolve_atlas_tree_art(&manifest, version).cloned())
    }

    /// Resolves an Atlas sprite rectangle and its validated sheet file path on disk.
    ///
    /// Returns `Ok(None)` when no manifest is loaded or the version, category, or sprite name is
    /// absent from the manifest.
    ///
    /// # Errors
    ///
    /// Returns an error if the manifest cannot be read or the referenced sheet path is invalid or
    /// missing on disk.
    pub fn resolve_atlas_sprite(
        &self,
        game: Game,
        version: &str,
        category: &str,
        name: &str,
    ) -> Result<Option<(SpriteRect, PathBuf)>, SessionError> {
        let Some(manifest) = self.game_asset_manifest(game)? else {
            return Ok(None);
        };
        let Some(rect) = resolve_atlas_sprite(&manifest, version, category, name).cloned() else {
            return Ok(None);
        };
        let path = self.resolve_asset(game, &rect.sheet)?;
        Ok(Some((rect, path)))
    }
}
