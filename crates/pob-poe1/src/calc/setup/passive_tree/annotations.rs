//! Annotations of the active passive tree: anointed nodes, timeless jewel changes, and jewel
//! radii.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::tree_annotations::{AnointedNode, JewelRadiusHighlight, PassiveTreeAnnotations};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::super::{active_spec, find_class, usable_items};
use super::radius_geometry::{TreeGeometry, jewel_ring};
use super::timeless::Conquests;
use crate::calc::config::Config;
use crate::calc::{cluster, gear};
use crate::item::ParseOptions;

/// Returns the annotations of the active passive tree of a `PoE` 1 build.
///
/// The items are those that the calculation uses. A build without a tree spec has no
/// annotations, and a class that is not in the tree gives no anointed nodes.
#[must_use]
pub fn passive_tree_annotations(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> PassiveTreeAnnotations {
    let Some(spec) = active_spec(doc) else {
        return PassiveTreeAnnotations::default();
    };
    let options = ParseOptions {
        bases: gear::item_bases(data),
        ..ParseOptions::default()
    };
    let ignore_jewel_limits = Config::from_document(doc).flag("ignoreJewelLimits");
    let items = usable_items(doc, spec, tree, data, &options, ignore_jewel_limits);
    let anointed_nodes = find_class(tree, spec, doc).map_or_default(|class| {
        let parsed = items.iter().map(|(_, parsed, _)| parsed);
        let mut seen = BTreeSet::new();
        // Like the calculation, a node that more than one line grants counts once.
        cluster::granted_with_sources(tree, &class.name, parsed)
            .into_iter()
            .filter(|(node, _)| seen.insert(node.id))
            .map(|(node, source)| AnointedNode {
                node_id: node.id,
                name: node.name.clone(),
                source,
            })
            .collect()
    });
    let conquests = Conquests::collect(doc, spec, tree, &options, ignore_jewel_limits);
    PassiveTreeAnnotations {
        anointed_nodes,
        timeless_nodes: conquests.annotations(data, tree, spec),
        jewel_radii: jewel_radii(doc, spec, tree, &options, ignore_jewel_limits),
    }
}

/// Radius rings of the jewels in allocated sockets that have a radius, in socket order.
fn jewel_radii(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    options: &ParseOptions,
    ignore_jewel_limits: bool,
) -> Vec<JewelRadiusHighlight> {
    let geometry = TreeGeometry::new(tree);
    let mut jewels = gear::socketed_jewels(doc, spec, options, ignore_jewel_limits);
    jewels.sort_by_key(|(socket, _)| *socket);
    jewels
        .into_iter()
        .filter(|(socket, _)| geometry.has_radius(*socket))
        .filter_map(|(socket, parsed)| {
            let lines = gear::active_item_lines(&parsed);
            let ring = jewel_ring(parsed.jewel_radius_label.as_deref()?, &lines)?;
            let mut affected_nodes: Vec<u32> = geometry
                .nodes_in_radius(tree, socket, ring)
                .into_iter()
                .collect();
            affected_nodes.sort_unstable();
            Some(JewelRadiusHighlight {
                socket_id: socket,
                item_name: parsed.name,
                inner_radius: ring.0,
                outer_radius: ring.1,
                affected_nodes,
            })
        })
        .collect()
}
