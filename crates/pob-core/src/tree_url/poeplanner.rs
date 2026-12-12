//! Decoder of poeplanner.com passive tree links, as upstream `PassiveSpec:DecodePoePlannerURL`.
//!
//! Poeplanner writes little-endian numbers, where official links write big-endian ones. Its
//! header has its own tree version ID, which upstream maps to a tree version.

use super::{CLUSTER_NODE_OFFSET, DecodedTreeUrl, TreeUrlError, decode_payload_bytes};
use crate::Game;

/// Shortest link that upstream reads.
const MIN_LENGTH: usize = 15;

/// `poePlannerVersions` of upstream `PoE` 1 `GameVersions.lua`: poeplanner ID and tree version.
const POE1_VERSIONS: [(u16, &str); 38] = [
    (55, "3_30"),
    (54, "3_30_ruthless"),
    (51, "3_29"),
    (50, "3_29_ruthless"),
    (47, "3_28"),
    (46, "3_28_ruthless"),
    (45, "3_28_alternate"),
    (44, "3_28_ruthless_alternate"),
    (43, "3_27"),
    (42, "3_27_ruthless"),
    (37, "3_26"),
    (36, "3_26_ruthless"),
    (35, "3_25_alternate"),
    (34, "3_25_ruthless_alternate"),
    (33, "3_25"),
    (32, "3_25_ruthless"),
    (31, "3_24"),
    (30, "3_23_ruthless"),
    (29, "3_23"),
    (28, "3_22_ruthless"),
    (27, "3_22"),
    (26, "3_21"),
    (25, "3_20"),
    (24, "3_19"),
    (23, "3_18"),
    (22, "3_17"),
    (21, "3_16"),
    (19, "3_15"),
    (18, "3_14"),
    (17, "3_13"),
    (16, "3_12"),
    (15, "3_11"),
    (14, "3_10"),
    (13, "3_9"),
    (12, "3_8"),
    (11, "3_7"),
    (10, "3_6"),
    (3, "2_6"),
];

/// `translatePoepToGggTreeVersion` of upstream `PoE` 2 `PassiveSpec.lua`: poeplanner minor ID and
/// minor tree version.
const POE2_MINORS: [(u16, u16); 7] = [
    (31, 24),
    (29, 23),
    (27, 22),
    (26, 21),
    (25, 20),
    (24, 19),
    (23, 18),
];

/// A decoded poeplanner link and the tree version of its header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoePlannerTree {
    /// Tree version, such as `3_30`.
    pub tree_version: String,
    /// Class, ascendancy, nodes, and mastery effects of the link.
    pub decoded: DecodedTreeUrl,
}

/// Reads the little-endian numbers of a link.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn byte(&self, index: usize, section: &'static str) -> Result<u8, TreeUrlError> {
        self.bytes
            .get(index)
            .copied()
            .ok_or(TreeUrlError::Truncated {
                section,
                expected: index + 1,
                actual: self.bytes.len(),
            })
    }

    fn u16(&self, index: usize, section: &'static str) -> Result<u16, TreeUrlError> {
        Ok(u16::from_le_bytes([
            self.byte(index, section)?,
            self.byte(index + 1, section)?,
        ]))
    }

    /// Reads a section of a `u16` count and `count * width` numbers of two bytes. Returns the
    /// numbers and the index after the section.
    fn section(
        &self,
        index: usize,
        width: usize,
        section: &'static str,
    ) -> Result<(Vec<u32>, usize), TreeUrlError> {
        let count = usize::from(self.u16(index, section)?);
        let start = index + 2;
        let end = start + count * width * 2;
        let body = self.bytes.get(start..end).ok_or(TreeUrlError::Truncated {
            section,
            expected: end,
            actual: self.bytes.len(),
        })?;
        let (pairs, _) = body.as_chunks::<2>();
        let numbers = pairs
            .iter()
            .map(|&pair| u32::from(u16::from_le_bytes(pair)))
            .collect();
        Ok((numbers, end))
    }
}

/// The tree version and the index of the node count of a `PoE` 1 or `PoE` 2 header.
fn header(game: Game, reader: &Reader<'_>) -> Result<(String, usize), TreeUrlError> {
    match game {
        Game::Poe1 => {
            let id = reader.u16(6, "tree version")?;
            let version = POE1_VERSIONS
                .iter()
                .find(|(known, _)| *known == id)
                .ok_or(TreeUrlError::UnknownTreeVersion(u32::from(id)))?;
            Ok((version.1.to_owned(), 11))
        }
        Game::Poe2 => {
            let major = reader.u16(3, "tree version")?;
            let id = reader.u16(5, "tree version")?;
            let minor = POE2_MINORS
                .iter()
                .find(|(known, _)| *known == id)
                .ok_or(TreeUrlError::UnknownTreeVersion(u32::from(id)))?;
            Ok((format!("{major}_{}", minor.1), 10))
        }
    }
}

/// Decodes a poeplanner.com tree link of `game`. The class and the ascendancy are the two bytes
/// before the node count. Ascendancy nodes and mastery nodes are allocated nodes.
///
/// # Errors
///
/// Returns [`TreeUrlError`] if the link is not base64, is shorter than upstream reads, has an
/// unknown tree version, or ends inside a section.
pub fn decode_poeplanner_url(game: Game, url: &str) -> Result<PoePlannerTree, TreeUrlError> {
    let payload = url.trim().rsplit('/').next().unwrap_or_default();
    let bytes = decode_payload_bytes(payload)?;
    if bytes.len() < MIN_LENGTH {
        return Err(TreeUrlError::Truncated {
            section: "header",
            expected: MIN_LENGTH,
            actual: bytes.len(),
        });
    }
    let reader = Reader { bytes: &bytes };
    let (tree_version, count_index) = header(game, &reader)?;
    let (mut nodes, after_nodes) = reader.section(count_index, 1, "nodes")?;
    let (cluster, after_cluster) = reader.section(after_nodes, 1, "cluster nodes")?;
    let (ascendancy, after_ascendancy) = reader.section(after_cluster, 1, "ascendancy nodes")?;
    let (masteries, _) = reader.section(after_ascendancy, 2, "mastery effects")?;
    nodes.extend(ascendancy);
    let mastery_effects: Vec<(u32, u32)> = masteries
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[node, effect]| (node, effect))
        .collect();
    nodes.extend(mastery_effects.iter().map(|&(node, _)| node));
    Ok(PoePlannerTree {
        tree_version,
        decoded: DecodedTreeUrl {
            game,
            version: 0,
            class_id: reader.byte(count_index - 3, "class")?,
            ascend_class_id: reader.byte(count_index - 2, "ascendancy")?,
            secondary_ascend_class_id: 0,
            nodes,
            cluster_nodes: cluster
                .into_iter()
                .map(|id| id + CLUSTER_NODE_OFFSET)
                .collect(),
            mastery_effects,
        },
    })
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE;

    use super::*;

    /// A `PoE` 1 link: header, two nodes, a cluster node, an ascendancy node, and a mastery.
    fn poe1_link(version: u16) -> String {
        let mut bytes = vec![0, 0, 0, 0, 0, 0];
        bytes.extend(version.to_le_bytes());
        bytes.extend([1, 2, 0]);
        for section in [
            &[2_u16, 0x1234, 0x10][..],
            &[1, 5],
            &[1, 0x63],
            &[1, 0x200, 0x300],
        ] {
            bytes.extend(section.iter().flat_map(|number| number.to_le_bytes()));
        }
        format!("https://poeplanner.com/{}", URL_SAFE.encode(bytes))
    }

    #[test]
    fn a_poe1_link_reads_little_endian_sections_as_upstream() -> Result<(), TreeUrlError> {
        let tree = decode_poeplanner_url(Game::Poe1, &poe1_link(55))?;
        assert_eq!(tree.tree_version, "3_30");
        let decoded = tree.decoded;
        assert_eq!((decoded.class_id, decoded.ascend_class_id), (1, 2));
        assert_eq!(decoded.nodes, [0x1234, 0x10, 0x63, 0x200]);
        assert_eq!(decoded.cluster_nodes, [CLUSTER_NODE_OFFSET + 5]);
        assert_eq!(decoded.mastery_effects, [(0x200, 0x300)]);
        Ok(())
    }

    #[test]
    fn unknown_versions_and_short_links_are_errors() {
        assert_eq!(
            decode_poeplanner_url(Game::Poe1, &poe1_link(49)),
            Err(TreeUrlError::UnknownTreeVersion(49))
        );
        assert!(matches!(
            decode_poeplanner_url(Game::Poe1, "https://poeplanner.com/AAAA"),
            Err(TreeUrlError::Truncated { .. })
        ));
    }

    #[test]
    fn a_poe2_link_has_the_header_of_upstream_poe2() -> Result<(), TreeUrlError> {
        let mut bytes = vec![0, 0, 0, 0, 0];
        bytes.extend(31_u16.to_le_bytes());
        bytes.extend([4, 1, 0]);
        bytes.extend([0_u8; 8]);
        let tree = decode_poeplanner_url(Game::Poe2, &URL_SAFE.encode(bytes))?;
        assert_eq!(tree.tree_version, "0_24");
        assert_eq!(
            (tree.decoded.class_id, tree.decoded.ascend_class_id),
            (4, 1)
        );
        Ok(())
    }
}
