//! Desktop visual asset serving (`pobrs-asset://`) and manifest IPC caching.

#[cfg(test)]
mod tests;

use pob_workbench::assets::{AssetError, content_type_for_path};
use std::io::ErrorKind;

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use tauri::State;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};

use crate::{Workbench, run_blocking};

/// Cache header attached to all served visual assets.
pub(crate) const ASSET_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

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
            AssetError::InvalidPath(msg) => Self::error(400, msg),
            AssetError::PathOutsideRoot(msg) => Self::error(403, msg),
            AssetError::NotFound => Self::not_found(),
            AssetError::Internal(msg) | AssetError::Manifest(msg) => Self::error(500, msg),
            AssetError::RegistryUnavailable | AssetError::SpriteDecode { .. } => {
                Self::error(500, &err.to_string())
            }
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
                return Err(AssetError::InvalidPath("invalid percent encoding"));
            };
            let Some(&lo_byte) = bytes.get(idx + 2) else {
                return Err(AssetError::InvalidPath("invalid percent encoding"));
            };
            let (Some(hi), Some(lo)) = (hex_nibble(hi_byte), hex_nibble(lo_byte)) else {
                return Err(AssetError::InvalidPath("invalid percent encoding"));
            };
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).map_err(|_| AssetError::InvalidPath("invalid UTF-8 in asset path"))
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
        return Err(AssetError::InvalidPath("unsupported asset URI scheme"));
    };
    let Some((host, path)) = rest.split_once('/') else {
        return Err(AssetError::InvalidPath("missing asset path"));
    };
    if !host.eq_ignore_ascii_case(expected_host) {
        return Err(AssetError::InvalidPath("invalid asset host"));
    }
    Ok(path)
}

fn parse_asset_uri(uri: &str) -> Result<(Game, String), AssetError> {
    let path = extract_uri_path(uri)?;
    let Some((game_segment, raw_rel_path)) = path.split_once('/') else {
        return Err(AssetError::InvalidPath("missing game or asset path"));
    };
    let game = match game_segment {
        "poe1" => Game::Poe1,
        "poe2" => Game::Poe2,
        _ => return Err(AssetError::InvalidPath("unknown game")),
    };
    let rel_path = percent_decode(raw_rel_path)?;
    Ok((game, rel_path))
}

/// Handles a `pobrs-asset://` custom URI protocol request against `state`.
#[must_use]
pub(crate) fn handle_asset_request(state: &Workbench, uri: &str) -> AssetResponse {
    match serve_asset(state, uri) {
        Ok(response) => response,
        Err(err) => AssetResponse::from_error(&err),
    }
}

fn serve_asset(state: &Workbench, uri: &str) -> Result<AssetResponse, AssetError> {
    let (game, rel_path) = parse_asset_uri(uri)?;
    let file_path = state.resolve_asset(game, &rel_path)?;
    let content_type = content_type_for_path(&file_path)
        .ok_or(AssetError::InvalidPath("unsupported asset type"))?;
    let bytes = std::fs::read(&file_path).map_err(|err| {
        if err.kind() == ErrorKind::NotFound {
            AssetError::NotFound
        } else {
            AssetError::Internal(format!("failed to read asset: {err}"))
        }
    })?;
    Ok(AssetResponse::ok(content_type, bytes))
}

#[tauri::command]
pub(crate) async fn get_game_asset_manifest(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Option<GameAssetManifest>, String> {
    run_blocking(state, move |desktop| {
        Ok(desktop
            .game_asset_manifest(game)?
            .map(|manifest| (*manifest).clone()))
    })
    .await
}
