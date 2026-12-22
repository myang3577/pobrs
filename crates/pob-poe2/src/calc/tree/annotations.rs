//! Annotations of the active passive tree: instilled notables, timeless jewel conquests, jewel
//! radii, and the sockets that support threshold jewels.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_core::tree_annotations::{AnointedNode, JewelRadiusHighlight, PassiveTreeAnnotations};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::node_tooltip::socket_annotations;
use super::radius::socketed_radii;
use super::timeless::timeless_annotations;
use super::unconnected_nodes;
use super::{
    active_sockets, active_spec, allocated_node, inactive_weapon_set_nodes, tree_node_inc_totals,
    tree_slot_flags,
};
use crate::calc::config::ConfigView;
use crate::calc::items::{
    SlotUnlocks, allocated_name, enabled_lines, equipment_slot_available, item_socketed_jewel,
    slot_in_use,
};
use crate::calc::setup::active_item_set;
use crate::item::Item;
use crate::mod_parser::ModParser;

/// Returns the annotations of the active passive tree of a `PoE` 2 build.
///
/// Anointed nodes come from the gear of the active weapon set and the jewels in active tree
/// sockets, like in the calculation. Jewels over their `Limited to` count have no effect. A build
/// without a tree spec has no annotations.
#[must_use]
pub fn passive_tree_annotations(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    bundle: &GameDataBundle,
    parser: &ModParser,
) -> PassiveTreeAnnotations {
    let Some(spec) = active_spec(doc) else {
        return PassiveTreeAnnotations::default();
    };
    let skipped = inactive_weapon_set_nodes(doc, spec);
    let ignore_limits = ConfigView::new(doc.active_config())
        .flag("ignoreJewelLimits")
        .unwrap_or(false);
    let (active, _) = active_sockets(doc, spec, &skipped, ignore_limits, parser);
    let inc_totals = tree_node_inc_totals(tree, doc, spec, &skipped, parser);
    let (_, time_lost_radius_inc) = inc_totals;
    let slot_flags = tree_slot_flags(tree, doc, spec, &skipped, parser);
    let (threshold_sockets, radius_attributes) = socket_annotations(
        (doc, spec),
        (tree, bundle, parser),
        (&skipped, &active),
        inc_totals,
    );
    PassiveTreeAnnotations {
        class_start_paths: Vec::new(),
        anointed_nodes: anointed_nodes(doc, spec, (tree, bundle, parser), &active, slot_flags),
        timeless_nodes: timeless_annotations(doc, spec, (tree, bundle, parser), &active),
        jewel_radii: jewel_radii(
            doc,
            spec,
            (tree, bundle, parser),
            &active,
            time_lost_radius_inc,
        ),
        threshold_sockets,
        unconnected_nodes: unconnected_nodes(doc, tree, bundle, parser),
        radius_attributes,
    }
}

fn find_item(doc: &BuildDocument, id: u32) -> Option<&RawItem> {
    doc.items.iter().find(|item| item.id == id)
}

/// Nodes that `Allocates <name>` lines of the used items allocate, in item order. A node that
/// more than one line allocates is listed once, with the first source, like in the calculation.
fn anointed_nodes(
    doc: &BuildDocument,
    spec: &TreeSpec,
    (tree, bundle, parser): (&PassiveTreeData, &GameDataBundle, &ModParser),
    active: &BTreeSet<u32>,
    unlocks: SlotUnlocks,
) -> Vec<AnointedNode> {
    let gear = active_item_set(doc).into_iter().flat_map(|set| {
        let unlocks = SlotUnlocks {
            third_weapon_set: unlocks.third_weapon_set || set.weapon_set == 3,
            ..unlocks
        };
        set.slots.iter().filter_map(move |slot| {
            if !equipment_slot_available(&slot.name, unlocks) {
                return None;
            }
            let used = slot.item_id != 0 && slot_in_use(&slot.name, set.weapon_set);
            item_socketed_jewel(doc, set, slot, set.weapon_set, parser)
                .or(used.then_some(slot.item_id))
        })
    });
    let jewels = spec
        .sockets
        .iter()
        .filter(|(socket, _)| active.contains(socket))
        .map(|(_, item_id)| *item_id);
    let mut seen = BTreeSet::new();
    let mut anointed = Vec::new();
    for raw in gear.chain(jewels).filter_map(|id| find_item(doc, id)) {
        let lines = enabled_lines(raw, bundle, parser);
        let nodes: Vec<_> = lines
            .iter()
            .filter_map(|text| allocated_node(tree, allocated_name(text)?))
            .filter(|node| seen.insert(node.id))
            .collect();
        if nodes.is_empty() {
            continue;
        }
        let source = Item::from_raw_item(raw, None, parser).name;
        anointed.extend(nodes.into_iter().map(|node| AnointedNode {
            node_id: node.id,
            name: node.name.clone(),
            source: source.clone(),
        }));
    }
    anointed
}

/// Radius rings of the jewels in active sockets, in socket order.
fn jewel_radii(
    doc: &BuildDocument,
    spec: &TreeSpec,
    (tree, bundle, parser): (&PassiveTreeData, &GameDataBundle, &ModParser),
    active: &BTreeSet<u32>,
    time_lost_radius_inc: f64,
) -> Vec<JewelRadiusHighlight> {
    socketed_radii(
        doc,
        spec,
        (tree, bundle, parser),
        active,
        time_lost_radius_inc,
    )
    .into_iter()
    .filter_map(|jewel| {
        let entry = bundle.jewel_radii.get(jewel.radius)?;
        let mut affected_nodes: Vec<u32> = jewel.nodes.into_iter().collect();
        affected_nodes.sort_unstable();
        Some(JewelRadiusHighlight {
            socket_id: jewel.socket,
            item_name: Item::from_raw_item(find_item(doc, jewel.item_id)?, None, parser).name,
            inner_radius: entry.inner,
            outer_radius: entry.outer,
            increased: entry.is_increased(),
            affected_nodes,
        })
    })
    .collect()
}
