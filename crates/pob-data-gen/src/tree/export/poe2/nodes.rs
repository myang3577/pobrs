//! Builds graph passives and image-only masteries from the GGG nodes.

use std::collections::BTreeMap;

use pob_core::item::escape_ggg_string;

use super::super::super::{NodeKind, NodeOverlay, TreeImageNode, TreeNode};
use super::super::graph::{self, Graph, nonempty};
use super::choices;
use super::connections::{connections, unlock_nodes};
use super::source::{Node, SourceTree};
use super::{node_id, stats};

pub(super) fn build_nodes(
    source: &SourceTree,
    ascendancies: &BTreeMap<&str, &str>,
) -> Result<(Vec<TreeNode>, Vec<TreeImageNode>), String> {
    let mut graph = Graph::default();
    let mut images = BTreeMap::new();
    let mut switches = choices::switch_options(source)?;
    for (key, raw) in &source.nodes {
        let variants = choices::variants(source, raw, key)?;
        let Some(string_id) = &raw.id else { continue };
        let id = node_id(key)?;
        let requirement = choices::requirement(source, raw, string_id)?;
        let unlock = unlock_nodes(source, raw, requirement);
        if raw.flags.mastery.enabled() {
            if let Some(image) = &raw.active_effect_image {
                images.insert(
                    id,
                    TreeImageNode {
                        id,
                        group_id: raw.group,
                        orbit: raw.orbit,
                        orbit_index: raw.orbit_index,
                        image: image.clone(),
                        unlock_nodes: unlock,
                    },
                );
            }
            continue;
        }
        let mut node = build_node(source, ascendancies, id, raw, string_id, unlock)?;
        node.variant_requirement = requirement;
        node.variants = variants;
        node.options = switches.remove(&id).unwrap_or_default();
        graph.insert(node, false);
    }
    Ok((graph.finish(), images.into_values().collect()))
}

fn build_node(
    source: &SourceTree,
    ascendancies: &BTreeMap<&str, &str>,
    id: u32,
    raw: &Node,
    string_id: &str,
    unlock: Vec<u32>,
) -> Result<TreeNode, String> {
    let name = raw
        .name
        .as_deref()
        .ok_or_else(|| format!("node {id} has no name"))?;
    let mut node = graph::node(id, escape_ggg_string(name), kind(raw));
    node.ascendancy_name = raw
        .ascendancy_id
        .as_deref()
        .and_then(|id| ascendancies.get(id))
        .map(|name| (*name).to_owned());
    node.group_id = Some(raw.group);
    node.orbit = Some(raw.orbit);
    node.orbit_index = Some(raw.orbit_index);
    let edges = connections(source, raw)?;
    node.out_edges = edges.out;
    node.connection_orbits = edges.orbits;
    node.stats = stats(&raw.stats);
    node.multiple_choice_option = raw.flags.multiple_choice_option.enabled();
    node.contain_jewel_socket = raw.ascendancy_id.is_some() && raw.flags.jewel_socket.enabled();
    node.icon = nonempty(raw.icon.clone());
    node.active_effect_image = nonempty(raw.active_effect_image.clone());
    node.flavor_text = flavor_text(&raw.flavour_text);
    node.string_id = nonempty(Some(string_id.to_owned()));
    node.free_allocate = raw.flags.free.enabled();
    node.unlock_nodes = unlock;
    let constraint_ascendancy = raw
        .unlock_constraint
        .as_ref()
        .and_then(|constraint| constraint.ascendancy.as_deref())
        .filter(|_| !node.unlock_nodes.is_empty());
    node.unlock_ascendancy = constraint_ascendancy
        .and_then(|id| ascendancies.get(id))
        .map(|name| (*name).to_owned());
    node.connection_art = constraint_ascendancy.map(|_| "CharacterPlanned".to_owned());
    node.node_overlay = overlay(raw, constraint_ascendancy.is_some());
    Ok(node)
}

fn flavor_text(lines: &[String]) -> Vec<String> {
    let text = lines.join("\n").replace("\r\n", "\n");
    let text = text.strip_suffix('\n').unwrap_or(&text);
    if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n').map(str::to_owned).collect()
    }
}

fn kind(raw: &Node) -> NodeKind {
    if !raw.class_start_index.is_empty() {
        NodeKind::ClassStart
    } else if raw.flags.ascendancy_start.enabled() {
        NodeKind::AscendancyStart
    } else if raw.flags.jewel_socket.enabled() && raw.ascendancy_id.is_none() {
        NodeKind::JewelSocket
    } else if raw.flags.keystone.enabled() {
        NodeKind::Keystone
    } else if raw.flags.notable.enabled() {
        NodeKind::Notable
    } else {
        NodeKind::Normal
    }
}

fn overlay(node: &Node, oracle: bool) -> Option<NodeOverlay> {
    let prefix = if oracle {
        "OracleFrame"
    } else if node.ascendancy_id.is_some() {
        if node.flags.jewel_socket.enabled() {
            return Some(NodeOverlay {
                alloc: "JewelSocketAltActive".to_owned(),
                path: "JewelSocketAltCanAllocate".to_owned(),
                unalloc: "JewelSocketAltNormal".to_owned(),
            });
        }
        if node.flags.notable.enabled() {
            "AscendancyFrameNotable"
        } else {
            "AscendancyFrameNormal"
        }
    } else if node.flags.blighted.enabled() {
        "BlightedNotableFrame"
    } else {
        return None;
    };
    Some(NodeOverlay {
        alloc: format!("{prefix}Allocated"),
        path: format!("{prefix}CanAllocate"),
        unalloc: format!("{prefix}Unallocated"),
    })
}
