//! Binary encoder, decoder, and text detector for `pobrs-atlas:` share codes.
//!
//! Encodes one `PoE 2` atlas loadout as `pobrs-atlas:` + unpadded URL-safe base64 of a
//! raw-deflate big-endian payload (`format=1`, `game=2`, tree version, nodes, choices, and
//! optional Atlas Master with up to 4 keystones).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use super::{TreeUrlError, encode_u16_nodes, slice_wrapped_token};
use crate::Game;

/// Prefix of every `pobrs` atlas share code.
pub const ATLAS_CODE_PREFIX: &str = "pobrs-atlas:";

/// Binary payload format version produced and accepted by this codec.
pub const ATLAS_CODE_FORMAT: u8 = 1;

/// Maximum decompressed payload size in bytes, protecting against decompression bombs.
pub const MAX_ATLAS_CODE_PAYLOAD_BYTES: usize = 64 * 1024;

/// Maximum number of allocated node IDs accepted in a single atlas share code.
pub const MAX_ATLAS_CODE_NODES: usize = 2_048;

/// Maximum number of choice pairs accepted in a single atlas share code (`u8::MAX`).
pub const MAX_ATLAS_CODE_CHOICES: usize = u8::MAX as usize;

/// Maximum number of Atlas Master keystones accepted in a single atlas share code.
pub const MAX_ATLAS_MASTER_POINTS: usize = 4;

/// Maximum UTF-8 byte length of any identifier or tree version string in an atlas share code.
pub const MAX_ATLAS_CODE_STRING_BYTES: usize = 128;

/// Game byte reserved for Path of Exile 1.
const ATLAS_CODE_GAME_POE1: u8 = 1;

/// Game byte for Path of Exile 2.
const ATLAS_CODE_GAME_POE2: u8 = 2;

/// Decoded Atlas Master selection inside a [`DecodedAtlasCode`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedAtlasMaster {
    /// Atlas Master identifier (for example `"Doryani"`).
    pub master: String,
    /// Selected Master keystone identifiers (up to [`MAX_ATLAS_MASTER_POINTS`]).
    pub keystones: Vec<String>,
}

/// Decoded contents of a `pobrs-atlas:` share code for one atlas loadout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedAtlasCode {
    /// Target game (`Game::Poe2` only for now).
    pub game: Game,
    /// Atlas passive tree version identifier (for example `"1_0"`).
    pub tree_version: String,
    /// Allocated atlas passive node IDs (`< 65_536`).
    pub nodes: Vec<u32>,
    /// Selected choice options as `(node_id, option_id)` pairs.
    pub choices: Vec<(u32, u32)>,
    /// Selected Atlas Master and keystones, if any.
    pub master: Option<DecodedAtlasMaster>,
}

/// Cursor over a decompressed binary atlas share-code payload.
struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> Reader<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, cursor: 0 }
    }

    fn read_u8(&mut self, section: &'static str) -> Result<u8, TreeUrlError> {
        let byte = *self.bytes.get(self.cursor).ok_or(TreeUrlError::Truncated {
            section,
            expected: self.cursor + 1,
            actual: self.bytes.len(),
        })?;
        self.cursor += 1;
        Ok(byte)
    }

    fn read_u16_be(&mut self, section: &'static str) -> Result<u16, TreeUrlError> {
        let end = self.cursor + 2;
        let slice = self
            .bytes
            .get(self.cursor..end)
            .ok_or(TreeUrlError::Truncated {
                section,
                expected: end,
                actual: self.bytes.len(),
            })?;
        self.cursor = end;
        Ok(u16::from_be_bytes([slice[0], slice[1]]))
    }

    fn read_string(&mut self, field: &'static str) -> Result<String, TreeUrlError> {
        let len = usize::from(self.read_u8(field)?);
        if len > MAX_ATLAS_CODE_STRING_BYTES {
            return Err(TreeUrlError::StringTooLong {
                field,
                len,
                max: MAX_ATLAS_CODE_STRING_BYTES,
            });
        }
        let end = self.cursor + len;
        let slice = self
            .bytes
            .get(self.cursor..end)
            .ok_or(TreeUrlError::Truncated {
                section: field,
                expected: end,
                actual: self.bytes.len(),
            })?;
        self.cursor = end;
        let text = std::str::from_utf8(slice).map_err(|_| TreeUrlError::InvalidUtf8 { field })?;
        if text.trim().is_empty() {
            return Err(TreeUrlError::EmptyField { field });
        }
        Ok(text.to_owned())
    }

    const fn remaining(&self) -> usize {
        self.bytes.len() - self.cursor
    }
}

/// Validates and writes a `u8`-length-prefixed UTF-8 string into `out`.
fn write_string(out: &mut Vec<u8>, field: &'static str, value: &str) -> Result<(), TreeUrlError> {
    if value.trim().is_empty() {
        return Err(TreeUrlError::EmptyField { field });
    }
    let len = value.len();
    if len > MAX_ATLAS_CODE_STRING_BYTES {
        return Err(TreeUrlError::StringTooLong {
            field,
            len,
            max: MAX_ATLAS_CODE_STRING_BYTES,
        });
    }
    out.push(u8::try_from(len).unwrap_or(u8::MAX));
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

/// Decodes the raw-deflate payload from `compressed`, enforcing [`MAX_ATLAS_CODE_PAYLOAD_BYTES`]
/// and rejecting trailing bytes after the deflate stream.
fn inflate_payload(compressed: &[u8]) -> Result<Vec<u8>, TreeUrlError> {
    let mut decoder = DeflateDecoder::new(compressed);
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_ATLAS_CODE_PAYLOAD_BYTES).unwrap_or(u64::MAX);
    (&mut decoder)
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|err| TreeUrlError::InvalidCompression(err.to_string()))?;
    if bytes.len() > MAX_ATLAS_CODE_PAYLOAD_BYTES {
        return Err(TreeUrlError::PayloadTooLarge {
            max: MAX_ATLAS_CODE_PAYLOAD_BYTES,
        });
    }
    let consumed = usize::try_from(decoder.total_in()).unwrap_or(usize::MAX);
    if consumed < compressed.len() {
        return Err(TreeUrlError::TrailingBytes(compressed.len() - consumed));
    }
    Ok(bytes)
}

/// Finds the first valid `pobrs-atlas:` share code in pasted `text`.
///
/// Strips common surrounding wrappers (quotes, backticks, parentheses, brackets, braces, angle
/// brackets, markdown asterisks) and trailing sentence punctuation. Skips candidates that do not
/// decode cleanly.
#[must_use]
pub fn find_atlas_code(text: &str) -> Option<&str> {
    let mut offset = 0;
    while offset < text.len() {
        let tail = &text[offset..];
        let pos = tail.find(ATLAS_CODE_PREFIX)?;
        let start = offset + pos;
        let candidate = slice_wrapped_token(&text[start..]);
        if decode_atlas_code(candidate).is_ok() {
            return Some(candidate);
        }
        offset = start + ATLAS_CODE_PREFIX.len();
    }
    None
}

/// Decodes a `pobrs-atlas:` share code into a [`DecodedAtlasCode`].
///
/// # Errors
///
/// Returns [`TreeUrlError`] if the input is empty, lacks the `pobrs-atlas:` prefix, has invalid
/// unpadded URL-safe base64 or raw-deflate data, exceeds size or entry limits, uses an unknown
/// format or unsupported game, contains invalid or empty UTF-8 strings, is truncated, or has
/// trailing bytes.
pub fn decode_atlas_code(input: &str) -> Result<DecodedAtlasCode, TreeUrlError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(TreeUrlError::Empty);
    }
    let encoded = trimmed
        .strip_prefix(ATLAS_CODE_PREFIX)
        .ok_or(TreeUrlError::InvalidAtlasCode)?;
    if encoded.is_empty() {
        return Err(TreeUrlError::Empty);
    }
    let compressed = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(TreeUrlError::InvalidBase64)?;
    let bytes = inflate_payload(&compressed)?;
    let mut reader = Reader::new(&bytes);

    let format = reader.read_u8("format")?;
    if format != ATLAS_CODE_FORMAT {
        return Err(TreeUrlError::UnsupportedAtlasCodeFormat(format));
    }
    let game_byte = reader.read_u8("game")?;
    let game = match game_byte {
        ATLAS_CODE_GAME_POE2 => Game::Poe2,
        other => return Err(TreeUrlError::UnsupportedAtlasCodeGame(other)),
    };

    let tree_version = reader.read_string("tree_version")?;

    let node_count = usize::from(reader.read_u16_be("node count")?);
    if node_count > MAX_ATLAS_CODE_NODES {
        return Err(TreeUrlError::TooManyEntries {
            section: "nodes",
            count: node_count,
            max: MAX_ATLAS_CODE_NODES,
        });
    }
    let mut nodes = Vec::with_capacity(node_count);
    for _ in 0..node_count {
        nodes.push(u32::from(reader.read_u16_be("nodes")?));
    }

    let choice_count = usize::from(reader.read_u8("choice count")?);
    let mut choices = Vec::with_capacity(choice_count);
    for _ in 0..choice_count {
        let node = u32::from(reader.read_u16_be("choices")?);
        let option = u32::from(reader.read_u16_be("choices")?);
        choices.push((node, option));
    }

    let master = match reader.read_u8("has_master")? {
        0 => None,
        1 => {
            let master_id = reader.read_string("master")?;
            let keystone_count = usize::from(reader.read_u8("master keystone count")?);
            if keystone_count > MAX_ATLAS_MASTER_POINTS {
                return Err(TreeUrlError::TooManyEntries {
                    section: "master keystones",
                    count: keystone_count,
                    max: MAX_ATLAS_MASTER_POINTS,
                });
            }
            let mut keystones = Vec::with_capacity(keystone_count);
            for _ in 0..keystone_count {
                keystones.push(reader.read_string("master keystone")?);
            }
            Some(DecodedAtlasMaster {
                master: master_id,
                keystones,
            })
        }
        other => {
            return Err(TreeUrlError::UnexpectedHeaderValue {
                field: "has_master",
                expected: 1,
                actual: u32::from(other),
            });
        }
    };

    let trailing = reader.remaining();
    if trailing > 0 {
        return Err(TreeUrlError::TrailingBytes(trailing));
    }

    Ok(DecodedAtlasCode {
        game,
        tree_version,
        nodes,
        choices,
        master,
    })
}

/// Encodes `code` into a deterministic `pobrs-atlas:` share code.
///
/// Node IDs are deduplicated and sorted ascending. Choices are deduplicated by node ID (the last
/// option wins) and sorted by node ID. Master keystones are deduplicated and sorted ascending.
///
/// # Errors
///
/// Returns [`TreeUrlError`] if `code.game` is not [`Game::Poe2`], any string is empty or exceeds
/// [`MAX_ATLAS_CODE_STRING_BYTES`], any section exceeds its entry limit, any node or option ID
/// exceeds `u16::MAX`, or raw-deflate compression fails.
pub fn encode_atlas_code(code: &DecodedAtlasCode) -> Result<String, TreeUrlError> {
    let game_byte = match code.game {
        Game::Poe2 => ATLAS_CODE_GAME_POE2,
        Game::Poe1 => return Err(TreeUrlError::UnsupportedAtlasCodeGame(ATLAS_CODE_GAME_POE1)),
    };

    let nodes = encode_u16_nodes(&code.nodes, MAX_ATLAS_CODE_NODES)?;

    let unique_choices: BTreeMap<u32, u32> = code.choices.iter().copied().collect();
    if unique_choices.len() > MAX_ATLAS_CODE_CHOICES {
        return Err(TreeUrlError::TooManyEntries {
            section: "choices",
            count: unique_choices.len(),
            max: MAX_ATLAS_CODE_CHOICES,
        });
    }
    let mut choices = Vec::with_capacity(unique_choices.len());
    for (node_id, option_id) in unique_choices {
        let node = u16::try_from(node_id).map_err(|_| TreeUrlError::ValueOutOfRange {
            field: "choice_node",
            value: node_id,
        })?;
        let option = u16::try_from(option_id).map_err(|_| TreeUrlError::ValueOutOfRange {
            field: "choice_option",
            value: option_id,
        })?;
        choices.push((node, option));
    }

    let mut payload = Vec::new();
    payload.push(ATLAS_CODE_FORMAT);
    payload.push(game_byte);
    write_string(&mut payload, "tree_version", &code.tree_version)?;

    let node_count = u16::try_from(nodes.len()).unwrap_or(u16::MAX);
    payload.extend_from_slice(&node_count.to_be_bytes());
    for id in nodes {
        payload.extend_from_slice(&id.to_be_bytes());
    }

    payload.push(u8::try_from(choices.len()).unwrap_or(u8::MAX));
    for (node_id, option_id) in choices {
        payload.extend_from_slice(&node_id.to_be_bytes());
        payload.extend_from_slice(&option_id.to_be_bytes());
    }

    match &code.master {
        None => payload.push(0),
        Some(master) => {
            payload.push(1);
            write_string(&mut payload, "master", &master.master)?;
            let unique_keystones: BTreeSet<&str> =
                master.keystones.iter().map(String::as_str).collect();
            if unique_keystones.len() > MAX_ATLAS_MASTER_POINTS {
                return Err(TreeUrlError::TooManyEntries {
                    section: "master keystones",
                    count: unique_keystones.len(),
                    max: MAX_ATLAS_MASTER_POINTS,
                });
            }
            payload.push(u8::try_from(unique_keystones.len()).unwrap_or(u8::MAX));
            for keystone in unique_keystones {
                write_string(&mut payload, "master keystone", keystone)?;
            }
        }
    }

    let mut deflater = DeflateEncoder::new(Vec::new(), Compression::default());
    deflater
        .write_all(&payload)
        .map_err(|err| TreeUrlError::InvalidCompression(err.to_string()))?;
    let compressed = deflater
        .finish()
        .map_err(|err| TreeUrlError::InvalidCompression(err.to_string()))?;
    let body = URL_SAFE_NO_PAD.encode(compressed);
    Ok(format!("{ATLAS_CODE_PREFIX}{body}"))
}

#[cfg(test)]
mod tests;
