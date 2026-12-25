//! The signed update manifest `latest.json`: its signature, its fields, and the release that it
//! gives for this platform.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;

use super::UpdateError;

/// Every address of a release payload starts with this prefix.
pub(super) const ASSET_URL_PREFIX: &str = "https://github.com/myang3577/pobrs/releases/download/";
/// Every release notes address starts with this prefix.
const NOTES_URL_PREFIX: &str = "https://github.com/myang3577/pobrs/releases/";
/// The largest payload that a GitHub release asset can have.
pub(super) const MAX_PAYLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// An operating system and processor with an update payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS on Apple silicon. The payload is a `.app.tar.gz` of the app bundle.
    MacosAarch64,
    /// Windows on x86-64. The payload is the NSIS installer.
    WindowsX86_64,
}

impl Platform {
    /// The platform of this build, or `None` when releases have no payload for it.
    #[must_use]
    pub const fn current() -> Option<Self> {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Some(Self::MacosAarch64)
        } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            Some(Self::WindowsX86_64)
        } else {
            None
        }
    }

    /// The key of the platform in the `platforms` table of the manifest.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::MacosAarch64 => "darwin-aarch64",
            Self::WindowsX86_64 => "windows-x86_64",
        }
    }
}

/// The fields of `latest.json` that the updater reads. It ignores other fields.
#[derive(Debug, Deserialize)]
struct Manifest {
    version: String,
    notes_url: String,
    platforms: BTreeMap<String, Payload>,
}

#[derive(Debug, Deserialize)]
struct Payload {
    #[serde(flatten)]
    asset: RawAsset,
    parts: Option<RawParts>,
}

#[derive(Debug, Deserialize)]
struct RawParts {
    program: RawAsset,
    data: RawDataAsset,
}

#[derive(Debug, Deserialize)]
struct RawAsset {
    asset_name: String,
    url: String,
    sha256: String,
    size: u64,
}

#[derive(Debug, Deserialize)]
struct RawDataAsset {
    #[serde(flatten)]
    asset: RawAsset,
    content_id: String,
    patches: Vec<RawDataPatch>,
}

#[derive(Debug, Deserialize)]
struct RawDataPatch {
    #[serde(flatten)]
    asset: RawAsset,
    from_content_id: String,
}

/// One downloadable release asset with checked fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asset {
    /// File name of the payload, a plain name without a path.
    pub(super) name: String,
    pub(super) url: String,
    pub(super) sha256: [u8; 32],
    pub(super) size: u64,
}

/// The shared `data/` part of a release and its content ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DataPart {
    pub(super) asset: Asset,
    /// SHA-256 content ID of the `data/` tree.
    pub(super) content_id: [u8; 32],
    /// The patches from the data of older releases.
    pub(super) patches: Vec<DataPatch>,
}

/// The changes from the `data/` of an older release to the one of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DataPatch {
    pub(super) asset: Asset,
    /// Content ID of the `data/` tree that the patch changes.
    pub(super) from_content_id: [u8; 32],
}

/// The split program and data update parts of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parts {
    pub(super) program: Asset,
    pub(super) data: DataPart,
}

/// A release newer than the running app, with checked fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Release {
    pub(super) version: Version,
    pub(super) notes_url: String,
    pub(super) full: Asset,
    pub(super) parts: Option<Parts>,
}

/// Parses a minisign public key in base64, as the second line of a `.pub` file has it.
pub(super) fn public_key(base64: &str) -> Result<PublicKey, UpdateError> {
    PublicKey::from_base64(base64.trim()).map_err(|err| UpdateError::InvalidKey(err.to_string()))
}

/// Verifies `signature` (the text of `latest.json.minisig`) over `manifest` with `key`, then
/// returns the release for `platform` when it is newer than `current`.
pub(super) fn verified_release(
    key: &PublicKey,
    manifest: &[u8],
    signature: &str,
    platform: Platform,
    current: &Version,
) -> Result<Option<Release>, UpdateError> {
    let signature =
        Signature::decode(signature).map_err(|err| UpdateError::Signature(err.to_string()))?;
    key.verify(manifest, &signature, false)
        .map_err(|err| UpdateError::Signature(err.to_string()))?;
    release(manifest, platform, current)
}

/// The release of an already verified `manifest` for `platform`, when it is newer than `current`.
/// The same version or an older one gives `None`, so a manifest never downgrades the app.
pub(super) fn release(
    manifest: &[u8],
    platform: Platform,
    current: &Version,
) -> Result<Option<Release>, UpdateError> {
    let manifest: Manifest =
        serde_json::from_slice(manifest).map_err(|err| invalid(&err.to_string()))?;
    let version = Version::parse(&manifest.version)
        .map_err(|err| invalid(&format!("version {}: {err}", manifest.version)))?;
    if version.cmp_precedence(current).is_le() {
        return Ok(None);
    }
    if !manifest.notes_url.starts_with(NOTES_URL_PREFIX) || !plain_url(&manifest.notes_url) {
        return Err(invalid(&format!(
            "release notes address {}",
            manifest.notes_url
        )));
    }
    let payload = manifest
        .platforms
        .get(platform.key())
        .ok_or_else(|| invalid(&format!("no payload for {}", platform.key())))?;
    let full = parse_asset(&payload.asset)?;
    let parts = payload.parts.as_ref().map(parse_parts).transpose()?;
    Ok(Some(Release {
        version,
        notes_url: manifest.notes_url,
        full,
        parts,
    }))
}

fn parse_parts(raw: &RawParts) -> Result<Parts, UpdateError> {
    Ok(Parts {
        program: parse_asset(&raw.program)?,
        data: DataPart {
            asset: parse_asset(&raw.data.asset)?,
            content_id: parse_content_id(&raw.data.content_id)?,
            patches: raw
                .data
                .patches
                .iter()
                .map(|patch| {
                    Ok(DataPatch {
                        asset: parse_asset(&patch.asset)?,
                        from_content_id: parse_content_id(&patch.from_content_id)?,
                    })
                })
                .collect::<Result<_, UpdateError>>()?,
        },
    })
}

fn parse_content_id(hex: &str) -> Result<[u8; 32], UpdateError> {
    parse_sha256(hex).map_err(|_| invalid(&format!("data content_id {hex}")))
}

fn parse_asset(raw: &RawAsset) -> Result<Asset, UpdateError> {
    Ok(Asset {
        name: asset_name(raw)?,
        url: raw.url.clone(),
        sha256: parse_sha256(&raw.sha256)?,
        size: payload_size(raw.size)?,
    })
}

/// Checks that the payload has a plain file name and an address `<prefix><tag>/<name>`.
fn asset_name(asset: &RawAsset) -> Result<String, UpdateError> {
    let name = &asset.asset_name;
    let tag = asset
        .url
        .strip_prefix(ASSET_URL_PREFIX)
        .and_then(|rest| rest.strip_suffix(name.as_str()))
        .and_then(|rest| rest.strip_suffix('/'));
    if plain_name(name) && tag.is_some_and(plain_name) {
        Ok(name.clone())
    } else {
        Err(invalid(&format!("payload address {}", asset.url)))
    }
}

/// Parses a 64-character hexadecimal SHA-256 digest.
pub(super) fn parse_sha256(hex: &str) -> Result<[u8; 32], UpdateError> {
    let error = || invalid(&format!("SHA-256 digest {hex}"));
    if hex.len() != 64 {
        return Err(error());
    }
    let mut digest = [0; 32];
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    for (byte, pair) in digest.iter_mut().zip(pairs) {
        let pair = std::str::from_utf8(pair).map_err(|_| error())?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| error())?;
    }
    Ok(digest)
}

/// The lowercase hexadecimal text of `bytes`.
pub(super) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a `String` does not fail.
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

fn payload_size(size: u64) -> Result<u64, UpdateError> {
    if (1..=MAX_PAYLOAD_BYTES).contains(&size) {
        Ok(size)
    } else {
        Err(invalid(&format!("payload size {size}")))
    }
}

/// A file or tag name of letters, digits, `.`, `_`, and `-`, which is not `.` or `..`.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && !matches!(name, "." | "..")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// An address without a query, a fragment, a space, or `..`.
fn plain_url(url: &str) -> bool {
    !url.contains("..")
        && url
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !b"?#\\".contains(&byte))
}

fn invalid(message: &str) -> UpdateError {
    UpdateError::Manifest(message.to_owned())
}
