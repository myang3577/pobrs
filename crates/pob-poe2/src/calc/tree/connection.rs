//! Allocated nodes without a path to a start node (`PassiveSpec:BuildAllDependsAndPaths`).

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::ModValue;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::geometry::TreeGeometry;
use super::radius::{RadiusLine, active_jewels, item_radius};
use super::switched_node;
use crate::calc::items::enabled_lines;
use crate::mod_parser::parse_mod;

/// What a jewel lets the spec allocate without a connection to the tree.
enum Unconnected {
    /// `Passives in Radius can be Allocated without being connected to your tree`: the nodes in
    /// the radius of the socket.
    Socket(u32, usize),
    /// `Passives in Radius of <keystone> can be Allocated without being connected to your tree`:
    /// the nodes in the radius of the keystone, by its name in lower case.
    Keystone(String, usize),
}

/// Allocated nodes of `spec`, a spec of `doc`, that upstream unallocates when it loads the spec:
/// the nodes without a path to `starts` through allocated nodes, that no jewel in an allocated
/// socket lets the spec allocate without a connection. `starts` are the start nodes of the class
/// and the ascendancy of the spec, and its allocated start nodes. A node of a weapon set has a path
/// through main nodes and nodes of its set, a main node through main nodes only
/// (`PassiveSpec:CanPathThroughAllocMode`). Free nodes and nodes that the tree does not have stay.
#[must_use]
pub fn disconnected_nodes(
    doc: &BuildDocument,
    spec: &TreeSpec,
    (tree, data): (&PassiveTreeData, &GameDataBundle),
    starts: &[u32],
) -> BTreeSet<u32> {
    let mut unconnected = without_path(spec, tree, starts);
    unconnected.retain(|&id| tree.node(id).is_some_and(|node| !node.free_allocate));
    if unconnected.is_empty() {
        return unconnected;
    }
    // Other class starts are roots only when the build has a node that needs them.
    let alternate = alternate_class_starts(doc, spec, tree);
    if !alternate.is_empty() {
        let roots: Vec<u32> = starts.iter().copied().chain(alternate).collect();
        let linked = without_path(spec, tree, &roots);
        unconnected.retain(|id| linked.contains(id));
    }
    let supports = unconnected_supports(doc, spec, data);
    if supports.is_empty() {
        return unconnected;
    }
    let geometry = TreeGeometry::new(tree);
    let keystones: Vec<(String, u32)> = tree
        .nodes
        .iter()
        .filter(|node| node.kind == NodeKind::Keystone)
        .map(|node| (node.name.to_lowercase(), node.id))
        .collect();
    let supported = |id: u32| {
        let kind = tree.node(id).map(|node| node.kind);
        supports.iter().any(|support| match support {
            Unconnected::Socket(socket, radius) => {
                id != *socket
                    && kind != Some(NodeKind::Mastery)
                    && geometry.within(data, *socket, *radius, id)
            }
            Unconnected::Keystone(name, radius) => {
                kind != Some(NodeKind::JewelSocket)
                    && keystones.iter().any(|(keystone, centre)| {
                        keystone == name
                            && *centre != id
                            && geometry.within(data, *centre, *radius, id)
                    })
            }
        })
    };
    unconnected.retain(|&id| !supported(id));
    unconnected
}

/// Allocated nodes of `spec` without a path to `roots`.
fn without_path(spec: &TreeSpec, tree: &PassiveTreeData, roots: &[u32]) -> BTreeSet<u32> {
    let in_set = |id: &u32, set: u32| {
        spec.weapon_sets
            .get(&set)
            .is_some_and(|nodes| nodes.contains(id))
    };
    let main: Vec<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|id| !spec.weapon_sets.values().any(|nodes| nodes.contains(id)))
        .collect();
    let mut linked: BTreeSet<u32> = tree
        .validate_allocated_from_roots_with(roots, &main, |id| tree.neighbors(id))
        .into_iter()
        .collect();
    for &set in spec.weapon_sets.keys() {
        let allowed: Vec<u32> = spec
            .nodes
            .iter()
            .copied()
            .filter(|id| main.contains(id) || in_set(id, set))
            .collect();
        let reached =
            tree.validate_allocated_from_roots_with(roots, &allowed, |id| tree.neighbors(id));
        linked.extend(reached.into_iter().filter(|id| in_set(id, set)));
    }
    spec.nodes
        .iter()
        .copied()
        .filter(|id| !linked.contains(id) && !roots.contains(id))
        .collect()
}

/// Start nodes of the classes whose starting point the allocated nodes let the spec allocate
/// from (`AlternateClassStart`).
fn alternate_class_starts(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
) -> Vec<u32> {
    let names: Vec<String> = spec
        .nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .flat_map(|node| switched_node(doc, node).stats.clone())
        .flat_map(|line| parse_mod(&line).mods)
        .filter(|m| m.name == "AlternateClassStart")
        .filter_map(|m| match m.value {
            ModValue::Text(name) => Some(name),
            _ => None,
        })
        .collect();
    tree.classes
        .iter()
        .filter(|class| names.contains(&class.name))
        .filter_map(|class| class.start_node)
        .collect()
}

/// What the jewels in the allocated sockets of `spec` let it allocate without a connection.
fn unconnected_supports(
    doc: &BuildDocument,
    spec: &TreeSpec,
    data: &GameDataBundle,
) -> Vec<Unconnected> {
    let allocated: BTreeSet<u32> = spec.nodes.iter().copied().collect();
    let mut supports = Vec::new();
    for (socket, raw) in active_jewels(doc, spec, &allocated) {
        let lines = enabled_lines(raw, data);
        let radius_lines: Vec<RadiusLine> = lines
            .iter()
            .filter_map(|line| RadiusLine::parse(line))
            .collect();
        let Some(radius) = item_radius(raw, &radius_lines) else {
            continue;
        };
        for m in lines.iter().flat_map(|line| parse_mod(line).mods) {
            let ModValue::ListEntry(entry) = &m.value else {
                continue;
            };
            if m.name != "JewelData" {
                continue;
            }
            match (entry.get("key"), entry.get("value")) {
                (Some(ModValue::Text(key)), _) if key == "intuitiveLeapLike" => {
                    supports.push(Unconnected::Socket(socket, radius));
                }
                (Some(ModValue::Text(key)), Some(ModValue::Text(name)))
                    if key == "fromNothingKeystone" =>
                {
                    supports.push(Unconnected::Keystone(name.to_lowercase(), radius));
                }
                _ => {}
            }
        }
    }
    supports
}
