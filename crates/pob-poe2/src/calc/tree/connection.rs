//! Allocated nodes without a path to a start node (`PassiveSpec:BuildAllDependsAndPaths`), and
//! the nodes that jewels let a spec allocate without a path.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_core::mod_db::{Mod, ModValue};
use pob_core::tree_annotations::UnconnectedNodes;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::geometry::TreeGeometry;
use super::radius::{RadiusLine, active_jewels, item_radius};
use super::{active_spec, switched_node};
use crate::calc::items::enabled_lines;
use crate::mod_parser::ModParser;

/// What a jewel lets the spec allocate without a connection to the tree.
enum Unconnected {
    /// `Passives in Radius can be Allocated without being connected to your tree`: the nodes in
    /// the radius of the socket.
    Socket(u32, usize),
    /// `Passives in Radius of <keystone> can be Allocated without being connected to your tree`:
    /// the nodes in the radius of the keystone, by its name in lower case, of the jewel in the
    /// socket.
    Keystone(u32, String, usize),
}

impl Unconnected {
    /// The socket of the jewel.
    const fn socket(&self) -> u32 {
        match self {
            Self::Socket(socket, _) | Self::Keystone(socket, ..) => *socket,
        }
    }

    /// Whether the jewel lets the spec allocate node `id` of `kind` without a connection.
    /// `keystones` are the keystones of the tree, by name in lower case.
    fn covers(
        &self,
        (id, kind): (u32, Option<NodeKind>),
        (geometry, data): (&TreeGeometry, &GameDataBundle),
        keystones: &[(String, u32)],
    ) -> bool {
        match self {
            Self::Socket(socket, radius) => {
                id != *socket
                    && kind != Some(NodeKind::Mastery)
                    && geometry.within(data, *socket, *radius, id)
            }
            Self::Keystone(_, name, radius) => {
                kind != Some(NodeKind::JewelSocket)
                    && keystones.iter().any(|(keystone, center)| {
                        keystone == name
                            && *center != id
                            && geometry.within(data, *center, *radius, id)
                    })
            }
        }
    }
}

/// A jewel in an allocated socket: the socket, the item, and its enabled lines.
type Jewel<'a> = (u32, &'a RawItem, Vec<String>);

/// `AllocateFromNodeRadius` of an allocated ascendancy node (Entwined Realities): nodes of the
/// `to` kinds in the radius of any keystone of the tree. Like upstream, the keystone need not be
/// allocated, although the stat text says so.
struct KeystoneRadius {
    radius: usize,
    to: Vec<NodeKind>,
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
    (tree, data, parser): (&PassiveTreeData, &GameDataBundle, &ModParser),
    starts: &[u32],
) -> BTreeSet<u32> {
    let mut unconnected = without_path(spec, tree, starts);
    unconnected.retain(|&id| tree.node(id).is_some_and(|node| !node.free_allocate));
    if unconnected.is_empty() {
        return unconnected;
    }
    let allocated: BTreeSet<u32> = spec.nodes.iter().copied().collect();
    let jewels: Vec<Jewel<'_>> = active_jewels(doc, spec, &allocated)
        .map(|(socket, raw)| (socket, raw, enabled_lines(raw, data, parser)))
        .collect();
    // Other class starts are roots only when the build has a node that needs them.
    let alternate = alternate_class_starts(doc, spec, tree, &jewels, parser);
    if !alternate.is_empty() {
        let roots: Vec<u32> = starts.iter().copied().chain(alternate).collect();
        let linked = without_path(spec, tree, &roots);
        unconnected.retain(|id| linked.contains(id));
    }
    let supports = unconnected_supports(&jewels, data, parser);
    let keystone_radii = keystone_radii(doc, spec, tree, parser);
    if supports.is_empty() && keystone_radii.is_empty() {
        return unconnected;
    }
    let geometry = TreeGeometry::new(tree);
    let keystones = keystones(tree);
    let in_keystone_radius = |id: u32, radius: usize| {
        keystones
            .iter()
            .any(|(_, center)| *center != id && geometry.within(data, *center, radius, id))
    };
    let supported = |id: u32| {
        let kind = tree.node(id).map(|node| node.kind);
        let from_keystones = keystone_radii.iter().any(|entry| {
            kind.is_some_and(|kind| entry.to.contains(&kind))
                && in_keystone_radius(id, entry.radius)
        });
        from_keystones
            || supports
                .iter()
                .any(|support| support.covers((id, kind), (&geometry, data), &keystones))
    };
    unconnected.retain(|&id| !supported(id));
    unconnected
}

/// The keystones of `tree`, by name in lower case.
fn keystones(tree: &PassiveTreeData) -> Vec<(String, u32)> {
    tree.nodes
        .iter()
        .filter(|node| node.kind == NodeKind::Keystone)
        .map(|node| (node.name.to_lowercase(), node.id))
        .collect()
}

/// The nodes that the jewels in the allocated sockets of the active spec of `doc` let it allocate
/// without a path (`intuitiveLeapLikesAffecting`), by socket in socket id order. Like upstream,
/// no jewel lets it allocate a class start, a socket, or an ascendancy node.
#[must_use]
pub fn unconnected_nodes(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<UnconnectedNodes> {
    let Some(spec) = active_spec(doc) else {
        return Vec::new();
    };
    let allocated: BTreeSet<u32> = spec.nodes.iter().copied().collect();
    let jewels: Vec<Jewel<'_>> = active_jewels(doc, spec, &allocated)
        .map(|(socket, raw)| (socket, raw, enabled_lines(raw, data, parser)))
        .collect();
    let supports = unconnected_supports(&jewels, data, parser);
    if supports.is_empty() {
        return Vec::new();
    }
    let geometry = TreeGeometry::new(tree);
    let keystones = keystones(tree);
    let mut by_socket: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for support in &supports {
        let nodes = tree
            .nodes
            .iter()
            .filter(|node| {
                node.ascendancy_name.is_none()
                    && !matches!(node.kind, NodeKind::ClassStart | NodeKind::JewelSocket)
                    && support.covers((node.id, Some(node.kind)), (&geometry, data), &keystones)
            })
            .map(|node| node.id);
        by_socket.entry(support.socket()).or_default().extend(nodes);
    }
    by_socket
        .into_iter()
        .filter(|(_, nodes)| !nodes.is_empty())
        .map(|(socket_id, nodes)| UnconnectedNodes {
            socket_id,
            node_ids: nodes.into_iter().collect(),
        })
        .collect()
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

/// Modifiers of the stats of the allocated nodes of `spec` that `include` accepts.
fn allocated_node_mods(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    include: impl Fn(&TreeNode) -> bool,
    parser: &ModParser,
) -> Vec<Mod> {
    spec.nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .filter(|node| include(node))
        .flat_map(|node| switched_node(doc, node).stats.clone())
        .flat_map(|line| parser.parse_mod(&line).mods)
        .collect()
}

/// Start nodes of the classes whose starting point the allocated nodes, or the jewels in the
/// allocated sockets (Split Personality), let the spec allocate from (`AlternateClassStart`).
fn alternate_class_starts(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    jewels: &[Jewel<'_>],
    parser: &ModParser,
) -> Vec<u32> {
    let jewel_mods = jewels
        .iter()
        .flat_map(|(_, _, lines)| lines)
        .flat_map(|line| parser.parse_mod(line).mods);
    let names: Vec<String> = allocated_node_mods(doc, spec, tree, |_| true, parser)
        .into_iter()
        .chain(jewel_mods)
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

/// The keystone radii in which the allocated ascendancy nodes of `spec` let it allocate nodes
/// without a connection (`AllocateFromNodeRadius` from `Keystone`). `radiusIndex` counts from 1.
fn keystone_radii(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    parser: &ModParser,
) -> Vec<KeystoneRadius> {
    allocated_node_mods(
        doc,
        spec,
        tree,
        |node| node.ascendancy_name.is_some(),
        parser,
    )
    .into_iter()
    .filter(|m| m.name == "AllocateFromNodeRadius")
    .filter_map(|m| {
        let ModValue::ListEntry(entry) = m.value else {
            return None;
        };
        if entry.get("from") != Some(&ModValue::Text("Keystone".to_owned())) {
            return None;
        }
        let index = entry.get("radiusIndex").and_then(ModValue::as_number)?;
        let ModValue::ListEntry(to) = entry.get("to")? else {
            return None;
        };
        let to = to
            .keys()
            .filter_map(|kind| match kind.as_str() {
                "Normal" => Some(NodeKind::Normal),
                "Notable" => Some(NodeKind::Notable),
                "Keystone" => Some(NodeKind::Keystone),
                _ => None,
            })
            .collect();
        let number = (1..=u8::MAX).find(|&n| (f64::from(n) - index).abs() < 0.5)?;
        Some(KeystoneRadius {
            radius: usize::from(number - 1),
            to,
        })
    })
    .collect()
}

/// What the jewels in the allocated sockets let the spec allocate without a connection.
fn unconnected_supports(
    jewels: &[Jewel<'_>],
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<Unconnected> {
    let mut supports = Vec::new();
    for &(socket, raw, ref lines) in jewels {
        let radius_lines: Vec<RadiusLine> = lines
            .iter()
            .filter_map(|line| RadiusLine::parse(line))
            .collect();
        let Some(radius) = item_radius(data, raw, &radius_lines) else {
            continue;
        };
        for m in lines.iter().flat_map(|line| parser.parse_mod(line).mods) {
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
                    supports.push(Unconnected::Keystone(socket, name.to_lowercase(), radius));
                }
                _ => {}
            }
        }
    }
    supports
}
