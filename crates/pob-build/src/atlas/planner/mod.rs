//! Pure Atlas passive tree planner rules over [`AtlasTreeData`] and [`AtlasLoadout`].
//!
//! Every Atlas root (`data.start_node` and every `PoE 2` sub-tree start node) is always allocated
//! and free (never counted toward [`points_used`] and never refunded). `PoE 2` `free_allocate`
//! nodes also cost zero points when allocated. Gateway pairs are traversed as ordinary graph
//! edges, and decorative mastery markers are never allocatable or traversable.

mod masters;
#[cfg(test)]
mod poe2_tests;
mod points;
mod stats;
#[cfg(test)]
mod stats_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap, VecDeque};

use pob_core::Game;
use pob_data_gen::tree::{AtlasTreeData, NodeKind, NodeVariant};

pub use masters::{master_points, set_master, toggle_master_keystone};
pub use points::{
    AtlasPoints, AtlasTreePoints, points, points_for_nodes, points_used, total_budget, tree_points,
};
pub use stats::{
    AtlasKeystone, AtlasMasterKeystoneTotal, AtlasMasterTotals, AtlasStatLine, AtlasStatTotals,
    AtlasTreeStatTotals, stat_totals,
};

use super::{AtlasError, AtlasLoadout};

/// Effective stat lines of a single Atlas node for inspection and tooltips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtlasNodeStats<'a> {
    /// Non-choice node with its fixed stat lines.
    Standard {
        /// Stat lines of the node.
        stats: &'a [String],
    },
    /// Choice node with a selected effect.
    Chosen {
        /// Optional header stat lines defined on the choice node itself.
        header: &'a [String],
        /// Selected choice effect.
        variant: &'a NodeVariant,
    },
    /// Choice node without a selected effect; displays all selectable options.
    Unchosen {
        /// Optional header stat lines defined on the choice node itself.
        header: &'a [String],
        /// Available choice effects in tree order.
        options: &'a [NodeVariant],
    },
}

impl AtlasNodeStats<'_> {
    /// Returns flat display lines for the node.
    ///
    /// Chosen choice nodes return each header line followed by the chosen option text (the
    /// instruction header "Select a type of content ..." is skipped); unchosen choice nodes return
    /// any header lines followed by every option's stat lines.
    #[must_use]
    pub fn display_lines(&self) -> Vec<String> {
        match self {
            Self::Standard { stats } => (*stats).to_vec(),
            Self::Chosen { header, variant } => chosen_lines(header, variant),
            Self::Unchosen { header, options } => header
                .iter()
                .chain(options.iter().flat_map(|option| &option.stats))
                .cloned()
                .collect(),
        }
    }
}

/// Choice node header that tells the user to pick an option instead of starting the stat sentence.
const CHOICE_INSTRUCTION_HEADER: &str =
    "Select a type of content to have additional chance to spawn";

/// Returns the stat lines of a choice node with the chosen `variant`.
///
/// A header stat can hold several lines separated by `\n`. Each header line is followed by each
/// option line, joined with a space (`... to be` + `Strength aligned`). The instruction header
/// [`CHOICE_INSTRUCTION_HEADER`] is skipped, and its option lines are full stat lines.
fn chosen_lines(header: &[String], variant: &NodeVariant) -> Vec<String> {
    let header_lines: Vec<&str> = header
        .iter()
        .flat_map(|stat| stat.split('\n'))
        .filter(|line| *line != CHOICE_INSTRUCTION_HEADER)
        .collect();
    if header_lines.is_empty() {
        return variant.stats.clone();
    }
    header_lines
        .iter()
        .flat_map(|line| {
            variant
                .stats
                .iter()
                .map(move |option| format!("{line} {option}"))
        })
        .collect()
}

/// Returns whether `node_id` is the main start node or any mechanic sub-tree start node.
pub(super) fn is_root(data: &AtlasTreeData, node_id: u32) -> bool {
    node_id == data.start_node
        || data
            .subtrees
            .iter()
            .any(|subtree| subtree.start_node == node_id)
}

/// Returns every root start node ID (main tree first, then sub-trees in data order).
fn root_ids(data: &AtlasTreeData) -> Vec<u32> {
    data.roots()
        .into_iter()
        .map(|root| root.start_node)
        .collect()
}

/// Returns whether `node_id` exists in `data` and is not a decorative mastery marker.
fn is_traversable(data: &AtlasTreeData, node_id: u32) -> bool {
    data.tree
        .node(node_id)
        .is_some_and(|node| node.kind != NodeKind::Mastery && !data.is_decorative_mastery(node_id))
}

/// Returns whether `node_id` is allocated in `loadout`. Every root start node is always allocated.
#[must_use]
pub fn is_allocated(data: &AtlasTreeData, loadout: &AtlasLoadout, node_id: u32) -> bool {
    is_root(data, node_id) || loadout.nodes.contains(&node_id)
}

/// Returns all allocated node IDs in `loadout`, always including every root start node.
#[must_use]
pub fn allocated_nodes(data: &AtlasTreeData, loadout: &AtlasLoadout) -> BTreeSet<u32> {
    let mut nodes = loadout.nodes.clone();
    nodes.insert(data.start_node);
    for subtree in &data.subtrees {
        nodes.insert(subtree.start_node);
    }
    nodes
}

/// Returns the shortest path of unallocated nodes from the allocated set to `target`, ordered
/// from the allocated side to `target`.
///
/// Gateway pairs are traversed as ordinary graph links. Decorative mastery markers are never
/// traversed or reachable. Returns `Some(Vec::new())` when `target` is already allocated (or is
/// the start node), and `None` when `target` does not exist, is a decorative mastery, or has no
/// path from the allocated set.
#[must_use]
pub fn path_to(data: &AtlasTreeData, loadout: &AtlasLoadout, target: u32) -> Option<Vec<u32>> {
    if !is_traversable(data, target) {
        return None;
    }
    if is_allocated(data, loadout, target) {
        return Some(Vec::new());
    }

    let mut parents: HashMap<u32, Option<u32>> = HashMap::new();
    let mut queue = VecDeque::new();
    for id in allocated_nodes(data, loadout) {
        if is_traversable(data, id) {
            parents.insert(id, None);
            queue.push_back(id);
        }
    }

    while let Some(current) = queue.pop_front() {
        for next in data.tree.neighbors(current) {
            if parents.contains_key(&next) || !is_traversable(data, next) {
                continue;
            }
            parents.insert(next, Some(current));
            if next == target {
                return Some(reconstruct_path(&parents, target));
            }
            queue.push_back(next);
        }
    }
    None
}

fn reconstruct_path(parents: &HashMap<u32, Option<u32>>, target: u32) -> Vec<u32> {
    let mut path = Vec::new();
    let mut current = target;
    while let Some(Some(parent)) = parents.get(&current).copied() {
        path.push(current);
        current = parent;
    }
    path.reverse();
    path
}

/// Allocates the shortest path from the allocated set to `target`, returning the newly allocated
/// node IDs in path order (empty when `target` is already allocated).
///
/// Newly allocated choice nodes are left unchosen until [`set_choice`] selects an effect.
///
/// # Errors
///
/// Returns [`AtlasError::UnknownNode`] if `target` is not in `data`,
/// [`AtlasError::DecorativeMastery`] if `target` is a decorative mastery marker, or
/// [`AtlasError::UnreachableNode`] if no path connects `target` to the allocated set.
pub fn allocate(
    data: &AtlasTreeData,
    loadout: &mut AtlasLoadout,
    target: u32,
) -> Result<Vec<u32>, AtlasError> {
    let node = data
        .tree
        .node(target)
        .ok_or(AtlasError::UnknownNode(target))?;
    if node.kind == NodeKind::Mastery || data.is_decorative_mastery(target) {
        return Err(AtlasError::DecorativeMastery(target));
    }
    let path = path_to(data, loadout, target).ok_or(AtlasError::UnreachableNode(target))?;
    for &id in &path {
        loadout.nodes.insert(id);
    }
    Ok(path)
}

/// Returns the nodes that [`refund`] would remove if `target` were refunded (`target` first, then
/// newly disconnected nodes in ascending ID order).
///
/// Returns an empty vector when `target` is a free root start node or is not allocated.
#[must_use]
pub fn refund_preview(data: &AtlasTreeData, loadout: &AtlasLoadout, target: u32) -> Vec<u32> {
    if is_root(data, target) || !loadout.nodes.contains(&target) {
        return Vec::new();
    }
    let roots = root_ids(data);
    let remaining: Vec<u32> = loadout
        .nodes
        .iter()
        .copied()
        .filter(|&id| id != target && !is_root(data, id))
        .collect();
    let connected: BTreeSet<u32> = data
        .tree
        .validate_allocated_from_roots_with(&roots, &remaining, |id| data.tree.neighbors(id))
        .into_iter()
        .collect();

    let mut removed = vec![target];
    removed.extend(
        loadout
            .nodes
            .iter()
            .copied()
            .filter(|&id| id != target && !is_root(data, id) && !connected.contains(&id)),
    );
    removed
}

/// Refunds `target` and every allocated node no longer connected to its tree's root start node,
/// clearing choices on all removed nodes.
///
/// Returns every removed node ID (`target` first, then orphaned nodes in ascending ID order), or
/// an empty vector if `target` is not currently allocated.
///
/// # Errors
///
/// Returns [`AtlasError::CannotRefundStartNode`] if `target` is a root start node, or
/// [`AtlasError::UnknownNode`] if `target` does not exist in `data`.
pub fn refund(
    data: &AtlasTreeData,
    loadout: &mut AtlasLoadout,
    target: u32,
) -> Result<Vec<u32>, AtlasError> {
    if is_root(data, target) {
        return Err(AtlasError::CannotRefundStartNode(target));
    }
    if data.tree.node(target).is_none() {
        return Err(AtlasError::UnknownNode(target));
    }
    let removed = refund_preview(data, loadout, target);
    for &id in &removed {
        loadout.nodes.remove(&id);
        loadout.choices.remove(&id);
    }
    Ok(removed)
}

/// Sets or clears the selected choice effect on an allocated choice node.
///
/// # Errors
///
/// Returns [`AtlasError::UnknownNode`] if `node_id` is not in `data`,
/// [`AtlasError::NotAChoiceNode`] if the node offers no choices,
/// [`AtlasError::NodeNotAllocated`] if the node is not allocated in `loadout`, or
/// [`AtlasError::InvalidChoiceEffect`] if `effect_id` is `Some` and not offered by the node.
pub fn set_choice(
    data: &AtlasTreeData,
    loadout: &mut AtlasLoadout,
    node_id: u32,
    effect_id: Option<u32>,
) -> Result<(), AtlasError> {
    let node = data
        .tree
        .node(node_id)
        .ok_or(AtlasError::UnknownNode(node_id))?;
    if node.variants.is_empty() {
        return Err(AtlasError::NotAChoiceNode(node_id));
    }
    if !loadout.nodes.contains(&node_id) {
        return Err(AtlasError::NodeNotAllocated(node_id));
    }
    match effect_id {
        Some(effect) => {
            if node.variant(effect).is_none() {
                return Err(AtlasError::InvalidChoiceEffect {
                    node: node_id,
                    effect,
                });
            }
            loadout.choices.insert(node_id, effect);
        }
        None => {
            loadout.choices.remove(&node_id);
        }
    }
    Ok(())
}

/// Returns the effective stats of `node_id` under `loadout`, or `None` if `node_id` does not
/// exist in `data`.
///
/// Choice nodes return [`AtlasNodeStats::Chosen`] when a valid choice effect is selected in
/// `loadout`, and [`AtlasNodeStats::Unchosen`] with all available options otherwise.
#[must_use]
pub fn node_stats<'a>(
    data: &'a AtlasTreeData,
    loadout: &AtlasLoadout,
    node_id: u32,
) -> Option<AtlasNodeStats<'a>> {
    let node = data.tree.node(node_id)?;
    if node.variants.is_empty() {
        return Some(AtlasNodeStats::Standard { stats: &node.stats });
    }
    if let Some(variant) = loadout
        .choices
        .get(&node_id)
        .and_then(|&effect| node.variant(effect))
    {
        // PoE 2 choice options carry their full own stat text; the parent node's stats are only
        // the unchosen summary description.
        let header = if data.tree.game == Game::Poe2 {
            &[]
        } else {
            node.stats.as_slice()
        };
        return Some(AtlasNodeStats::Chosen { header, variant });
    }
    Some(AtlasNodeStats::Unchosen {
        header: &node.stats,
        options: &node.variants,
    })
}

/// Validates every node, choice, Master, and Master keystone in `loadout` against `data`.
///
/// # Errors
///
/// Returns [`AtlasError`] if any node ID is unknown, a choice targets an unallocated or
/// non-choice node or offers an unknown effect, or the Master or any keystone is invalid.
pub fn validate_loadout(data: &AtlasTreeData, loadout: &AtlasLoadout) -> Result<(), AtlasError> {
    loadout.validate(0)?;
    let unknown: Vec<u32> = loadout
        .nodes
        .iter()
        .copied()
        .filter(|&id| data.tree.node(id).is_none())
        .collect();
    if !unknown.is_empty() {
        return Err(AtlasError::UnknownNodes(unknown));
    }
    for (&node_id, &effect_id) in &loadout.choices {
        let Some(node) = data.tree.node(node_id) else {
            return Err(AtlasError::UnknownNodes(vec![node_id]));
        };
        if node.variants.is_empty() {
            return Err(AtlasError::NotAChoiceNode(node_id));
        }
        if node.variant(effect_id).is_none() {
            return Err(AtlasError::InvalidChoiceEffect {
                node: node_id,
                effect: effect_id,
            });
        }
    }
    masters::validate_master_picks(data, loadout)?;
    Ok(())
}
