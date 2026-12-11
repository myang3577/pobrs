//! Annotations of the active passive tree: anointed nodes, timeless jewel changes, and jewel
//! radii.

use std::cell::OnceCell;
use std::collections::BTreeSet;

use pob_core::build_xml::BuildDocument;
use pob_core::tree_annotations::{AnointedNode, JewelRadiusHighlight, PassiveTreeAnnotations};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::super::items::usable_items;
use super::super::{active_spec, find_class};
use super::radius_geometry::{TreeGeometry, jewel_ring};
use super::timeless::Conquests;
use crate::calc::cluster::class_start_id;
use crate::calc::config::Config;
use crate::calc::error::CalcError;
use crate::calc::{cluster, gear};
use crate::item::ParsedItem;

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
) -> Result<PassiveTreeAnnotations, CalcError> {
    let Some(spec) = active_spec(doc) else {
        return Ok(PassiveTreeAnnotations::default());
    };
    let options = gear::item_bases(data);
    let ignore_jewel_limits = Config::new(doc.active_config()).flag("ignoreJewelLimits");
    let items = usable_items(doc, spec, tree, data, &options, ignore_jewel_limits);
    let class = find_class(tree, spec, doc).ok();
    let anointed_nodes = class.map_or_default(|class| {
        let parsed = items.iter().map(|(_, parsed, _)| parsed);
        let mut seen = BTreeSet::new();
        // Like the calculation, a node that more than one line grants counts once.
        cluster::granted_with_sources(&OnceCell::new(), tree, &class.name, parsed)
            .into_iter()
            .filter(|(node, _)| seen.insert(node.id))
            .map(|(node, source)| AnointedNode {
                node_id: node.id,
                name: node.name.clone(),
                source,
            })
            .collect()
    });
    let jewels = gear::jewels_from_entries(&items);
    let class_start = class.and_then(|class| class_start_id(tree, class));
    let geometry = OnceCell::new();
    let conquests = Conquests::collect(&jewels, tree, data, spec, class_start, &geometry)?;
    Ok(PassiveTreeAnnotations {
        anointed_nodes,
        timeless_nodes: conquests.annotations(data, tree, spec),
        jewel_radii: jewel_radii(
            &jewels,
            tree,
            geometry.get_or_init(|| TreeGeometry::new(tree)),
        ),
    })
}

/// Radius rings of the `jewels` in allocated sockets that have a radius. The jewels come in
/// socket order.
fn jewel_radii(
    jewels: &[(u32, &ParsedItem)],
    tree: &PassiveTreeData,
    geometry: &TreeGeometry,
) -> Vec<JewelRadiusHighlight> {
    jewels
        .iter()
        .filter(|(socket, _)| geometry.has_radius(*socket))
        .filter_map(|&(socket, parsed)| {
            let lines = gear::active_item_lines(parsed);
            let ring = jewel_ring(parsed.jewel_radius_label.as_deref()?, &lines)?;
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
                affected_nodes,
            })
        })
        .collect()
}
