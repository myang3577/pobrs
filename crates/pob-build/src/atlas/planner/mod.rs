//! Pure Atlas passive tree planner rules over [`AtlasTreeData`] and [`AtlasLoadout`].
//!
//! The Atlas start node (`data.start_node`) is always allocated and free (never counted toward
//! [`points_used`] and never refunded). Gateway pairs are traversed as ordinary graph edges, and
//! decorative mastery markers are never allocatable or traversable.

mod stats;
#[cfg(test)]
mod stats_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap, VecDeque};

use pob_data_gen::tree::{AtlasTreeData, NodeKind, NodeVariant};

pub use stats::{AtlasKeystone, AtlasStatLine, AtlasStatTotals, stat_totals};

use super::{AtlasError, AtlasLoadout};

/// Point usage and budget for an Atlas loadout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasPoints {
    /// Allocated passive points (excludes the free start node).
    pub used: usize,
    /// Point budget from the Atlas tree data (for example `150` in `3.30`).
    pub budget: usize,
}

impl AtlasPoints {
    /// Returns whether `used` exceeds `budget`.
    #[must_use]
    pub const fn is_over_budget(self) -> bool {
        self.used > self.budget
    }

    /// Returns points remaining within budget (`0` when at or over budget).
    #[must_use]
    pub const fn remaining(self) -> usize {
        self.budget.saturating_sub(self.used)
    }

    /// Returns how many points exceed budget (`0` when within budget).
    #[must_use]
    pub const fn over_budget_by(self) -> usize {
        self.used.saturating_sub(self.budget)
    }
}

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

/// Returns whether `node_id` exists in `data` and is not a decorative mastery marker.
fn is_traversable(data: &AtlasTreeData, node_id: u32) -> bool {
    data.tree
        .node(node_id)
        .is_some_and(|node| node.kind != NodeKind::Mastery && !data.is_decorative_mastery(node_id))
}

/// Returns whether `node_id` is allocated in `loadout`. The free start node is always allocated.
#[must_use]
pub fn is_allocated(data: &AtlasTreeData, loadout: &AtlasLoadout, node_id: u32) -> bool {
    node_id == data.start_node || loadout.nodes.contains(&node_id)
}

/// Returns all allocated node IDs in `loadout`, always including the free start node.
#[must_use]
pub fn allocated_nodes(data: &AtlasTreeData, loadout: &AtlasLoadout) -> BTreeSet<u32> {
    let mut nodes = loadout.nodes.clone();
    nodes.insert(data.start_node);
    nodes
}

/// Returns the number of allocated passive points in `loadout`, excluding the free start node.
#[must_use]
pub fn points_used(data: &AtlasTreeData, loadout: &AtlasLoadout) -> usize {
    loadout
        .nodes
        .iter()
        .filter(|&&id| id != data.start_node)
        .count()
}

/// Returns point usage and budget for `loadout` against `data`.
///
/// Over-budget allocations are permitted and reported via [`AtlasPoints::is_over_budget`].
#[must_use]
pub fn points(data: &AtlasTreeData, loadout: &AtlasLoadout) -> AtlasPoints {
    AtlasPoints {
        used: points_used(data, loadout),
        budget: data.points as usize,
    }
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
/// Returns an empty vector when `target` is the free start node or is not allocated.
#[must_use]
pub fn refund_preview(data: &AtlasTreeData, loadout: &AtlasLoadout, target: u32) -> Vec<u32> {
    if target == data.start_node || !loadout.nodes.contains(&target) {
        return Vec::new();
    }
    let remaining: Vec<u32> = loadout
        .nodes
        .iter()
        .copied()
        .filter(|&id| id != target && id != data.start_node)
        .collect();
    let connected: BTreeSet<u32> = data
        .tree
        .validate_allocated_from_roots_with(&[data.start_node], &remaining, |id| {
            data.tree.neighbors(id)
        })
        .into_iter()
        .collect();

    let mut removed = vec![target];
    removed.extend(
        loadout
            .nodes
            .iter()
            .copied()
            .filter(|&id| id != target && id != data.start_node && !connected.contains(&id)),
    );
    removed
}

/// Refunds `target` and every allocated node no longer connected to the free start node, clearing
/// choices on all removed nodes.
///
/// Returns every removed node ID (`target` first, then orphaned nodes in ascending ID order), or
/// an empty vector if `target` is not currently allocated.
///
/// # Errors
///
/// Returns [`AtlasError::CannotRefundStartNode`] if `target` is `data.start_node`, or
/// [`AtlasError::UnknownNode`] if `target` does not exist in `data`.
pub fn refund(
    data: &AtlasTreeData,
    loadout: &mut AtlasLoadout,
    target: u32,
) -> Result<Vec<u32>, AtlasError> {
    if target == data.start_node {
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
        return Some(AtlasNodeStats::Chosen {
            header: &node.stats,
            variant,
        });
    }
    Some(AtlasNodeStats::Unchosen {
        header: &node.stats,
        options: &node.variants,
    })
}

/// Validates that every node in `loadout` exists in `data` and every selected choice belongs to an
/// allocated choice node offering that effect.
///
/// # Errors
///
/// Returns [`AtlasError::UnknownNodes`] listing every unrecognized node ID,
/// [`AtlasError::ChoiceNodeNotAllocated`] if a choice targets an unallocated node,
/// [`AtlasError::NotAChoiceNode`] if a choice targets a node without variants, or
/// [`AtlasError::InvalidChoiceEffect`] if a choice selects an effect not offered by that node.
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
    Ok(())
}
