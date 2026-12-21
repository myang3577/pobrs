//! The shortest path from the allocated nodes to a node, as upstream `PassiveSpec.lua` builds it.

use std::collections::VecDeque;

use rustc_hash::FxHashMap;

use super::locked::is_unlocked;
use super::unconnected::UnconnectedNodes;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::overlay::{WeaponSet, WeaponSetNodes};
use crate::scene::NodeSet;

/// The search state of a 0-1 breadth-first search from one node. It takes the nodes in order of
/// cost.
struct Search {
    parents: FxHashMap<u32, u32>,
    costs: FxHashMap<u32, u32>,
    queue: VecDeque<u32>,
}

impl Search {
    fn from(start: u32) -> Self {
        let mut costs = FxHashMap::default();
        costs.insert(start, 0);
        Self {
            parents: FxHashMap::default(),
            costs,
            queue: VecDeque::from([start]),
        }
    }

    fn next(&mut self) -> Option<u32> {
        self.queue.pop_front()
    }

    /// Reaches node `id` from `parent` for `cost` (0 or 1) more, when that is cheaper than before.
    fn visit(&mut self, id: u32, parent: u32, cost: u32) {
        let total = self.costs.get(&parent).copied().unwrap_or_default() + cost;
        if self.costs.get(&id).is_some_and(|&known| known <= total) {
            return;
        }
        self.costs.insert(id, total);
        self.parents.insert(id, parent);
        if cost == 0 {
            self.queue.push_front(id);
        } else {
            self.queue.push_back(id);
        }
    }

    /// The nodes from `from` back to the start of the search, in order.
    fn chain(&self, from: u32) -> Vec<u32> {
        let mut chain = vec![from];
        let mut next = self.parents.get(&from);
        while let Some(&id) = next {
            chain.push(id);
            next = self.parents.get(&id);
        }
        chain
    }
}

/// Whether a node always stays in the main tree in `PoE` 2 (`PassiveSpec.lua:1123`): an
/// ascendancy node without `only_weapon_set`, a notable with a jewel socket, a keystone, a jewel
/// socket, or a start.
fn stays_main(node: &GraphNode) -> bool {
    (node.ascendancy_name.is_some() && !node.only_weapon_set)
        || node.contain_jewel_socket
        || matches!(
            node.kind,
            NodeStyle::Keystone | NodeStyle::Socket | NodeStyle::Start
        )
}

/// Finds the paths of a build through its tree.
#[derive(Debug, Clone, Copy)]
pub struct PathFinder<'a> {
    graph: &'a TreeGraph,
    allocated: &'a NodeSet,
    weapon_sets: &'a WeaponSetNodes,
    unconnected: &'a UnconnectedNodes,
}

impl<'a> PathFinder<'a> {
    /// The paths through `graph` from the `allocated` nodes, which `weapon_sets` split into the
    /// main tree and the weapon sets. Jewels let the spec allocate the `unconnected` nodes
    /// without a path.
    #[must_use]
    pub fn new(
        graph: &'a TreeGraph,
        allocated: &'a NodeSet,
        weapon_sets: &'a WeaponSetNodes,
        unconnected: &'a UnconnectedNodes,
    ) -> Self {
        Self {
            graph,
            allocated,
            weapon_sets,
            unconnected,
        }
    }

    /// The graph.
    #[must_use]
    pub fn graph(&self) -> &'a TreeGraph {
        self.graph
    }

    /// The allocated nodes.
    #[must_use]
    pub fn allocated(&self) -> &'a NodeSet {
        self.allocated
    }

    /// The nodes of each weapon set.
    #[must_use]
    pub fn weapon_sets(&self) -> &'a WeaponSetNodes {
        self.weapon_sets
    }

    /// Whether a jewel lets the spec allocate node `id` without a path, as upstream
    /// `intuitiveLeapLikesAffecting` (Intuitive Leap, Thread of Hope, Impossible Escape).
    #[must_use]
    pub fn allocates_without_path(&self, id: u32) -> bool {
        self.unconnected.contains(id)
    }

    /// The nodes next to node `id` that a path can use. A build cannot allocate a variant
    /// preview, so no path crosses its edges.
    pub fn neighbors(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let open = self
            .graph
            .node(id)
            .is_some_and(|node| !node.is_variant_preview());
        self.graph
            .neighbors(id)
            .filter(move |&next| open && !self.is_preview(next))
    }

    fn is_preview(&self, id: u32) -> bool {
        self.graph
            .node(id)
            .is_some_and(GraphNode::is_variant_preview)
    }

    /// Whether the unlock constraint of the node is unmet. Upstream neither crosses nor ends at
    /// such a node, and does not start a path from it.
    fn is_locked(&self, node: &GraphNode) -> bool {
        !is_unlocked(&node.unlock_nodes, self.allocated, false)
    }

    /// An allocated node that a path can start from: no mastery, no locked node, and no node that a
    /// jewel holds without a link to a start (upstream `rootList`).
    fn is_allocated_anchor(&self, id: u32) -> bool {
        self.allocated.contains(&id)
            && !self.unconnected.is_floating(id)
            && self
                .graph
                .node(id)
                .is_some_and(|node| node.kind != NodeStyle::Mastery && !self.is_locked(node))
    }

    /// An allocated node that a path in `mode` can start from. In a weapon set, a path starts
    /// from the main tree or from the nodes of the set, and from the main tree only when
    /// `require_main`.
    fn is_anchor(&self, id: u32, mode: Option<WeaponSet>, require_main: bool) -> bool {
        if !self.is_allocated_anchor(id) {
            return false;
        }
        let Some(mode) = mode else {
            return true;
        };
        match self.weapon_sets.set_of(id) {
            None => true,
            Some(set) => !require_main && set == mode,
        }
    }

    /// The points that a path pays to cross node `id`, or `None` when it cannot cross it. An
    /// unallocated node costs 1; in a weapon set, a path does not cross the global keystones and
    /// sockets. A main tree node that a jewel holds without a link to a start costs nothing, as
    /// upstream paths through allocated nodes for free.
    fn crossing_cost(&self, id: u32, in_set: bool) -> Option<u32> {
        let cost = if !self.allocated.contains(&id) {
            1
        } else if self.unconnected.is_floating(id) && self.weapon_sets.set_of(id).is_none() {
            0
        } else {
            return None;
        };
        let node = self.graph.node(id)?;
        let blocked = (node.only_weapon_set && !in_set)
            || match node.kind {
                NodeStyle::Mastery | NodeStyle::Start => true,
                NodeStyle::Keystone | NodeStyle::Socket => in_set && cost > 0,
                NodeStyle::Normal | NodeStyle::Notable => false,
            };
        (!blocked && !self.is_locked(node)).then_some(cost)
    }

    fn stays_main(&self, id: u32) -> bool {
        self.graph.node(id).is_some_and(stays_main)
    }

    /// Whether a path can step from `from` (closer to the allocated root) to `to` (closer to the
    /// target) across ascendancy boundaries (`PassiveSpec.lua:1596`): nodes in the same
    /// ascendancy (or both main-tree), or stepping out from an allocated ascendancy anchor (such
    /// as Path Seeker's `Path of the Sorceress`) onto a main-tree node.
    fn can_step_ascendancy(&self, from: u32, to: u32, from_is_anchor: bool) -> bool {
        let (Some(from_node), Some(to_node)) = (self.graph.node(from), self.graph.node(to)) else {
            return false;
        };
        from_node.ascendancy_name == to_node.ascendancy_name
            || (from_is_anchor && to_node.ascendancy_name.is_none())
    }

    /// The anchor next to `id`. A main tree anchor wins over a weapon set anchor.
    fn best_anchor(&self, id: u32, mode: Option<WeaponSet>, require_main: bool) -> Option<u32> {
        let mut first = None;
        for next in self.neighbors(id) {
            if self.is_anchor(next, mode, require_main) && self.can_step_ascendancy(next, id, true)
            {
                if self.weapon_sets.set_of(next).is_none() {
                    return Some(next);
                }
                first.get_or_insert(next);
            }
        }
        first
    }

    /// The shortest allocated branch of the weapon set of `anchor` from an allocated main tree
    /// node to `anchor`, from the main side to `anchor`. A path in the main tree promotes that
    /// branch back to the main tree.
    fn promotion_branch(&self, anchor: u32) -> Vec<u32> {
        let Some(anchor_set) = self.weapon_sets.set_of(anchor) else {
            return Vec::new();
        };
        let mut search = Search::from(anchor);
        while let Some(current) = search.next() {
            for next in self.neighbors(current) {
                if !self.is_allocated_anchor(next) {
                    continue;
                }
                match self.weapon_sets.set_of(next) {
                    None => return search.chain(current),
                    Some(set) if set == anchor_set => search.visit(next, current, 1),
                    Some(_) => {}
                }
            }
        }
        vec![anchor]
    }

    /// `path` with the weapon set branch of `anchor` before it, when a path in the main tree
    /// starts from a weapon set node.
    fn with_promotion(&self, anchor: u32, mode: Option<WeaponSet>, path: Vec<u32>) -> Vec<u32> {
        if mode.is_some() || self.weapon_sets.set_of(anchor).is_none() {
            return path;
        }
        let mut promoted = self.promotion_branch(anchor);
        promoted.extend(path);
        promoted
    }

    fn expand_neighbors(
        &self,
        search: &mut Search,
        current: u32,
        in_set: bool,
        require_main: bool,
    ) {
        for next in self.neighbors(current) {
            if (require_main && !self.stays_main(next))
                || !self.can_step_ascendancy(next, current, false)
            {
                continue;
            }
            if let Some(cost) = self.crossing_cost(next, in_set) {
                search.visit(next, current, cost);
            }
        }
    }

    /// A 0-1 breadth-first search from the target. The first node next to an anchor ends it.
    fn search_path(&self, target: u32, mode: Option<WeaponSet>) -> Option<Vec<u32>> {
        let in_set = mode.is_some();
        let mut search = Search::from(target);
        while let Some(current) = search.next() {
            let require_main = in_set && self.stays_main(current);
            if let Some(anchor) = self.best_anchor(current, mode, require_main) {
                return Some(self.with_promotion(anchor, mode, search.chain(current)));
            }
            self.expand_neighbors(&mut search, current, in_set, require_main);
        }
        None
    }

    /// The nodes of the shortest path from an allocated node to `target`, from the allocated
    /// side to the target, in allocation mode `mode` (`None` is the main tree). A main tree
    /// path from a weapon set branch puts that branch first; a weapon set path starts from the
    /// main tree or the set and does not cross an unallocated keystone or socket. A mastery is a
    /// leaf, and no path touches a node whose unlock constraint is unmet. A node that a jewel
    /// lets the spec allocate without a path is the whole path, as upstream `PassiveSpec:AllocNode`
    /// allocates it alone. No path starts from such a node when it is allocated without a link to
    /// a start, but a main tree path crosses it.
    ///
    /// Empty when the target is allocated, and `None` when no path reaches it.
    #[must_use]
    pub fn path_in(&self, target: u32, mode: Option<WeaponSet>) -> Option<Vec<u32>> {
        if self.allocated.contains(&target) {
            return Some(Vec::new());
        }
        let node = self.graph.node(target)?;
        if node.only_weapon_set && mode.is_none() {
            return None;
        }
        if node.kind == NodeStyle::Start || self.is_locked(node) {
            return None;
        }
        // Detached quest reward nodes can be allocated on their own (`PassiveSpec.lua:2243`).
        if node.free_allocate && self.graph.edges_of(target).is_empty() {
            return Some(vec![target]);
        }
        if self.allocated.is_empty() {
            return None;
        }
        if self.allocates_without_path(target) {
            return Some(vec![target]);
        }
        if node.kind == NodeStyle::Mastery {
            let anchor = self.best_anchor(target, mode, false)?;
            return Some(self.with_promotion(anchor, mode, vec![target]));
        }
        self.search_path(target, mode)
    }
}
