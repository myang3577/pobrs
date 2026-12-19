//! The shortest path from the allocated nodes to a node, as upstream `PassiveSpec.lua` builds it.

use rustc_hash::{FxHashMap, FxHashSet};

use super::locked::is_unlocked;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::overlay::{WeaponSet, WeaponSetNodes};
use crate::scene::NodeSet;

/// The search state of a breadth-first search from one node.
struct Search {
    parents: FxHashMap<u32, u32>,
    queue: Vec<u32>,
    seen: FxHashSet<u32>,
}

impl Search {
    fn from(start: u32) -> Self {
        let mut seen = FxHashSet::default();
        seen.insert(start);
        Self {
            parents: FxHashMap::default(),
            queue: vec![start],
            seen,
        }
    }

    fn visit(&mut self, id: u32, parent: u32) {
        if self.seen.insert(id) {
            self.parents.insert(id, parent);
            self.queue.push(id);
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

/// Whether a node always stays in the main tree in `PoE` 2 (`PassiveSpec.lua`): an ascendancy
/// node, a keystone, a jewel socket, or a start.
fn stays_main(node: &GraphNode) -> bool {
    node.ascendancy_name.is_some()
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
    unconnected: &'a NodeSet,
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
        unconnected: &'a NodeSet,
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
        self.unconnected.contains(&id)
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

    /// An allocated node that a path can start from: no mastery and no locked node.
    fn is_allocated_anchor(&self, id: u32) -> bool {
        self.allocated.contains(&id)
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

    /// Whether a path can cross the unallocated node. In a weapon set, it does not cross the
    /// global keystones and sockets.
    fn is_crossable(&self, id: u32, in_set: bool) -> bool {
        if self.allocated.contains(&id) {
            return false;
        }
        let Some(node) = self.graph.node(id) else {
            return false;
        };
        let blocked = match node.kind {
            NodeStyle::Mastery | NodeStyle::Start => true,
            NodeStyle::Keystone | NodeStyle::Socket => in_set,
            NodeStyle::Normal | NodeStyle::Notable => false,
        };
        !blocked && !self.is_locked(node)
    }

    fn stays_main(&self, id: u32) -> bool {
        self.graph.node(id).is_some_and(stays_main)
    }

    /// The anchor next to `id`. A main tree anchor wins over a weapon set anchor.
    fn best_anchor(&self, id: u32, mode: Option<WeaponSet>, require_main: bool) -> Option<u32> {
        let mut first = None;
        for next in self.neighbors(id) {
            if self.is_anchor(next, mode, require_main) {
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
        let mut head = 0;
        while let Some(&current) = search.queue.get(head) {
            head += 1;
            for next in self.neighbors(current) {
                if !self.is_allocated_anchor(next) {
                    continue;
                }
                match self.weapon_sets.set_of(next) {
                    None => return search.chain(current),
                    Some(set) if set == anchor_set => search.visit(next, current),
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

    /// A breadth-first search from the target. The first node next to an anchor ends it.
    fn search_path(&self, target: u32, mode: Option<WeaponSet>) -> Option<Vec<u32>> {
        let in_set = mode.is_some();
        let mut search = Search::from(target);
        let mut head = 0;
        while let Some(&current) = search.queue.get(head) {
            head += 1;
            let require_main = in_set && self.stays_main(current);
            if let Some(anchor) = self.best_anchor(current, mode, require_main) {
                return Some(self.with_promotion(anchor, mode, search.chain(current)));
            }
            for next in self.neighbors(current) {
                if !search.seen.contains(&next)
                    && self.is_crossable(next, in_set)
                    && (!require_main || self.stays_main(next))
                {
                    search.visit(next, current);
                }
            }
        }
        None
    }

    /// The nodes of the shortest path from an allocated node to `target`, from the allocated
    /// side to the target, in allocation mode `mode` (`None` is the main tree). A main tree
    /// path from a weapon set branch puts that branch first; a weapon set path starts from the
    /// main tree or the set and does not cross an unallocated keystone or socket. A mastery is a
    /// leaf, and no path touches a node whose unlock constraint is unmet. A node that a jewel
    /// lets the spec allocate without a path is the whole path, as upstream `PassiveSpec:AllocNode`
    /// allocates it alone.
    ///
    /// Empty when the target is allocated, and `None` when no path reaches it.
    #[must_use]
    pub fn path_in(&self, target: u32, mode: Option<WeaponSet>) -> Option<Vec<u32>> {
        if self.allocated.contains(&target) {
            return Some(Vec::new());
        }
        let node = self.graph.node(target)?;
        if self.allocated.is_empty() || node.kind == NodeStyle::Start || self.is_locked(node) {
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
