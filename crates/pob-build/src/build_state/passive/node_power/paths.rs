//! Shortest allocation paths of the unallocated nodes, and the nodes that depend on each
//! allocated node (`PassiveSpec:BuildAllDependsAndPaths`).

use std::collections::{HashMap, HashSet, VecDeque};

use pob_core::build_xml::TreeSpec;
use pob_core::tree_annotations::UnconnectedNodes;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use pob_poe1::calc::ClusterSubgraphs;

use super::super::weapon_sets::{node_weapon_set, stays_main};
use super::super::{UnallocationGraph, neighbors_with_clusters, root_nodes, unallocate_node};

/// Graph of the active tree, with mounted `PoE` 1 cluster subgraphs.
pub(super) struct PowerGraph<'a> {
    pub(super) tree: &'a PassiveTreeData,
    pub(super) subgraphs: Option<&'a ClusterSubgraphs>,
}

/// Kind, ascendancy, name, and stats of a node.
#[derive(Debug, Clone, Copy)]
pub(super) struct NodeInfo<'a> {
    pub(super) kind: NodeKind,
    pub(super) ascendancy: Option<&'a str>,
    pub(super) name: &'a str,
    pub(super) stats: &'a [String],
    /// Nodes that must be allocated before a path reaches the node (`unlockConstraint.nodes`).
    pub(super) unlock_nodes: &'a [u32],
}

impl NodeInfo<'_> {
    /// Whether the node has stat lines (`node.modKey ~= ""`).
    pub(super) const fn has_stats(&self) -> bool {
        !self.stats.is_empty()
    }
}

impl<'a> PowerGraph<'a> {
    pub(super) fn node(&self, id: u32) -> Option<NodeInfo<'a>> {
        if let Some(node) = self.tree.node(id) {
            return Some(NodeInfo {
                kind: node.kind,
                ascendancy: node.ascendancy_name.as_deref(),
                name: &node.name,
                stats: &node.stats,
                unlock_nodes: &node.unlock_nodes,
            });
        }
        self.subgraphs?
            .nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| NodeInfo {
                kind: node.kind,
                ascendancy: None,
                name: &node.name,
                stats: &node.stats,
                unlock_nodes: &[],
            })
    }

    /// Whether a node of the constraint of `id` is not allocated, so no path goes through `id`.
    fn locked(&self, allocated: &HashSet<u32>, id: u32) -> bool {
        self.node(id).is_some_and(|info| {
            info.unlock_nodes
                .iter()
                .any(|unlock| !allocated.contains(unlock))
        })
    }

    /// Whether an unallocated ascendancy node of the constraint of `id` hides the node, so it
    /// gets no power (`hiddenByLockedAscendancyNode`).
    pub(super) fn hidden(&self, spec: &TreeSpec, id: u32) -> bool {
        self.node(id).is_some_and(|info| {
            info.unlock_nodes.iter().any(|&unlock| {
                !spec.nodes.contains(&unlock)
                    && self
                        .tree
                        .node(unlock)
                        .is_some_and(|node| node.ascendancy_name.is_some())
            })
        })
    }
}

/// Allocated nodes that a new path for `weapon_set` can start from, main-tree nodes first. In
/// main mode, every allocated node is a start (`BuildNodePathsToRootNodes`); in weapon-set mode,
/// the nodes of the other set are not.
///
/// The search reaches the nodes of each distance from the earlier starts first, so a path from a
/// main-tree node wins over one of the same length from a weapon-set node (`preferNormalRoot`).
fn anchors(graph: &PowerGraph<'_>, spec: &TreeSpec, weapon_set: u32) -> Vec<u32> {
    let allocated = spec.nodes.iter().copied().filter(|&id| {
        let set = node_weapon_set(spec, id);
        let compatible = weapon_set == 0 || set == 0 || set == weapon_set;
        compatible && graph.node(id).is_some()
    });
    let mut anchors: Vec<u32> = root_nodes(graph.tree, spec)
        .into_iter()
        .chain(allocated)
        .collect();
    anchors.sort_unstable_by_key(|&id| (node_weapon_set(spec, id) != 0, id));
    anchors.dedup();
    anchors
}

/// One node of the search, its distance, and whether its path is still on the main tree.
#[derive(Clone, Copy)]
struct Step {
    id: u32,
    distance: u32,
    on_main: bool,
}

/// Whether a path can go from `from` to `next` (`canTraverse`): it does not leave a mastery,
/// enter a start, or cross into another ascendancy. A path may leave an allocated ascendancy node
/// for the main tree.
fn can_traverse(graph: &PowerGraph<'_>, from: Step, next: u32) -> bool {
    let (Some(node), Some(other)) = (graph.node(from.id), graph.node(next)) else {
        return false;
    };
    node.kind != NodeKind::Mastery
        && !matches!(other.kind, NodeKind::ClassStart | NodeKind::AscendancyStart)
        && (node.ascendancy == other.ascendancy
            || (from.distance == 0 && other.ascendancy.is_none()))
}

/// Whether the path stays on the main tree after a step onto `next`, or `None` when the step is
/// not valid in `weapon_set` mode.
///
/// New travel nodes join the weapon set. Main-only nodes (keystones and jewel sockets) must
/// connect to the main tree through main nodes, and a path does not cross one of them.
fn step_on_main(graph: &PowerGraph<'_>, weapon_set: u32, from: Step, next: u32) -> Option<bool> {
    if weapon_set == 0 {
        return Some(true);
    }
    if from.distance > 0 && stays_main(Some(graph.tree), from.id) {
        return None;
    }
    if stays_main(Some(graph.tree), next) {
        return from.on_main.then_some(true);
    }
    Some(false)
}

/// Shortest allocation path of each reachable unallocated node.
pub(super) struct NodePaths {
    /// Parent of each reached node. Anchors have no entry.
    parents: HashMap<u32, u32>,
}

impl NodePaths {
    /// Searches out from the allocated nodes. Each unallocated node costs one point.
    pub(super) fn build(graph: &PowerGraph<'_>, spec: &TreeSpec, weapon_set: u32) -> Self {
        let allocated: HashSet<u32> = spec.nodes.iter().copied().collect();
        let mut seen: HashSet<u32> = HashSet::new();
        let mut parents = HashMap::new();
        let mut queue = VecDeque::new();
        for id in anchors(graph, spec, weapon_set) {
            seen.insert(id);
            let on_main = node_weapon_set(spec, id) == 0;
            queue.push_back(Step {
                id,
                distance: 0,
                on_main,
            });
        }
        while let Some(step) = queue.pop_front() {
            if graph.locked(&allocated, step.id) {
                continue;
            }
            for next in neighbors_with_clusters(graph.tree, graph.subgraphs, step.id) {
                if allocated.contains(&next)
                    || seen.contains(&next)
                    || graph.locked(&allocated, next)
                {
                    continue;
                }
                if !can_traverse(graph, step, next) {
                    continue;
                }
                // A main-only node stays unseen here, so a main frontier can still reach it later.
                let Some(on_main) = step_on_main(graph, weapon_set, step, next) else {
                    continue;
                };
                seen.insert(next);
                parents.insert(next, step.id);
                queue.push_back(Step {
                    id: next,
                    distance: step.distance + 1,
                    on_main,
                });
            }
        }
        Self { parents }
    }

    /// Unallocated nodes that a path of at most `distance` points reaches (`pathDist`).
    pub(super) fn within(&self, distance: u32) -> HashSet<u32> {
        self.parents
            .keys()
            .copied()
            .filter(|&id| {
                self.path(id).is_some_and(|path| {
                    path.len() <= usize::try_from(distance).unwrap_or(usize::MAX)
                })
            })
            .collect()
    }

    /// Nodes from the anchor side to `target`, which comes last. The anchor is not part of the
    /// path. `None` when no path reaches `target`.
    pub(super) fn path(&self, target: u32) -> Option<Vec<u32>> {
        self.parents.contains_key(&target).then(|| {
            let mut path = vec![target];
            let mut current = target;
            while let Some(&parent) = self.parents.get(&current)
                && self.parents.contains_key(&parent)
            {
                path.push(parent);
                current = parent;
            }
            path.reverse();
            path
        })
    }
}

/// `node_id` and the allocated nodes that it holds (`node.depends`): the nodes that lose their link
/// to a root without it, and the nodes of `unconnected` that lose their last linked socket.
pub(super) fn depends(
    graph: &PowerGraph<'_>,
    spec: &TreeSpec,
    unconnected: &[UnconnectedNodes],
    node_id: u32,
) -> Vec<u32> {
    let mut copy = spec.clone();
    let graph = UnallocationGraph {
        tree: Some(graph.tree),
        subgraphs: graph.subgraphs,
        unconnected,
    };
    unallocate_node(&mut copy, graph, node_id).unwrap_or_else(|_| vec![node_id])
}
