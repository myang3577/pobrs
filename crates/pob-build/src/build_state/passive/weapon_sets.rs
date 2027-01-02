//! `PoE` 2 passive tree weapon-set allocation, promotion, and reachability rules.

use std::collections::{HashMap, HashSet, VecDeque};

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::root_nodes;
use crate::BuildError;

/// Highest valid weapon-set allocation mode (`0` = main, `1` = Set 1, `2` = Set 2, `3` = Set 3).
const MAX_WEAPON_SET: u32 = 3;

/// Validates `weapon_set` for `game`.
pub(super) fn validate_weapon_set(game: Game, weapon_set: u32) -> Result<(), BuildError> {
    if weapon_set > MAX_WEAPON_SET {
        return Err(BuildError::InvalidInput(format!(
            "weapon set {weapon_set} is invalid (expected 0, 1, 2, or 3)"
        )));
    }
    if weapon_set > 0 && game != Game::Poe2 {
        return Err(BuildError::InvalidInput(
            "weapon set passive allocation is only supported for PoE 2".to_owned(),
        ));
    }
    Ok(())
}

/// Returns the weapon set (`1` or `2`) owning `node_id`, or `0` for main tree nodes.
pub(super) fn node_weapon_set(spec: &TreeSpec, node_id: u32) -> u32 {
    for (&set_id, nodes) in &spec.weapon_sets {
        if nodes.contains(&node_id) {
            return set_id;
        }
    }
    0
}

/// Ascendancy (unless `only_weapon_set`), jewel-socket notable, keystone, jewel socket, and start
/// nodes stay in the main tree (`PassiveSpec.lua:1123`).
pub(super) fn stays_main(tree: Option<&PassiveTreeData>, node_id: u32) -> bool {
    tree.and_then(|t| t.node(node_id)).is_some_and(|node| {
        (node.ascendancy_name.is_some() && !node.only_weapon_set)
            || node.contain_jewel_socket
            || matches!(
                node.kind,
                NodeKind::Keystone
                    | NodeKind::JewelSocket
                    | NodeKind::ClassStart
                    | NodeKind::AscendancyStart
            )
    })
}

/// Rejects unallocated `only_weapon_set` nodes when allocating in main-tree mode
/// (`PassiveSpec.lua:1107-1110`).
pub(super) fn ensure_weapon_set_allocatable(
    spec: &TreeSpec,
    tree: Option<&PassiveTreeData>,
    node_ids: &[u32],
    weapon_set: u32,
) -> Result<(), BuildError> {
    if weapon_set > 0 {
        return Ok(());
    }
    let Some(tree) = tree else {
        return Ok(());
    };
    if let Some(&id) = node_ids.iter().find(|&&id| {
        !spec.nodes.contains(&id) && tree.node(id).is_some_and(|node| node.only_weapon_set)
    }) {
        return Err(BuildError::InvalidInput(format!(
            "passive node {id} can only be allocated to a weapon set"
        )));
    }
    Ok(())
}

/// Allocated `only_weapon_set` siblings of `new_ids` sharing an allocated parent and the same
/// weapon set (`PassiveSpec.lua:1151-1169`). Allocating a new one replaces them.
pub(super) fn other_weapon_set_siblings(
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    new_ids: &[u32],
    weapon_set: u32,
) -> Vec<u32> {
    if weapon_set == 0 {
        return Vec::new();
    }
    let mut others = Vec::new();
    for &id in new_ids {
        if !tree.node(id).is_some_and(|node| node.only_weapon_set) {
            continue;
        }
        let Some(parent) = tree
            .neighbors(id)
            .into_iter()
            .find(|&neighbor| neighbor != id && spec.nodes.contains(&neighbor))
        else {
            continue;
        };
        for sibling in tree.neighbors(parent) {
            if sibling != id
                && !new_ids.contains(&sibling)
                && spec.nodes.contains(&sibling)
                && tree.node(sibling).is_some_and(|node| node.only_weapon_set)
                && node_weapon_set(spec, sibling) == weapon_set
            {
                others.push(sibling);
            }
        }
    }
    others.sort_unstable();
    others.dedup();
    others
}

/// Removes `ids` from all weapon-set lists and drops any empty entries.
pub(super) fn remove_from_weapon_sets(spec: &mut TreeSpec, ids: &[u32]) {
    for nodes in spec.weapon_sets.values_mut() {
        nodes.retain(|id| !ids.contains(id));
    }
    spec.weapon_sets.retain(|_, nodes| !nodes.is_empty());
}

/// Validates that any newly allocated `stays_main` node is reachable on the main tree when
/// allocating in weapon-set mode (`PassiveSpec.lua` `CanPathThroughAllocMode`).
fn validate_stays_main_reachable(
    spec: &TreeSpec,
    tree: Option<&PassiveTreeData>,
    new_ids: &[u32],
) -> Result<(), BuildError> {
    let Some(tree) = tree else {
        return Ok(());
    };
    let main_new: Vec<u32> = new_ids
        .iter()
        .copied()
        .filter(|&id| stays_main(Some(tree), id))
        .collect();
    if main_new.is_empty() {
        return Ok(());
    }
    let roots = root_nodes(tree, spec);
    if roots.is_empty() {
        return Ok(());
    }
    let main_reachable = reachable_for_set(tree, &roots, spec, 0, |id| tree.neighbors(id));
    for id in main_new {
        if !main_reachable.contains(&id) {
            return Err(BuildError::InvalidInput(format!(
                "passive node {id} must connect to the main passive tree"
            )));
        }
    }
    Ok(())
}

/// Assigns eligible newly allocated nodes to weapon set `set` (`1` or `2`).
///
/// Rejects weapon-set allocations that would leave a main-only node (keystone, jewel socket, or
/// ascendancy node) reachable only through weapon-set nodes.
pub(super) fn assign_weapon_set(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    new_ids: &[u32],
    set: u32,
) -> Result<(), BuildError> {
    if set == 0 {
        return Ok(());
    }
    let eligible: Vec<u32> = new_ids
        .iter()
        .copied()
        .filter(|&id| !stays_main(tree, id))
        .collect();
    if !eligible.is_empty() {
        remove_from_weapon_sets(spec, &eligible);
        let entry = spec.weapon_sets.entry(set).or_default();
        for id in eligible {
            if !entry.contains(&id) {
                entry.push(id);
            }
        }
    }
    validate_stays_main_reachable(spec, tree, new_ids)
}

fn trace_bridge(parent: &HashMap<u32, u32>, spec: &TreeSpec, target: u32, set_id: u32) -> Vec<u32> {
    let mut bridge = Vec::new();
    let mut cursor = target;
    while let Some(&prev) = parent.get(&cursor) {
        if node_weapon_set(spec, prev) == set_id {
            bridge.push(prev);
        }
        cursor = prev;
    }
    bridge
}

/// Finds the shortest bridge of allocated weapon-set nodes from `main_reachable` to `target`.
fn weapon_set_bridge(
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    main_reachable: &HashSet<u32>,
    target: u32,
    set_id: u32,
) -> Option<Vec<u32>> {
    let allocated: HashSet<u32> = spec.nodes.iter().copied().collect();
    let mut visited: HashSet<u32> = main_reachable.clone();
    let mut parent: HashMap<u32, u32> = HashMap::new();
    let mut queue: VecDeque<u32> = main_reachable.iter().copied().collect();
    while let Some(current) = queue.pop_front() {
        if current == target {
            return Some(trace_bridge(&parent, spec, target, set_id));
        }
        if tree
            .node(current)
            .is_some_and(|n| n.kind == NodeKind::Mastery)
        {
            continue;
        }
        for next in tree.neighbors(current) {
            let mode = node_weapon_set(spec, next);
            let allowed = allocated.contains(&next)
                && (mode == 0 || mode == set_id)
                && tree.node(next).is_none_or(|n| !n.only_weapon_set)
                && is_unlocked(tree, spec, next);
            if allowed && visited.insert(next) {
                parent.insert(next, current);
                queue.push_back(next);
            }
        }
    }
    None
}

/// Promotes weapon-set nodes in `ids` (and any weapon-set branch bridging them to main) to main.
pub(super) fn promote_branch(spec: &mut TreeSpec, tree: Option<&PassiveTreeData>, ids: &[u32]) {
    let promotable: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|&id| {
            tree.and_then(|t| t.node(id))
                .is_none_or(|node| !node.only_weapon_set)
        })
        .collect();
    remove_from_weapon_sets(spec, &promotable);
    let Some(tree) = tree else {
        return;
    };
    if spec.weapon_sets.is_empty() {
        return;
    }
    let roots = root_nodes(tree, spec);
    if roots.is_empty() {
        return;
    }
    let main_reachable: HashSet<u32> =
        reachable_for_set(tree, &roots, spec, 0, |id| tree.neighbors(id))
            .into_iter()
            .collect();
    let set_ids: Vec<u32> = spec.weapon_sets.keys().copied().collect();
    let mut promoted = Vec::new();
    for &id in ids {
        if !spec.nodes.contains(&id) || main_reachable.contains(&id) || tree.node(id).is_none() {
            continue;
        }
        for &set_id in &set_ids {
            if let Some(bridge) = weapon_set_bridge(tree, spec, &main_reachable, id, set_id) {
                promoted.extend(bridge);
                break;
            }
        }
    }
    if !promoted.is_empty() {
        remove_from_weapon_sets(spec, &promoted);
    }
}

/// Whether the unlock constraint of `node_id` is met: each node of the constraint is allocated.
pub(super) fn is_unlocked(tree: &PassiveTreeData, spec: &TreeSpec, node_id: u32) -> bool {
    tree.node(node_id)
        .is_none_or(|node| node.unlock_nodes.iter().all(|id| spec.nodes.contains(id)))
}

/// Allocated nodes reachable from `roots` through main nodes only (`set == 0`) or main plus `set`.
/// A node whose unlock constraint is unmet is not reachable and connects no other node
/// (`PassiveSpec.lua` `isUnlockConstraintMet`).
pub(super) fn reachable_for_set<F, I>(
    tree: &PassiveTreeData,
    roots: &[u32],
    spec: &TreeSpec,
    set: u32,
    neighbors: F,
) -> Vec<u32>
where
    F: Fn(u32) -> I,
    I: IntoIterator<Item = u32>,
{
    let allowed: Vec<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|&id| {
            let mode = node_weapon_set(spec, id);
            (mode == 0 || (set > 0 && mode == set)) && is_unlocked(tree, spec, id)
        })
        .collect();
    tree.validate_allocated_from_roots_with(roots, &allowed, neighbors)
}

/// Unallocates the nodes of `before` that `linked` no longer finds in `spec`, and returns them in
/// ascending order. A node that goes can be the unlock constraint of a node that stayed, so it
/// looks again until no node goes.
pub(super) fn unallocate_orphans(
    spec: &mut TreeSpec,
    before: impl IntoIterator<Item = u32>,
    linked: impl Fn(&TreeSpec) -> HashSet<u32>,
) -> Vec<u32> {
    let before: HashSet<u32> = before.into_iter().collect();
    let mut orphans = Vec::new();
    loop {
        let after = linked(spec);
        let (gone, kept): (Vec<u32>, Vec<u32>) = spec
            .nodes
            .iter()
            .partition(|id| before.contains(id) && !after.contains(id));
        if gone.is_empty() {
            break;
        }
        spec.nodes = kept;
        orphans.extend(gone);
    }
    orphans.sort_unstable();
    orphans
}

/// Allocated nodes reachable under their own weapon-set graph: a main node through main nodes, a
/// node of set `m` through main nodes and nodes of set `m` (`PassiveSpec:CanPathThroughAllocMode`).
pub(super) fn reachable_allocated_with<F, I>(
    tree: &PassiveTreeData,
    roots: &[u32],
    spec: &TreeSpec,
    neighbors: F,
) -> Vec<u32>
where
    F: Fn(u32) -> I,
    I: IntoIterator<Item = u32>,
{
    let mut keep = reachable_for_set(tree, roots, spec, 0, &neighbors);
    if spec.weapon_sets.is_empty() {
        return keep;
    }
    for (&set_id, set_nodes) in &spec.weapon_sets {
        let reachable = reachable_for_set(tree, roots, spec, set_id, &neighbors);
        keep.extend(reachable.into_iter().filter(|id| set_nodes.contains(id)));
    }
    keep.sort_unstable();
    keep.dedup();
    keep
}
