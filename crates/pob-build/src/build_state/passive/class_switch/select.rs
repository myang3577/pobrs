//! Class, ascendancy, and bloodline selection on the passive tree.

use std::collections::{HashMap, HashSet, VecDeque};

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};
use pob_poe1::calc::ClusterSubgraphs;

use super::{ClassPick, class_start_node, is_start_node, push_unique, spec_class};
use crate::build_state::edit::{active_spec_mut, not_found};
use crate::build_state::passive::cluster::{cluster_subgraphs_for, neighbors_with_clusters};
use crate::build_state::passive::{
    UnallocationGraph, apply_nodes_allocation, ensure_allocatable, forget_node_choices,
};
use crate::evaluate::{active_spec, allocation_counts};
use crate::{BuildError, BuildState};

/// A class and ascendancy that the user selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassChange {
    /// The class and ascendancy.
    pub class: ClassPick,
    /// Whether to first allocate a path from the start of the class to the allocated nodes, so
    /// that they stay allocated.
    pub connect: bool,
    /// Ascendancy node to allocate afterwards, with the path to it.
    pub node_id: Option<u32>,
}

/// Nodes of the shortest path from `from` to the first node that `is_goal` accepts, with both
/// ends. The path visits only nodes that `can_visit` accepts.
fn shortest_path(
    tree: &PassiveTreeData,
    from: u32,
    is_goal: impl Fn(u32) -> bool,
    can_visit: impl Fn(&TreeNode) -> bool,
) -> Option<Vec<u32>> {
    let mut parents: HashMap<u32, u32> = HashMap::new();
    let mut queue = VecDeque::from([from]);
    while let Some(current) = queue.pop_front() {
        if is_goal(current) {
            let mut path = vec![current];
            let mut node = current;
            while node != from {
                node = *parents.get(&node)?;
                path.push(node);
            }
            path.reverse();
            return Some(path);
        }
        for next in tree.neighbors(current) {
            let new = next != from && !parents.contains_key(&next);
            if new && tree.node(next).is_some_and(&can_visit) {
                parents.insert(next, current);
                queue.push_back(next);
            }
        }
    }
    None
}

/// Whether a path between class starts can use the node. Masteries have no second link.
fn is_path_node(node: &TreeNode) -> bool {
    node.ascendancy_name.is_none()
        && !matches!(
            node.kind,
            NodeKind::ClassStart | NodeKind::AscendancyStart | NodeKind::Mastery
        )
}

/// Allocated main tree nodes that link to the start of the class of `spec`.
fn linked_nodes(tree: &PassiveTreeData, spec: &TreeSpec) -> HashSet<u32> {
    let Some(start) = class_start_node(tree, spec) else {
        return HashSet::new();
    };
    let allocated: Vec<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|&id| tree.node(id).is_some_and(is_path_node))
        .collect();
    tree.validate_allocated(start, &allocated)
        .into_iter()
        .filter(|&id| id != start)
        .collect()
}

/// The largest group of linked nodes that hangs together without the start of the class of
/// `spec`, which a class change removes.
fn largest_linked_group(
    tree: &PassiveTreeData,
    subgraphs: Option<&ClusterSubgraphs>,
    spec: &TreeSpec,
) -> HashSet<u32> {
    let allocated: Vec<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|&id| !is_start_node(tree, id))
        .collect();
    let mut ungrouped = linked_nodes(tree, spec);
    let mut largest = HashSet::new();
    while let Some(id) = ungrouped.iter().min().copied() {
        let nodes = tree.validate_allocated_from_roots_with(&[id], &allocated, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        });
        let group: HashSet<u32> = nodes.into_iter().collect();
        ungrouped.retain(|id| !group.contains(id));
        if group.len() > largest.len() {
            largest = group;
        }
    }
    largest
}

/// Nodes of the shortest path from the start of class `class_id` to the nodes of `spec`, without
/// the start (upstream `PassiveSpec:ConnectToClass`). Upstream stops at the first linked node,
/// which can be on a small branch. The path goes to the largest group, so that most nodes stay.
fn connecting_path(
    tree: &PassiveTreeData,
    subgraphs: Option<&ClusterSubgraphs>,
    spec: &TreeSpec,
    class_id: u32,
) -> Result<Vec<u32>, BuildError> {
    let group = largest_linked_group(tree, subgraphs, spec);
    let class = tree
        .classes
        .iter()
        .find(|class| class.id == class_id)
        .ok_or_else(|| BuildError::InvalidInput(format!("unknown class ID {class_id}")))?;
    let start = class
        .start_node
        .ok_or_else(|| not_found(format_args!("start of the {} class", class.name)))?;
    let path =
        shortest_path(tree, start, |id| group.contains(&id), is_path_node).ok_or_else(|| {
            BuildError::InvalidInput(format!(
                "no path connects the tree to the {} start",
                class.name
            ))
        })?;
    Ok(path.into_iter().filter(|&id| id != start).collect())
}

/// Nodes of the shortest path from the allocated nodes of the ascendancy of `node_id` to it.
fn ascendancy_path(
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    node_id: u32,
) -> Result<Vec<u32>, BuildError> {
    let node = tree
        .node(node_id)
        .filter(|node| node.ascendancy_name.is_some())
        .ok_or_else(|| not_found(format_args!("ascendancy node {node_id}")))?;
    let same_ascendancy = |other: &TreeNode| other.ascendancy_name == node.ascendancy_name;
    let mut path = shortest_path(
        tree,
        node_id,
        |id| spec.nodes.contains(&id),
        same_ascendancy,
    )
    .ok_or_else(|| {
        BuildError::InvalidInput(format!(
            "ascendancy node {node_id} does not belong to the selected ascendancy"
        ))
    })?;
    path.reverse();
    Ok(path)
}

impl BuildState {
    /// Allocates `node_ids` on the main tree inside a recorded edit.
    fn allocate_on_main_tree(
        &mut self,
        path: impl FnOnce(&PassiveTreeData, &TreeSpec) -> Result<Vec<u32>, BuildError>,
    ) -> Result<(), BuildError> {
        let game_data = self.active_game_data()?;
        let mode = self.allocation_mode(0);
        let spec = active_spec_mut(self.active_build_mut()?)
            .ok_or_else(|| not_found("passive tree spec"))?;
        let tree = game_data.tree_for_version(spec.tree_version.as_deref())?;
        let path = path(tree, spec)?;
        ensure_allocatable(spec, tree, &path)?;
        apply_nodes_allocation(spec, UnallocationGraph::of_tree(Some(tree)), &path, mode)?;
        Ok(())
    }

    /// Selects a class and ascendancy. Nodes that lose their link to the class start go, as in
    /// upstream `PassiveSpec:SelectClass`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// class or ascendancy is unknown, no path connects the start of the class, or the node does
    /// not belong to the ascendancy. The build stays unchanged.
    pub fn change_class(&mut self, change: &ClassChange) -> Result<(), BuildError> {
        self.recorded(|state| {
            if change.connect {
                let subgraphs = match (state.active_build(), state.active_tree()?) {
                    (Some(doc), Some(tree)) => {
                        cluster_subgraphs_for(doc, tree, state.game_data(doc.game))
                    }
                    _ => None,
                };
                state.allocate_on_main_tree(|tree, spec| {
                    connecting_path(tree, subgraphs.as_ref(), spec, change.class.class_id)
                })?;
            }
            state.select_class(change.class)?;
            match change.node_id {
                Some(id) => {
                    state.allocate_on_main_tree(|tree, spec| ascendancy_path(tree, spec, id))
                }
                None => Ok(()),
            }
        })
    }

    /// Selects the `PoE` 1 secondary ascendancy (bloodline) `id`, or none for `0`. The nodes of
    /// the previous one go. Allocates the path to `node_id` afterwards.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// tree has no bloodline `id`, or the node does not belong to it. The build stays unchanged.
    pub fn select_secondary_ascendancy(
        &mut self,
        id: u32,
        node_id: Option<u32>,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game_data = state.active_game_data()?;
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            let tree = game_data.tree_for_version(spec.tree_version.as_deref())?;
            let next = tree.alternate_ascendancy(id);
            if id != 0 && next.is_none() {
                return Err(not_found(format_args!("secondary ascendancy {id}")));
            }
            if id != spec.secondary_ascend_class_id {
                let removed: Vec<u32> = spec
                    .nodes
                    .iter()
                    .copied()
                    .filter(|&id| {
                        tree.node(id)
                            .is_some_and(|node| super::is_bloodline_node(tree, node))
                    })
                    .collect();
                spec.nodes.retain(|id| !removed.contains(id));
                forget_node_choices(spec, &removed);
                spec.secondary_ascend_class_id = id;
            }
            push_unique(&mut spec.nodes, next.and_then(|asc| asc.start_node));
            match node_id {
                Some(id) => {
                    state.allocate_on_main_tree(|tree, spec| ascendancy_path(tree, spec, id))
                }
                None => Ok(()),
            }
        })
    }

    /// IDs of the classes that the user can select without the loss of allocated nodes: every
    /// class when no passive point is allocated, and else the classes whose start links to an
    /// allocated node (upstream `PassiveSpec:IsClassConnected`).
    ///
    /// # Errors
    ///
    /// Returns an error if the passive tree version of the active spec is not loaded.
    pub fn connected_classes(&self) -> Result<Vec<u32>, BuildError> {
        let (Some(doc), Some(tree)) = (self.active_build(), self.active_tree()?) else {
            return Ok(Vec::new());
        };
        let Some(spec) = active_spec(doc) else {
            return Ok(Vec::new());
        };
        let unused = allocation_counts(doc, Some(tree), None, None).points == 0;
        let linked = linked_nodes(tree, spec);
        let selected = spec_class(tree, spec).map(|class| class.id);
        Ok(tree
            .classes
            .iter()
            .filter(|class| {
                unused
                    || Some(class.id) == selected
                    || class.start_node.is_some_and(|start| {
                        tree.neighbors(start).iter().any(|id| linked.contains(id))
                    })
            })
            .map(|class| class.id)
            .collect())
    }
}
