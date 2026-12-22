//! Annotations of the active passive tree: anointed nodes, timeless jewel changes, jewel radii,
//! the sockets that support threshold jewels, and the nodes that jewels let the spec allocate
//! without a path.

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::{Mod, StoreState};
use pob_core::tree_annotations::{
    AnointedNode, ClassStartPath, JewelRadiusHighlight, PassiveTreeAnnotations,
};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::super::active_spec;
use super::super::character::find_class;
use super::super::items::{split_personality_sockets, usable_items};
use super::jewel_radius::{TreeGeometry, jewel_ring};
use super::node_mods::final_node_mods;
use super::node_tooltip::threshold_sockets;
use super::radius::RadiusJewels;
use super::timeless::Conquests;
use super::unconnected::jewel_unconnected_nodes;
use crate::calc::cluster::{ClusterJewels, class_start_id, path_to_class_start, subgraph_links};
use crate::calc::config::Config;
use crate::calc::error::CalcError;
use crate::calc::gear::SlotItem;
use crate::calc::{cluster, gear};
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// Returns the annotations of the active passive tree of a `PoE` 1 build.
///
/// The items are those that the calculation uses. A build without a tree spec has no
/// annotations, and a class that is not in the tree gives no anointed nodes.
///
/// # Errors
///
/// Returns an error when the lookup table of a timeless jewel cannot be read.
pub fn passive_tree_annotations(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Result<PassiveTreeAnnotations, CalcError> {
    let Some(spec) = active_spec(doc) else {
        return Ok(PassiveTreeAnnotations::default());
    };
    let items = used_items(doc, spec, tree, data, parser);
    let class = find_class(tree, spec, doc).ok();
    let node_index = OnceCell::new();
    let parsed = || items.iter().map(|(_, parsed, _)| parsed);
    let granted = class.map_or_default(|class| {
        cluster::granted_with_sources(&node_index, tree, &class.name, parsed(), parser)
    });
    let mut seen = BTreeSet::new();
    // Like the calculation, a node that more than one line grants counts once.
    let anointed_nodes = granted
        .iter()
        .filter(|(node, _)| seen.insert(node.id))
        .map(|(node, source)| AnointedNode {
            node_id: node.id,
            name: node.name.clone(),
            source: source.clone(),
        })
        .collect();
    let jewels = gear::jewels_from_entries(&items);
    let class_start = class.and_then(|class| class_start_id(tree, class));
    let geometry = OnceCell::new();
    let conquests =
        Conquests::collect(&jewels, tree, (data, parser), spec, class_start, &geometry)?;
    let granted_nodes: Vec<_> = granted.iter().map(|(node, _)| *node).collect();
    let mut radius = RadiusJewels::collect(
        &jewels,
        spec,
        (data, tree),
        &geometry,
        &granted_nodes,
        parser,
    );
    // No high-precision modifier is an attribute, so the default state rounds like the calculation.
    let final_mods: HashMap<u32, Vec<Mod>> = final_node_mods(
        (tree, spec),
        &mut radius,
        (&conquests, data, parser),
        &StoreState::default(),
    )
    .into_iter()
    .map(|(node, _, mods)| (node.id, mods))
    .collect();
    let geometry = geometry.get_or_init(|| TreeGeometry::new(tree));
    Ok(PassiveTreeAnnotations {
        anointed_nodes,
        timeless_nodes: conquests.annotations(data, tree, spec),
        class_start_paths: class_start
            .map_or_default(|start| class_start_paths(tree, spec, start, &items, parser)),
        jewel_radii: jewel_radii(&jewels, (data, tree), geometry, parser),
        threshold_sockets: threshold_sockets(
            (tree, spec),
            geometry,
            &final_mods,
            (&conquests, data, parser),
        ),
        unconnected_nodes: jewel_unconnected_nodes(&items, (data, tree), geometry, parser),
        radius_attributes: radius.attributes(),
    })
}

/// The items that the calculation of `spec`, a spec of `doc`, uses.
pub(super) fn used_items(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<(SlotItem, ParsedItem, Vec<Mod>)> {
    let options = gear::item_bases(data);
    let config = Config::new(doc.active_config());
    usable_items(doc, spec, tree, data, (&options, &config, parser), None).entries
}

/// Paths from the allocated jewel sockets of `spec` to the class start `start`, by socket id.
fn class_start_paths(
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    start: u32,
    items: &[(SlotItem, ParsedItem, Vec<Mod>)],
    parser: &ModParser,
) -> Vec<ClassStartPath> {
    let allocated: HashSet<u32> = spec.nodes.iter().copied().collect();
    let links = subgraph_links(&ClusterJewels::new(
        &gear::jewels_from_entries(items),
        parser,
    ));
    let scaled = split_personality_sockets(items);
    let sockets: BTreeSet<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|id| {
            let is_tree_socket = tree
                .node(*id)
                .is_some_and(|node| node.kind == NodeKind::JewelSocket);
            is_tree_socket || spec.sockets.contains_key(id)
        })
        .collect();
    sockets
        .into_iter()
        .filter_map(|socket_id| {
            let mut nodes = path_to_class_start(tree, &links, &allocated, start, socket_id)?;
            let distance = u32::try_from(nodes.len() - 1).ok()?;
            nodes.push(start);
            Some(ClassStartPath {
                socket_id,
                distance,
                scales_jewel: scaled.contains(&socket_id),
                nodes,
            })
        })
        .collect()
}

/// Radius rings of the `jewels` in allocated sockets that have a radius. The jewels come in
/// socket order.
fn jewel_radii(
    jewels: &[(u32, &ParsedItem)],
    (data, tree): (&GameDataBundle, &PassiveTreeData),
    geometry: &TreeGeometry,
    parser: &ModParser,
) -> Vec<JewelRadiusHighlight> {
    jewels
        .iter()
        .filter(|(socket, _)| geometry.has_radius(*socket))
        .filter_map(|&(socket, parsed)| {
            let lines = gear::active_item_lines(parsed, parser);
            let ring = jewel_ring(data, tree, parsed.jewel_radius_label.as_deref()?, &lines)?;
            let mut affected_nodes: Vec<u32> = geometry
                .nodes_in_radius(tree, socket, ring)
                .into_iter()
                .collect();
            affected_nodes.sort_unstable();
            Some(JewelRadiusHighlight {
                socket_id: socket,
                item_name: parsed.name.clone(),
                inner_radius: ring.0,
                outer_radius: ring.1,
                increased: false,
                affected_nodes,
            })
        })
        .collect()
}
