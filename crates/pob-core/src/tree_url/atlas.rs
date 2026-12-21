//! Binary encoder, decoder, and link detector for Path of Exile 1 atlas skill tree URLs.
//!
//! Atlas tree links reuse the version 6 passive tree binary format with class `0`, ascendancy
//! `0`, a `u8`-counted list of big-endian `u16` node IDs, an empty cluster section (`0`), and a
//! `u8`-counted list of `(effect_id: u16, node_id: u16)` choice pairs.

use std::collections::{BTreeMap, BTreeSet};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;

use super::{
    MAX_SECTION_ENTRIES, TREE_URL_VERSION, TreeUrlError, decode_versioned_bytes, read_v6_sections,
};

/// Official Path of Exile 1 atlas skill tree URL prefix.
pub const ATLAS_URL_PREFIX: &str = "https://www.pathofexile.com/atlas-skill-tree/";

/// Official and regional hosts that serve Path of Exile 1 atlas skill tree URLs.
const REGIONAL_ATLAS_HOSTS: [&str; 6] = [
    "pathofexile.com",
    "www.pathofexile.com",
    "pathofexile.tw",
    "www.pathofexile.tw",
    "poe.game.qq.com",
    "poe.kakaogames.com",
];

/// Path prefixes of atlas skill tree pages on official and regional hosts.
const ATLAS_PATH_PREFIXES: [&str; 2] = ["atlas-skill-tree", "fullscreen-atlas-skill-tree"];

/// Decoded contents of a Path of Exile 1 atlas skill tree URL.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecodedAtlasUrl {
    /// Allocated atlas passive node IDs (`< 65_536`).
    pub nodes: Vec<u32>,
    /// Selected choice effects as `(node_id, effect_id)` pairs.
    pub choices: Vec<(u32, u32)>,
}

/// Returns true if `host` (already ASCII lowercase) is an official or regional `PoE` 1 host.
fn is_atlas_host(host: &str) -> bool {
    if REGIONAL_ATLAS_HOSTS.contains(&host) {
        return true;
    }
    host.strip_suffix(".pathofexile.com")
        .is_some_and(|sub| sub.len() == 2 && sub.bytes().all(|b| b.is_ascii_lowercase()))
}

/// Strips an ASCII case-insensitive `http://` or `https://` scheme prefix.
fn strip_http_scheme(url: &str) -> Option<&str> {
    for scheme in ["https://", "http://"] {
        if url
            .get(..scheme.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
        {
            return Some(&url[scheme.len()..]);
        }
    }
    None
}

/// Extracts the base64 code segment from an official or regional atlas tree URL without its scheme.
fn extract_host_atlas_payload(rest: &str) -> Result<&str, TreeUrlError> {
    let (host, path) = rest.split_once('/').ok_or(TreeUrlError::InvalidAtlasUrl)?;
    if !is_atlas_host(&host.to_ascii_lowercase()) {
        return Err(TreeUrlError::InvalidAtlasUrl);
    }
    let without_query = path.split(['?', '#']).next().unwrap_or("");
    let trimmed_path = without_query.trim_end_matches('/');
    let mut segments = trimmed_path.split('/');
    let route = segments.next().unwrap_or("");
    if !ATLAS_PATH_PREFIXES.contains(&route) {
        return Err(TreeUrlError::InvalidAtlasUrl);
    }
    let first = segments.next();
    let second = segments.next();
    if segments.next().is_some() {
        return Err(TreeUrlError::InvalidAtlasUrl);
    }
    let code = match (first, second) {
        (None, _) => return Err(TreeUrlError::Empty),
        (Some(""), _) | (Some(_), Some("")) => return Err(TreeUrlError::InvalidAtlasUrl),
        (Some(code), None) => code,
        (Some(_version), Some(code)) => code,
    };
    Ok(code)
}

/// Extracts the base64 code segment from either an official/regional atlas URL or a bare code.
fn extract_atlas_payload(input: &str) -> Result<&str, TreeUrlError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(TreeUrlError::Empty);
    }
    if let Some(rest) = strip_http_scheme(trimmed) {
        return extract_host_atlas_payload(rest);
    }
    if trimmed.contains("://") {
        return Err(TreeUrlError::InvalidAtlasUrl);
    }
    if let Some((host, _)) = trimmed.split_once('/')
        && is_atlas_host(&host.to_ascii_lowercase())
    {
        return extract_host_atlas_payload(trimmed);
    }
    let code = trimmed
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    if code.is_empty() {
        return Err(TreeUrlError::Empty);
    }
    Ok(code)
}

/// Extracts the `v` query parameter (for example `"3.30"`) from an atlas tree URL or code.
#[must_use]
pub fn atlas_link_version(input: &str) -> Option<&str> {
    let without_fragment = input.trim().split('#').next()?;
    let (_, query) = without_fragment.split_once('?')?;
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        let value = value.trim();
        (key == "v" && !value.is_empty()).then_some(value)
    })
}

/// Finds the first official or regional Path of Exile 1 atlas skill tree link in pasted `text`.
///
/// Recognizes `pathofexile.com`, `poe.game.qq.com`, `pathofexile.tw`, and `poe.kakaogames.com`,
/// with `/atlas-skill-tree/` or `/fullscreen-atlas-skill-tree/` and an optional query string.
/// Skips candidates that do not decode as an atlas tree. Returns `None` for bare codes,
/// character passive tree links, or unsupported hosts.
#[must_use]
pub fn find_atlas_link(text: &str) -> Option<&str> {
    let mut offset = 0;
    while offset < text.len() {
        let tail = &text[offset..];
        let scheme_pos = find_next_scheme(tail)?;
        let start = offset + scheme_pos;
        let rest = &text[start..];
        let token_len = rest
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '"' | '\'' | '`' | '<' | '>' | '(' | ')' | '[' | ']' | '{' | '}' | '*'
                    )
            })
            .unwrap_or(rest.len());
        let candidate = rest[..token_len].trim_end_matches(['.', ',', ';', ':', '!', '?']);
        if decode_atlas_url(candidate).is_ok() {
            return Some(candidate);
        }
        offset = start + "http://".len().min(rest.len());
    }
    None
}

/// Byte offset of the next ASCII case-insensitive `http://` or `https://` in `text`.
fn find_next_scheme(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    for (idx, window) in bytes.windows(7).enumerate() {
        if window.eq_ignore_ascii_case(b"http://") {
            return Some(idx);
        }
        if bytes
            .get(idx..idx + 8)
            .is_some_and(|w| w.eq_ignore_ascii_case(b"https://"))
        {
            return Some(idx);
        }
    }
    None
}

/// Decodes a `PoE` 1 atlas skill tree URL (official, regional, or `fullscreen-`) or bare code.
///
/// # Errors
///
/// Returns [`TreeUrlError`] if the input is empty, unsupported, invalid base64, truncated, not
/// version `6`, or has non-zero class, ascendancy, or cluster sections.
pub fn decode_atlas_url(input: &str) -> Result<DecodedAtlasUrl, TreeUrlError> {
    let payload = extract_atlas_payload(input)?;
    let (bytes, version) = decode_versioned_bytes(payload)?;
    if version != TREE_URL_VERSION {
        return Err(TreeUrlError::UnsupportedVersion(version));
    }
    if bytes[4] != 0 {
        return Err(TreeUrlError::UnexpectedHeaderValue {
            field: "class_id",
            expected: 0,
            actual: u32::from(bytes[4]),
        });
    }
    if bytes[5] != 0 {
        return Err(TreeUrlError::UnexpectedHeaderValue {
            field: "ascendancy",
            expected: 0,
            actual: u32::from(bytes[5]),
        });
    }
    let sections = read_v6_sections(&bytes)?;
    if !sections.clusters.is_empty() {
        return Err(TreeUrlError::UnexpectedHeaderValue {
            field: "cluster_count",
            expected: 0,
            actual: u32::try_from(sections.clusters.len()).unwrap_or(u32::MAX),
        });
    }
    Ok(DecodedAtlasUrl {
        nodes: sections.nodes,
        choices: sections.masteries,
    })
}

/// Encodes `atlas` into an official version 6 Path of Exile 1 atlas skill tree URL.
///
/// Node IDs are deduplicated and sorted in ascending order. Choices are deduplicated by node ID
/// (the last effect for a node wins) and sorted by node ID.
///
/// # Errors
///
/// Returns [`TreeUrlError::TooManyEntries`] when the deduplicated node or choice section exceeds
/// `255` entries, or [`TreeUrlError::ValueOutOfRange`] when any node or effect ID exceeds
/// `u16::MAX`.
pub fn encode_atlas_url(atlas: &DecodedAtlasUrl) -> Result<String, TreeUrlError> {
    let unique_nodes: BTreeSet<u32> = atlas.nodes.iter().copied().collect();
    if unique_nodes.len() > MAX_SECTION_ENTRIES {
        return Err(TreeUrlError::TooManyEntries {
            section: "nodes",
            count: unique_nodes.len(),
            max: MAX_SECTION_ENTRIES,
        });
    }
    let mut nodes = Vec::with_capacity(unique_nodes.len());
    for id in unique_nodes {
        let encoded = u16::try_from(id).map_err(|_| TreeUrlError::ValueOutOfRange {
            field: "node",
            value: id,
        })?;
        nodes.push(encoded);
    }

    let unique_choices: BTreeMap<u32, u32> = atlas.choices.iter().copied().collect();
    if unique_choices.len() > MAX_SECTION_ENTRIES {
        return Err(TreeUrlError::TooManyEntries {
            section: "choices",
            count: unique_choices.len(),
            max: MAX_SECTION_ENTRIES,
        });
    }
    let mut choices = Vec::with_capacity(unique_choices.len());
    for (node_id, effect_id) in unique_choices {
        let node = u16::try_from(node_id).map_err(|_| TreeUrlError::ValueOutOfRange {
            field: "choice_node",
            value: node_id,
        })?;
        let effect = u16::try_from(effect_id).map_err(|_| TreeUrlError::ValueOutOfRange {
            field: "choice_effect",
            value: effect_id,
        })?;
        choices.push((effect, node));
    }

    let capacity = 9 + nodes.len() * 2 + choices.len() * 4;
    let mut bytes = Vec::with_capacity(capacity);
    bytes.extend_from_slice(&TREE_URL_VERSION.to_be_bytes());
    bytes.extend_from_slice(&[0, 0]);
    bytes.push(u8::try_from(nodes.len()).unwrap_or(u8::MAX));
    for id in nodes {
        bytes.extend_from_slice(&id.to_be_bytes());
    }
    bytes.push(0);
    bytes.push(u8::try_from(choices.len()).unwrap_or(u8::MAX));
    for (effect_id, node_id) in choices {
        bytes.extend_from_slice(&effect_id.to_be_bytes());
        bytes.extend_from_slice(&node_id.to_be_bytes());
    }

    let encoded = URL_SAFE.encode(bytes);
    Ok(format!("{ATLAS_URL_PREFIX}{encoded}"))
}

#[cfg(test)]
mod tests;
