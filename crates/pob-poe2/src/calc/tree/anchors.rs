//! What lets allocated nodes stay without a path to the class start
//! (`PassiveSpec:BuildAllDependsAndPaths`).

use std::collections::{BTreeSet, HashSet};

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::active_sockets;
use super::geometry::{TreeGeometry, fixed_radius_index};
use super::radius::{active_jewels, socketed_radii};
use crate::calc::config::ConfigView;
use crate::calc::items::enabled_lines;

/// Ends of `Can Allocate Passive Skills from the <class>'s starting point`.
const STARTING_POINT: [&str; 2] = [
    "can allocate passive skills from the ",
    "can allocate passives from the ",
];

/// `Passives in Radius can be Allocated without being connected to your tree`.
const INTUITIVE_LEAP: &str =
    "passives in radius can be allocated without being connected to your tree";

/// `Non-Keystone Passive Skills in Medium Radius of allocated Keystone Passive Skills can be
/// allocated without being connected to your tree` (`AllocateFromNodeRadius`).
const KEYSTONE_RADIUS_LEAP: &str = "non-keystone passive skills in medium radius of allocated keystone passive skills can be allocated without being connected to your tree";

/// The roots and the holds of the allocated nodes of a spec, besides its class and ascendancy
/// starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeAnchors {
    /// Start nodes of other classes that the tree can also grow from (`AlternateClassStart`).
    pub alternate_starts: Vec<u32>,
    /// Nodes that a radius effect lets stay allocated without a path to a start: the radius of
    /// an intuitive leap-like jewel, the radius of a `From Nothing` keystone, and the medium radius
    /// of every keystone with `AllocateFromNodeRadius`.
    pub held: HashSet<u32>,
}

/// Returns the [`TreeAnchors`] of `spec`, a spec of `doc`. Only jewels in allocated sockets, and
/// not over their `Limited to` count, count.
#[must_use]
pub fn tree_anchors(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> TreeAnchors {
    let ignore_limits = ConfigView::new(doc.active_config())
        .flag("ignoreJewelLimits")
        .unwrap_or(false);
    let (active, _) = active_sockets(doc, spec, &BTreeSet::new(), ignore_limits);
    let mut anchors = TreeAnchors::default();
    let allocated: Vec<&TreeNode> = spec.nodes.iter().filter_map(|&id| tree.node(id)).collect();
    for stat in allocated.iter().flat_map(|node| &node.stats) {
        anchors.add_start(tree, stat);
    }
    for (_, raw) in active_jewels(doc, spec, &active) {
        for line in enabled_lines(raw, data) {
            anchors.add_start(tree, &line);
        }
    }
    let geometry = TreeGeometry::new(tree);
    anchors
        .held
        .extend(jewel_holds(doc, spec, (tree, data), &active, &geometry));
    let leaps_from_keystones = allocated.iter().any(|node| {
        let leaps = |stat: &String| normalized(stat) == KEYSTONE_RADIUS_LEAP;
        node.ascendancy_name.is_some() && node.stats.iter().any(leaps)
    });
    if leaps_from_keystones {
        anchors.held.extend(keystone_leaps(tree, data, &geometry));
    }
    anchors
}

/// The nodes that the intuitive leap-like and `From Nothing` jewels of the `active` sockets hold.
fn jewel_holds(
    doc: &BuildDocument,
    spec: &TreeSpec,
    (tree, data): (&PassiveTreeData, &GameDataBundle),
    active: &BTreeSet<u32>,
    geometry: &TreeGeometry,
) -> Vec<u32> {
    let mut held = Vec::new();
    for jewel in socketed_radii(doc, spec, (tree, data), active, 0.0) {
        let Some(raw) = doc.items.iter().find(|item| item.id == jewel.item_id) else {
            continue;
        };
        for line in enabled_lines(raw, data) {
            let line = normalized(&line);
            if line == INTUITIVE_LEAP {
                held.extend(&jewel.nodes);
            } else if let Some(name) = from_nothing_keystone(&line) {
                let keystones = keystones(tree).filter(|node| node.name.to_lowercase() == name);
                for keystone in keystones {
                    held.extend(keystone_radius(
                        tree,
                        data,
                        geometry,
                        keystone,
                        jewel.radius,
                    ));
                }
            }
        }
    }
    held
}

/// The `Notable` and `Normal` nodes in the medium radius of the keystones. Upstream holds them
/// for every keystone, allocated or not (`PassiveSpec.lua:2146-2163`).
fn keystone_leaps(
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    geometry: &TreeGeometry,
) -> Vec<u32> {
    let Some(medium) = fixed_radius_index("Medium") else {
        return Vec::new();
    };
    let leaps = |id: &u32| {
        tree.node(*id)
            .is_some_and(|node| matches!(node.kind, NodeKind::Notable | NodeKind::Normal))
    };
    keystones(tree)
        .flat_map(|keystone| keystone_radius(tree, data, geometry, keystone, medium))
        .filter(leaps)
        .collect()
}

impl TreeAnchors {
    /// Adds the start node of the class that `line` lets the tree grow from.
    fn add_start(&mut self, tree: &PassiveTreeData, line: &str) {
        let lower = normalized(line);
        let Some(class) = STARTING_POINT.iter().find_map(|prefix| {
            lower
                .strip_prefix(prefix)?
                .strip_suffix("'s starting point")
        }) else {
            return;
        };
        let start = tree
            .classes
            .iter()
            .find(|candidate| candidate.name.to_lowercase() == class)
            .and_then(|candidate| candidate.start_node);
        if let Some(start) = start
            && !self.alternate_starts.contains(&start)
        {
            self.alternate_starts.push(start);
        }
    }
}

/// `line` in lower case, with single spaces. An item line that the parser joins with the next line
/// has a line break (`Item.lua:1285-1293`).
fn normalized(line: &str) -> String {
    line.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The keystone of `Passives in Radius of <keystone> can be Allocated without being connected to
/// your tree`, in lower case.
fn from_nothing_keystone(line: &str) -> Option<&str> {
    line.strip_prefix("passives in radius of ")?
        .strip_suffix(" can be allocated without being connected to your tree")
}

fn keystones(tree: &PassiveTreeData) -> impl Iterator<Item = &TreeNode> {
    tree.nodes
        .iter()
        .filter(|node| node.kind == NodeKind::Keystone)
}

/// Nodes in the radius `radius` of a keystone. Unlike a socket radius, it has no jewel sockets
/// (`PassiveTree.lua:401-425`).
fn keystone_radius(
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    geometry: &TreeGeometry,
    keystone: &TreeNode,
    radius: usize,
) -> Vec<u32> {
    geometry
        .nodes_in_radius(tree, data, keystone.id, radius)
        .into_iter()
        .filter(|&id| {
            tree.node(id)
                .is_some_and(|node| node.kind != NodeKind::JewelSocket)
        })
        .collect()
}
