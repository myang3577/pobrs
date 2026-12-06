//! Desktop visual asset serving (`pobrs-asset://`) and manifest IPC caching.

#[cfg(test)]
mod tests;

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use tauri::State;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};

use crate::{DesktopState, run_blocking};

/// Cache header attached to all served visual assets.
pub(crate) const ASSET_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

/// Errors produced when resolving or serving a visual asset request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AssetError {
    /// Request URI, game name, path syntax, or file extension is invalid.
    BadRequest(&'static str),
    /// Path attempts directory traversal or escapes the game's asset root.
    Forbidden(&'static str),
    /// Game data is not loaded or the requested asset file does not exist.
    NotFound,
    /// Unexpected I/O error while reading an existing asset file.
    Internal(String),
}

/// HTTP response returned for a `pobrs-asset://` custom URI request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssetResponse {
    /// HTTP status code (`200`, `400`, `403`, `404`, or `500`).
    pub(crate) status: u16,
    /// MIME type for the `Content-Type` header.
    pub(crate) content_type: &'static str,
    /// Optional `Cache-Control` header value.
    pub(crate) cache_control: Option<&'static str>,
    /// Response payload bytes.
    pub(crate) body: Vec<u8>,
}

impl AssetResponse {
    /// Builds a `404 Not Found` text response.
    #[must_use]
    pub(crate) fn not_found() -> Self {
        Self::error(404, "not found")
    }

    fn ok(content_type: &'static str, body: Vec<u8>) -> Self {
        Self {
            status: 200,
            content_type,
            cache_control: Some(ASSET_CACHE_CONTROL),
            body,
        }
    }

    fn error(status: u16, message: &str) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8",
            cache_control: None,
            body: message.as_bytes().to_vec(),
        }
    }

    fn from_error(err: &AssetError) -> Self {
        match err {
            AssetError::BadRequest(msg) => Self::error(400, msg),
            AssetError::Forbidden(msg) => Self::error(403, msg),
            AssetError::NotFound => Self::not_found(),
            AssetError::Internal(msg) => Self::error(500, msg),
        }
    }

    /// Converts this response into a Tauri HTTP response.
    #[must_use]
    pub(crate) fn into_http_response(self) -> tauri::http::Response<Vec<u8>> {
        let mut builder = tauri::http::Response::builder()
            .status(self.status)
            .header(CONTENT_TYPE, self.content_type);
        if let Some(cache) = self.cache_control {
            builder = builder.header(CACHE_CONTROL, cache);
        }
        builder
            .body(self.body)
            .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
    }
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
    fn lock(&self) -> Result<MutexGuard<'_, AssetRegistry>, String> {
        self.inner
            .lock()
            .map_err(|_| "asset registry lock poisoned".to_owned())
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
    pub(crate) fn manifest(&self, game: Game) -> Result<Option<Arc<GameAssetManifest>>, String> {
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
                let manifest = GameAssetManifest::from_path(&manifest_path)?;
                if manifest.game != game {
                    return Err(format!(
                        "{} belongs to {}, expected {game}",
                        manifest_path.display(),
                        manifest.game
                    ));
                }
                Some(Arc::new(manifest))
            }
            Ok(_) => None,
            Err(err) if err.kind() == ErrorKind::NotFound => None,
            Err(err) => {
                return Err(format!("failed to read {}: {err}", manifest_path.display()));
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
pub(crate) fn content_type_for_path(path: &Path) -> Option<&'static str> {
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
        return Err(AssetError::BadRequest("invalid asset path"));
    }
    for segment in rel_path.split('/') {
        if segment.is_empty() {
            return Err(AssetError::BadRequest("invalid asset path"));
        }
        if segment == "." || segment == ".." {
            return Err(AssetError::Forbidden("path traversal is not allowed"));
        }
    }
    Ok(())
}

fn validate_path_components(rel_path: &str) -> Result<(), AssetError> {
    for component in Path::new(rel_path).components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir | Component::ParentDir | Component::Prefix(_) => {
                return Err(AssetError::Forbidden("path traversal is not allowed"));
            }
            Component::RootDir => {
                return Err(AssetError::BadRequest("invalid asset path"));
            }
        }
    }
    Ok(())
}

fn validate_rel_path(rel_path: &str) -> Result<(), AssetError> {
    if rel_path.is_empty() || rel_path.contains('\0') {
        return Err(AssetError::BadRequest("invalid asset path"));
    }
    if rel_path.contains('\\') || has_windows_drive_prefix(rel_path) {
        return Err(AssetError::Forbidden("path traversal is not allowed"));
    }
    validate_path_segments(rel_path)?;
    validate_path_components(rel_path)?;
    if content_type_for_path(Path::new(rel_path)).is_none() {
        return Err(AssetError::BadRequest("unsupported asset extension"));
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
        return Err(AssetError::Forbidden("asset path escapes asset root"));
    }
    if content_type_for_path(&canonical_target).is_none() {
        return Err(AssetError::BadRequest("unsupported asset extension"));
    }
    if !canonical_target.is_file() {
        return Err(AssetError::NotFound);
    }
    Ok(canonical_target)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(input: &str) -> Result<String, AssetError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            let Some(&hi_byte) = bytes.get(idx + 1) else {
                return Err(AssetError::BadRequest("invalid percent encoding"));
            };
            let Some(&lo_byte) = bytes.get(idx + 2) else {
                return Err(AssetError::BadRequest("invalid percent encoding"));
            };
            let (Some(hi), Some(lo)) = (hex_nibble(hi_byte), hex_nibble(lo_byte)) else {
                return Err(AssetError::BadRequest("invalid percent encoding"));
            };
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).map_err(|_| AssetError::BadRequest("invalid UTF-8 in asset path"))
}

fn extract_uri_path(uri: &str) -> Result<&str, AssetError> {
    let without_fragment = uri.split('#').next().unwrap_or(uri);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    let (expected_host, rest) = if let Some(after) = without_query.strip_prefix("pobrs-asset://") {
        ("localhost", after)
    } else if let Some(after) = without_query
        .strip_prefix("http://")
        .or_else(|| without_query.strip_prefix("https://"))
    {
        ("pobrs-asset.localhost", after)
    } else {
        return Err(AssetError::BadRequest("unsupported asset URI scheme"));
    };
    let Some((host, path)) = rest.split_once('/') else {
        return Err(AssetError::BadRequest("missing asset path"));
    };
    if !host.eq_ignore_ascii_case(expected_host) {
        return Err(AssetError::BadRequest("invalid asset host"));
    }
    Ok(path)
}

fn parse_asset_uri(uri: &str) -> Result<(Game, String), AssetError> {
    let path = extract_uri_path(uri)?;
    let Some((game_segment, raw_rel_path)) = path.split_once('/') else {
        return Err(AssetError::BadRequest("missing game or asset path"));
    };
    let game = match game_segment {
        "poe1" => Game::Poe1,
        "poe2" => Game::Poe2,
        _ => return Err(AssetError::BadRequest("unknown game")),
    };
    let rel_path = percent_decode(raw_rel_path)?;
    Ok((game, rel_path))
}

/// Handles a `pobrs-asset://` custom URI protocol request against `state`.
#[must_use]
pub(crate) fn handle_asset_request(state: &DesktopState, uri: &str) -> AssetResponse {
    match serve_asset(state, uri) {
        Ok(response) => response,
        Err(err) => AssetResponse::from_error(&err),
    }
}

fn serve_asset(state: &DesktopState, uri: &str) -> Result<AssetResponse, AssetError> {
    let (game, rel_path) = parse_asset_uri(uri)?;
    // Validate the relative path even before checking whether game data is loaded, so traversal
    // or invalid path syntax fails fast with 400/403.
    validate_rel_path(&rel_path)?;
    let Some(data_dir) = state.assets.data_dir(game) else {
        return Err(AssetError::NotFound);
    };
    let file_path = resolve_asset_file(&data_dir, game, &rel_path)?;
    let content_type = content_type_for_path(&file_path)
        .ok_or(AssetError::BadRequest("unsupported asset type"))?;
    let bytes = std::fs::read(&file_path).map_err(|err| {
        if err.kind() == ErrorKind::NotFound {
            AssetError::NotFound
        } else {
            AssetError::Internal(format!("failed to read asset: {err}"))
        }
    })?;
    Ok(AssetResponse::ok(content_type, bytes))
}

impl DesktopState {
    /// Returns the cached visual asset manifest for `game`, or `None` when unloaded or absent.
    pub(crate) fn game_asset_manifest(
        &self,
        game: Game,
    ) -> Result<Option<Arc<GameAssetManifest>>, String> {
        self.assets.manifest(game)
    }
}

#[tauri::command]
pub(crate) async fn get_game_asset_manifest(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Option<GameAssetManifest>, String> {
    run_blocking(state, move |desktop| {
        Ok(desktop
            .game_asset_manifest(game)?
            .map(|manifest| (*manifest).clone()))
    })
    .await
}
