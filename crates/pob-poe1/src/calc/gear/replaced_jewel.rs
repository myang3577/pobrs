//! A jewel that takes the place of the jewel of a tree socket in one calculation, as upstream's
//! `calcFunc({ repSlotName, repItem })` does for a jewel slot.

use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};

use super::find_item;
use crate::item::{ItemBases, ParsedItem};
use crate::mod_parser::ModParser;

/// A jewel in place of the jewel of tree socket `socket`. Only the item changes: the cluster
/// subgraph and the conquered passives keep the jewel of the spec, because upstream builds them
/// with the spec (`PassiveSpec:BuildClusterJewelGraphs` and `BuildAllDependsAndPaths`).
#[derive(Debug, Clone, Copy)]
pub struct ReplacedJewel<'a> {
    /// Node ID of the socket.
    pub socket: u32,
    /// The jewel. Its ID must not be the ID of another item of the build.
    pub item: &'a RawItem,
}

/// The jewel of the spec in the socket of `replaced`, if the spec allocates the socket.
pub(in crate::calc) fn spec_jewel(
    doc: &BuildDocument,
    spec: &TreeSpec,
    replaced: ReplacedJewel<'_>,
    options: &ItemBases,
    parser: &ModParser,
) -> Option<ParsedItem> {
    if !spec.nodes.contains(&replaced.socket) {
        return None;
    }
    let raw = find_item(doc, *spec.sockets.get(&replaced.socket)?)?;
    Some(ParsedItem::from_raw_item(raw, options, parser))
}

/// The jewels that the tree of the spec uses, in socket order: `jewels`, with `original` in place
/// of the jewel of `socket`. The socket has no jewel when `original` is `None`.
pub(in crate::calc) fn spec_jewels<'a>(
    jewels: &[(u32, &'a ParsedItem)],
    socket: u32,
    original: Option<&'a ParsedItem>,
) -> Vec<(u32, &'a ParsedItem)> {
    let others = jewels.iter().copied().filter(|(id, _)| *id != socket);
    let mut spec: Vec<_> = others.chain(original.map(|item| (socket, item))).collect();
    spec.sort_by_key(|(id, _)| *id);
    spec
}
