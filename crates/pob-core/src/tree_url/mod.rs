//! Binary encoder and decoder for official Path of Exile passive skill tree URLs.
//!
//! Both `PoE` 1 and `PoE` 2 share the upstream `PassiveSpec:DecodeURL` and
//! `PassiveSpec:EncodeURL` big-endian binary format (versions `0..=6`; the encoder emits version
//! `6` with class, ascendancy, regular nodes, cluster nodes, and mastery effects).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use base64::Engine;
use base64::alphabet;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE};

use crate::Game;
use crate::build_xml::TreeSpec;

mod atlas;
mod poeplanner;

pub use atlas::{
    ATLAS_URL_PREFIX, DecodedAtlasUrl, atlas_link_version, decode_atlas_url, encode_atlas_url,
    find_atlas_link,
};
pub use poeplanner::{PoePlannerTree, decode_poeplanner_url};

/// Binary version written by [`encode_tree_url`].
pub const TREE_URL_VERSION: u32 = 6;

/// Highest binary passive tree URL version accepted by [`decode_tree_url`].
pub const MAX_TREE_URL_VERSION: u32 = 6;

/// Base offset of synthetic cluster jewel subgraph node IDs (`0x10000`).
pub const CLUSTER_NODE_OFFSET: u32 = 65_536;

/// Official passive skill tree URL prefix.
pub const TREE_URL_PREFIX: &str = "https://www.pathofexile.com/passive-skill-tree/";

/// Maximum number of entries per counted binary section (`u8::MAX`).
const MAX_SECTION_ENTRIES: usize = u8::MAX as usize;

/// Maximum primary ascendancy ID stored in the low 2 bits of header byte 5.
const MAX_PRIMARY_ASCENDANCY_ID: u32 = 0b11;

/// Maximum secondary ascendancy ID stored in the upper 6 bits of header byte 5.
const MAX_SECONDARY_ASCENDANCY_ID: u32 = 0b0011_1111;

/// Decoder for the standard alphabet accepting missing `=` padding.
const STANDARD_LENIENT: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Decoded contents of an official Path of Exile passive skill tree URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedTreeUrl {
    /// Game variant the URL was decoded for.
    pub game: Game,
    /// Binary format version (`0..=6`).
    pub version: u32,
    /// Character class ID (`0..=255`).
    pub class_id: u8,
    /// Primary ascendancy class ID (`0..=3`).
    pub ascend_class_id: u8,
    /// Secondary ascendancy class ID (`0..=63`). Upstream reads only 2 bits (`0..=3`).
    pub secondary_ascend_class_id: u8,
    /// Allocated regular passive node IDs (`< 65_536`).
    pub nodes: Vec<u32>,
    /// Allocated cluster jewel subgraph node IDs (`>= 65_536`).
    pub cluster_nodes: Vec<u32>,
    /// Selected mastery effects as `(node_id, effect_id)` pairs.
    pub mastery_effects: Vec<(u32, u32)>,
}

/// Error returned when encoding or decoding an official passive tree URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeUrlError {
    /// The input URL or base64 payload is empty.
    Empty,
    /// The base64 payload could not be decoded.
    InvalidBase64(base64::DecodeError),
    /// The binary payload ended before a required header or section completed.
    Truncated {
        /// Binary section being read when the payload ended.
        section: &'static str,
        /// Minimum total payload byte length required.
        expected: usize,
        /// Actual decoded payload byte length.
        actual: usize,
    },
    /// The binary format version is newer than [`MAX_TREE_URL_VERSION`].
    UnsupportedVersion(u32),
    /// A poeplanner link has a tree version ID that upstream does not know.
    UnknownTreeVersion(u32),
    /// The spec has no `class_id` required by the binary header.
    MissingClassId,
    /// A numeric header field cannot fit in the binary format width.
    ValueOutOfRange {
        /// Field name that overflowed.
        field: &'static str,
        /// Rejected value.
        value: u32,
    },
    /// A URL does not match a supported atlas skill tree host or path.
    InvalidAtlasUrl,
    /// A counted binary section exceeds the `u8` entry limit.
    TooManyEntries {
        /// Binary section name.
        section: &'static str,
        /// Number of entries supplied.
        count: usize,
        /// Maximum entries allowed by the binary format.
        max: usize,
    },
    /// A fixed binary header field had an unexpected value.
    UnexpectedHeaderValue {
        /// Binary header field name.
        field: &'static str,
        /// Value required by the format.
        expected: u32,
        /// Actual value found in the payload.
        actual: u32,
    },
}

impl fmt::Display for TreeUrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("passive tree URL is empty"),
            Self::InvalidBase64(err) => write!(f, "passive tree URL has invalid base64: {err}"),
            Self::Truncated {
                section,
                expected,
                actual,
            } => write!(
                f,
                "passive tree URL is truncated in {section}: expected at least {expected} bytes, got {actual}"
            ),
            Self::UnknownTreeVersion(id) => {
                write!(f, "invalid tree version {id} found in poeplanner link")
            }
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported passive tree URL version '{version}'")
            }
            Self::MissingClassId => {
                f.write_str("passive tree spec is missing a class ID for URL encoding")
            }
            Self::ValueOutOfRange { field, value } => {
                write!(
                    f,
                    "passive tree URL field '{field}' value {value} is out of range"
                )
            }
            Self::InvalidAtlasUrl => f.write_str("not a supported atlas skill tree URL"),
            Self::TooManyEntries {
                section,
                count,
                max,
            } => write!(
                f,
                "tree URL section '{section}' has {count} entries, exceeding the maximum of {max}"
            ),
            Self::UnexpectedHeaderValue {
                field,
                expected,
                actual,
            } => write!(
                f,
                "tree URL field '{field}' expected {expected}, got {actual}"
            ),
        }
    }
}

impl std::error::Error for TreeUrlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidBase64(err) => Some(err),
            _ => None,
        }
    }
}

/// Extracts the base64 payload segment from a full official URL or bare payload string.
fn extract_payload(url: &str) -> Result<&str, TreeUrlError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(TreeUrlError::Empty);
    }
    let without_query = trimmed.split(['?', '#']).next().unwrap_or("");
    let without_slash = without_query.trim_end_matches('/');
    if without_slash.is_empty() {
        return Err(TreeUrlError::Empty);
    }
    let segment = without_slash.rsplit('/').next().unwrap_or("");
    if segment.is_empty()
        || matches!(
            segment,
            "passive-skill-tree" | "fullscreen-passive-skill-tree"
        )
    {
        return Err(TreeUrlError::Empty);
    }
    Ok(segment)
}

/// Decodes the URL-safe (or standard) base64 payload bytes.
fn decode_payload_bytes(payload: &str) -> Result<Vec<u8>, TreeUrlError> {
    let normalized: String = payload
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();
    STANDARD_LENIENT
        .decode(normalized)
        .map_err(TreeUrlError::InvalidBase64)
}

/// Reads a big-endian `u16` slice into `u32` IDs, adding `offset` to each entry. A trailing odd
/// byte is ignored, as upstream `AllocateDecodedNodes` does (`for i = 1, #nodes - 1, 2`).
fn read_u16_ids(slice: &[u8], offset: u32) -> Vec<u32> {
    let (chunks, _) = slice.as_chunks::<2>();
    chunks
        .iter()
        .map(|&chunk| u32::from(u16::from_be_bytes(chunk)) + offset)
        .collect()
}

/// Reads a `u8`-counted big-endian `u16` section starting at `cursor`.
fn read_counted_u16_section(
    bytes: &[u8],
    cursor: usize,
    offset: u32,
    count_section: &'static str,
    body_section: &'static str,
) -> Result<(Vec<u32>, usize), TreeUrlError> {
    let count_byte = *bytes.get(cursor).ok_or(TreeUrlError::Truncated {
        section: count_section,
        expected: cursor + 1,
        actual: bytes.len(),
    })?;
    let start = cursor + 1;
    let end = start + usize::from(count_byte) * 2;
    let slice = bytes.get(start..end).ok_or(TreeUrlError::Truncated {
        section: body_section,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok((read_u16_ids(slice, offset), end))
}

/// Reads the version 6 mastery section: `u8` count followed by `(effect_id: u16, node_id: u16)`
/// big-endian pairs, returned as `(node_id, effect_id)`.
fn read_mastery_section(bytes: &[u8], cursor: usize) -> Result<Vec<(u32, u32)>, TreeUrlError> {
    let count_byte = *bytes.get(cursor).ok_or(TreeUrlError::Truncated {
        section: "mastery count",
        expected: cursor + 1,
        actual: bytes.len(),
    })?;
    let start = cursor + 1;
    let end = start + usize::from(count_byte) * 4;
    let slice = bytes.get(start..end).ok_or(TreeUrlError::Truncated {
        section: "mastery effects",
        expected: end,
        actual: bytes.len(),
    })?;
    let (chunks, _) = slice.as_chunks::<4>();
    let mut effects = Vec::with_capacity(chunks.len());
    for &[e0, e1, n0, n1] in chunks {
        let effect_id = u32::from(u16::from_be_bytes([e0, e1]));
        let node_id = u32::from(u16::from_be_bytes([n0, n1]));
        effects.push((node_id, effect_id));
    }
    Ok(effects)
}

/// Decoded version 6 counted sections: regular nodes, cluster nodes, and mastery/choice pairs.
struct V6Sections {
    nodes: Vec<u32>,
    clusters: Vec<u32>,
    masteries: Vec<(u32, u32)>,
}

/// Decodes a base64 payload and reads its 4-byte version header, requiring at least 6 header bytes.
fn decode_versioned_bytes(payload: &str) -> Result<(Vec<u8>, u32), TreeUrlError> {
    let bytes = decode_payload_bytes(payload)?;
    if bytes.len() < 6 {
        return Err(TreeUrlError::Truncated {
            section: "header",
            expected: 6,
            actual: bytes.len(),
        });
    }
    let version = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    Ok((bytes, version))
}

/// Reads the version 6 counted sections: regular nodes, cluster nodes, and mastery/choice pairs.
fn read_v6_sections(bytes: &[u8]) -> Result<V6Sections, TreeUrlError> {
    let (nodes, next) = read_counted_u16_section(bytes, 6, 0, "node count", "nodes")?;
    let (clusters, next) = read_counted_u16_section(
        bytes,
        next,
        CLUSTER_NODE_OFFSET,
        "cluster count",
        "cluster nodes",
    )?;
    let masteries = read_mastery_section(bytes, next)?;
    Ok(V6Sections {
        nodes,
        clusters,
        masteries,
    })
}

/// Decodes an official Path of Exile 1 or Path of Exile 2 passive skill tree URL.
///
/// Accepts full `pathofexile.com` URLs (including versioned or `fullscreen-passive-skill-tree`
/// paths, query strings, fragments, and trailing slashes) or bare URL-safe base64 payloads.
///
/// # Errors
///
/// Returns [`TreeUrlError`] if the URL is empty, contains invalid base64, uses an unsupported
/// binary version, or is truncated in any header or body section.
pub fn decode_tree_url(game: Game, url: &str) -> Result<DecodedTreeUrl, TreeUrlError> {
    let payload = extract_payload(url)?;
    let (bytes, version) = decode_versioned_bytes(payload)?;
    if version > MAX_TREE_URL_VERSION {
        return Err(TreeUrlError::UnsupportedVersion(version));
    }
    let class_id = bytes[4];
    // Upstream decodes the secondary ID as `rshift(band(b, 12), 2)` (2 bits), but its `EncodeURL`
    // writes `secondary << 2` without a mask, and `3_30` has more than 3 bloodlines. All 6 upper
    // bits are read so that IDs above 3 round-trip.
    let (ascend_class_id, secondary_ascend_class_id) = if version >= 4 {
        (bytes[5] & 0b0011, bytes[5] >> 2)
    } else {
        (0, 0)
    };

    let (nodes, cluster_nodes, mastery_effects) = match version {
        0..=3 => {
            let nodes = read_u16_ids(&bytes[6..], 0);
            (nodes, Vec::new(), Vec::new())
        }
        4 => {
            if bytes.len() < 7 {
                return Err(TreeUrlError::Truncated {
                    section: "v4 header",
                    expected: 7,
                    actual: bytes.len(),
                });
            }
            let nodes = read_u16_ids(&bytes[7..], 0);
            (nodes, Vec::new(), Vec::new())
        }
        5 => {
            let (nodes, next) = read_counted_u16_section(&bytes, 6, 0, "node count", "nodes")?;
            let (clusters, _) = read_counted_u16_section(
                &bytes,
                next,
                CLUSTER_NODE_OFFSET,
                "cluster count",
                "cluster nodes",
            )?;
            (nodes, clusters, Vec::new())
        }
        _ => {
            let sections = read_v6_sections(&bytes)?;
            (sections.nodes, sections.clusters, sections.masteries)
        }
    };

    Ok(DecodedTreeUrl {
        game,
        version,
        class_id,
        ascend_class_id,
        secondary_ascend_class_id,
        nodes,
        cluster_nodes,
        mastery_effects,
    })
}

/// Validates and packs the 6-byte version 6 binary header from `spec`.
fn encode_header(spec: &TreeSpec) -> Result<[u8; 6], TreeUrlError> {
    let raw_class = spec.class_id.ok_or(TreeUrlError::MissingClassId)?;
    let class_id = u8::try_from(raw_class).map_err(|_| TreeUrlError::ValueOutOfRange {
        field: "class_id",
        value: raw_class,
    })?;
    let raw_ascend = spec.ascend_class_id.unwrap_or(0);
    if raw_ascend > MAX_PRIMARY_ASCENDANCY_ID {
        return Err(TreeUrlError::ValueOutOfRange {
            field: "ascend_class_id",
            value: raw_ascend,
        });
    }
    let raw_secondary = spec.secondary_ascend_class_id;
    if raw_secondary > MAX_SECONDARY_ASCENDANCY_ID {
        return Err(TreeUrlError::ValueOutOfRange {
            field: "secondary_ascend_class_id",
            value: raw_secondary,
        });
    }
    let ascend = u8::try_from(raw_ascend).unwrap_or(0);
    let secondary = u8::try_from(raw_secondary).unwrap_or(0);
    let [v0, v1, v2, v3] = TREE_URL_VERSION.to_be_bytes();
    Ok([v0, v1, v2, v3, class_id, (secondary << 2) | ascend])
}

/// Encodes `spec` into a canonical version 6 official passive skill tree URL.
///
/// Node IDs are deduplicated and sorted in ascending order to match upstream
/// `PassiveSpec:EncodeURL`.
///
/// # Errors
///
/// Returns [`TreeUrlError::MissingClassId`] when `spec.class_id` is `None`, or
/// [`TreeUrlError::ValueOutOfRange`] if a header field exceeds the binary format width.
pub fn encode_tree_url(spec: &TreeSpec) -> Result<String, TreeUrlError> {
    encode_tree_url_excluding(spec, &[])
}

/// Partitioned binary sections ready to be serialized into a version 6 tree URL.
struct EncodedSections {
    regular_nodes: Vec<u16>,
    cluster_nodes: Vec<u16>,
    masteries: Vec<(u16, u16)>,
}

/// Deduplicates, sorts, and partitions `spec`'s nodes and masteries into binary sections.
fn partition_encoded_nodes(spec: &TreeSpec, excluded_nodes: &[u32]) -> EncodedSections {
    let excluded: BTreeSet<u32> = excluded_nodes.iter().copied().collect();
    let mastery_map: BTreeMap<u32, u32> = spec.mastery_effects.iter().copied().collect();
    let sorted_nodes: BTreeSet<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|id| !excluded.contains(id))
        .collect();

    let mut sections = EncodedSections {
        regular_nodes: Vec::new(),
        cluster_nodes: Vec::new(),
        masteries: Vec::new(),
    };
    for id in sorted_nodes {
        push_encoded_node(id, &mastery_map, &mut sections);
    }
    sections
}

/// Places one sorted node ID (and its mastery effect, if any) into the appropriate binary section.
fn push_encoded_node(id: u32, mastery_map: &BTreeMap<u32, u32>, sections: &mut EncodedSections) {
    if let Ok(regular_id) = u16::try_from(id) {
        if sections.regular_nodes.len() >= MAX_SECTION_ENTRIES {
            return;
        }
        sections.regular_nodes.push(regular_id);
        if let Some(&effect_id) = mastery_map.get(&id)
            && let Ok(effect_u16) = u16::try_from(effect_id)
            && sections.masteries.len() < MAX_SECTION_ENTRIES
        {
            sections.masteries.push((effect_u16, regular_id));
        }
        return;
    }
    if let Some(offset_id) = id.checked_sub(CLUSTER_NODE_OFFSET)
        && let Ok(cluster_id) = u16::try_from(offset_id)
        && sections.cluster_nodes.len() < MAX_SECTION_ENTRIES
    {
        sections.cluster_nodes.push(cluster_id);
    }
}

/// Encodes `spec` into a canonical version 6 official passive skill tree URL while omitting any
/// node IDs listed in `excluded_nodes` (for example, `ClassStart` and `AscendancyStart` nodes).
///
/// # Errors
///
/// Returns [`TreeUrlError::MissingClassId`] when `spec.class_id` is `None`, or
/// [`TreeUrlError::ValueOutOfRange`] if a header field exceeds the binary format width.
pub fn encode_tree_url_excluding(
    spec: &TreeSpec,
    excluded_nodes: &[u32],
) -> Result<String, TreeUrlError> {
    let header = encode_header(spec)?;
    let sections = partition_encoded_nodes(spec, excluded_nodes);

    let capacity = 9
        + sections.regular_nodes.len() * 2
        + sections.cluster_nodes.len() * 2
        + sections.masteries.len() * 4;
    let mut bytes = Vec::with_capacity(capacity);
    bytes.extend_from_slice(&header);
    bytes.push(u8::try_from(sections.regular_nodes.len()).unwrap_or(u8::MAX));
    for id in sections.regular_nodes {
        bytes.extend_from_slice(&id.to_be_bytes());
    }
    bytes.push(u8::try_from(sections.cluster_nodes.len()).unwrap_or(u8::MAX));
    for id in sections.cluster_nodes {
        bytes.extend_from_slice(&id.to_be_bytes());
    }
    bytes.push(u8::try_from(sections.masteries.len()).unwrap_or(u8::MAX));
    for (effect_id, node_id) in sections.masteries {
        bytes.extend_from_slice(&effect_id.to_be_bytes());
        bytes.extend_from_slice(&node_id.to_be_bytes());
    }

    let encoded = URL_SAFE.encode(bytes);
    Ok(format!("{TREE_URL_PREFIX}{encoded}"))
}

#[cfg(test)]
mod tests;
