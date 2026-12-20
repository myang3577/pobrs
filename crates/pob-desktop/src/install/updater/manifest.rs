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
    asset_name: String,
    url: String,
    sha256: String,
    size: u64,
}

/// A release newer than the running app, with checked fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Release {
    pub(super) version: Version,
    pub(super) notes_url: String,
    /// File name of the payload, a plain name without a path.
    pub(super) asset_name: String,
    pub(super) url: String,
    pub(super) sha256: [u8; 32],
    pub(super) size: u64,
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
    let asset = manifest
        .platforms
        .get(platform.key())
        .ok_or_else(|| invalid(&format!("no payload for {}", platform.key())))?;
    Ok(Some(Release {
        version,
        notes_url: manifest.notes_url.clone(),
        asset_name: asset_name(asset)?,
        url: asset.url.clone(),
        sha256: sha256(&asset.sha256)?,
        size: payload_size(asset.size)?,
    }))
}

/// Checks that the payload has a plain file name and an address `<prefix><tag>/<name>`.
fn asset_name(asset: &Payload) -> Result<String, UpdateError> {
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

fn sha256(hex: &str) -> Result<[u8; 32], UpdateError> {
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
