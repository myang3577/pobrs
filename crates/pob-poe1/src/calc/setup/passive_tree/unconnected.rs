//! The nodes that jewels let a spec allocate without a path to them: Intuitive Leap, Thread of
//! Hope, and Impossible Escape (`PassiveSpec.lua` `intuitiveLeapLikesAffecting`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{Mod, ModValue};
use pob_core::tree_annotations::UnconnectedNodes;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::super::active_spec;
use super::annotations::used_items;
use super::jewel_radius::{TreeGeometry, jewel_ring};
use crate::calc::gear::{self, SlotItem};
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// The nodes that the jewels in the allocated sockets of the active spec of `doc` let it allocate
/// without a path, by socket in socket id order.
#[must_use]
pub fn unconnected_nodes(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<UnconnectedNodes> {
    active_spec(doc).map_or_default(|spec| {
        let items = used_items(doc, spec, tree, data, parser);
        jewel_unconnected_nodes(&items, (data, tree), &TreeGeometry::new(tree), parser)
    })
}

/// The nodes that the jewels of `items` let the spec allocate without a path, by socket in socket
/// id order.
pub(super) fn jewel_unconnected_nodes(
    items: &[(SlotItem, ParsedItem, Vec<Mod>)],
    (data, tree): (&GameDataBundle, &PassiveTreeData),
    geometry: &TreeGeometry,
    parser: &ModParser,
) -> Vec<UnconnectedNodes> {
    let mut sockets: Vec<UnconnectedNodes> = items
        .iter()
        .filter_map(|(slot, parsed, mods)| {
            let socket = slot.slot.strip_prefix("Jewel ")?.parse().ok()?;
            let node_ids = jewel_nodes(socket, parsed, mods, (data, tree), geometry, parser);
            (!node_ids.is_empty()).then_some(UnconnectedNodes {
                holders: vec![socket],
                node_ids,
            })
        })
        .collect();
    sockets.sort_by(|a, b| a.holders.cmp(&b.holders));
    sockets
}

/// The nodes that the jewel `parsed` with modifiers `mods` in `socket` lets the spec allocate
/// without a path, in ascending order.
fn jewel_nodes(
    socket: u32,
    parsed: &ParsedItem,
    mods: &[Mod],
    (data, tree): (&GameDataBundle, &PassiveTreeData),
    geometry: &TreeGeometry,
    parser: &ModParser,
) -> Vec<u32> {
    let lines = gear::active_item_lines(parsed, parser);
    let Some(ring) = parsed
        .jewel_radius_label
        .as_deref()
        .and_then(|label| jewel_ring(data, tree, label, &lines))
    else {
        return Vec::new();
    };
    let keystone_only = has_jewel_flag(mods, "intuitiveLeapKeystoneOnly");
    let mut nodes = Vec::new();
    if has_jewel_flag(mods, "intuitiveLeapLike") {
        nodes.extend(
            geometry
                .nodes_in_radius(tree, socket, ring)
                .into_iter()
                .filter(|&id| {
                    allows_unconnected(tree, id)
                        && (!keystone_only
                            || tree
                                .node(id)
                                .is_some_and(|node| node.kind == NodeKind::Keystone))
                }),
        );
    }
    for keystone in impossible_escape_keystones(mods, tree) {
        nodes.extend(
            geometry
                .nodes_in_radius(tree, keystone, ring)
                .into_iter()
                .filter(|&id| allows_unconnected(tree, id)),
        );
    }
    nodes.sort_unstable();
    nodes.dedup();
    nodes
}

/// Whether a jewel can let the spec allocate node `id` without a path: no class start, socket, or
/// ascendancy node.
fn allows_unconnected(tree: &PassiveTreeData, id: u32) -> bool {
    tree.node(id).is_some_and(|node| {
        node.ascendancy_name.is_none()
            && !matches!(node.kind, NodeKind::ClassStart | NodeKind::JewelSocket)
    })
}

/// Whether the jewel modifiers `mods` set the `jewelData` flag `key`.
fn has_jewel_flag(mods: &[Mod], key: &str) -> bool {
    mods.iter().any(|m| {
        m.name == "JewelData"
            && matches!(&m.value, ModValue::ListEntry(entry)
                if entry.get("key") == Some(&ModValue::Text(key.to_owned()))
                    && entry.get("value") == Some(&ModValue::Bool(true)))
    })
}

/// The keystones in whose radius Impossible Escape lets the spec allocate nodes, by name in any
/// case (`tree.keystoneMap`).
fn impossible_escape_keystones<'a>(
    mods: &'a [Mod],
    tree: &'a PassiveTreeData,
) -> impl Iterator<Item = u32> + 'a {
    mods.iter()
        .filter(|m| m.name == "ImpossibleEscapeKeystones")
        .filter_map(|m| match &m.value {
            ModValue::ListEntry(entry) => match entry.get("key") {
                Some(ModValue::Text(name)) => Some(name.to_lowercase()),
                _ => None,
            },
            _ => None,
        })
        .filter_map(|name| {
            tree.nodes
                .iter()
                .find(|node| node.kind == NodeKind::Keystone && node.name.to_lowercase() == name)
                .map(|node| node.id)
        })
}
