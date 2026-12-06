//! Start-node migration and pruning when the character class or ascendancy changes, and start
//! node resolution for passive tree URL imports.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::tree_url::DecodedTreeUrl;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};
use pob_poe1::calc::ClusterSubgraphs;

use super::cluster::neighbors_with_clusters;
use super::weapon_sets::{reachable_allocated_with, remove_from_weapon_sets};
use super::{root_nodes, root_nodes_for};
use crate::AppError;
use crate::evaluate::active_spec;

/// Previous class and ascendancy captured before header updates are applied.
pub(in crate::state) struct OldClassState {
    class_id: Option<u32>,
    ascendancy_name: Option<String>,
}

impl OldClassState {
    /// Captures the class id and ascendancy name from `doc` and `tree` before an edit.
    pub(in crate::state) fn capture(doc: &BuildDocument, tree: &PassiveTreeData) -> Self {
        let spec = active_spec(doc);
        let class_id = spec.and_then(|s| s.class_id).or_else(|| {
            let name = doc.meta.class_name.as_deref()?;
            tree.classes
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .map(|c| c.id)
        });
        let ascendancy_name = doc.meta.ascend_class_name.clone().or_else(|| {
            let cid = class_id?;
            let aid = usize::try_from(spec?.ascend_class_id?.checked_sub(1)?).ok()?;
            tree.classes
                .iter()
                .find(|c| c.id == cid)?
                .ascendancies
                .get(aid)
                .map(|asc| asc.name.clone())
        });
        Self {
            class_id,
            ascendancy_name,
        }
    }
}

fn class_start_node(tree: &PassiveTreeData, class_id: Option<u32>) -> Option<u32> {
    let id = class_id?;
    tree.classes
        .iter()
        .find(|cls| cls.id == id)
        .and_then(|cls| cls.start_node)
}

fn ascendancy_name_for(tree: &PassiveTreeData, spec: &TreeSpec) -> Option<String> {
    let cid = spec.class_id?;
    let aid = usize::try_from(spec.ascend_class_id?.checked_sub(1)?).ok()?;
    tree.classes
        .iter()
        .find(|cls| cls.id == cid)?
        .ascendancies
        .get(aid)
        .map(|asc| asc.name.clone())
}

fn ascendancy_start_node(tree: &PassiveTreeData, asc_name: &str) -> Option<u32> {
    tree.nodes
        .iter()
        .find(|node| {
            node.kind == NodeKind::AscendancyStart
                && node
                    .ascendancy_name
                    .as_deref()
                    .is_some_and(|name| name.eq_ignore_ascii_case(asc_name))
        })
        .map(|node| node.id)
}

fn opt_eq_ignore_ascii_case(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        (None, None) => true,
        _ => false,
    }
}

fn is_removed_asc_node(node: &TreeNode, old_asc: Option<&str>, new_asc: Option<&str>) -> bool {
    if node.kind == NodeKind::AscendancyStart {
        return !opt_eq_ignore_ascii_case(node.ascendancy_name.as_deref(), new_asc);
    }
    let Some(old_name) = old_asc else {
        return false;
    };
    node.ascendancy_name
        .as_deref()
        .is_some_and(|name| name.eq_ignore_ascii_case(old_name))
}

fn push_unique(nodes: &mut Vec<u32>, id: Option<u32>) {
    if let Some(id) = id
        && !nodes.contains(&id)
    {
        nodes.push(id);
    }
}

/// Swaps class/ascendancy start nodes, drops old ascendancy nodes, and prunes disconnected nodes.
pub(in crate::state) fn migrate_class_nodes(
    spec: &mut TreeSpec,
    tree: &PassiveTreeData,
    subgraphs: Option<&ClusterSubgraphs>,
    old: &OldClassState,
    class_changed: bool,
    asc_changed: bool,
) {
    if !class_changed && !asc_changed {
        return;
    }
    let old_class_start = class_start_node(tree, old.class_id);
    let new_class_start = class_start_node(tree, spec.class_id);
    let new_asc_name = ascendancy_name_for(tree, spec);
    let new_asc_start = new_asc_name
        .as_deref()
        .and_then(|name| ascendancy_start_node(tree, name));

    let old_roots = root_nodes_for(tree, spec, old.class_id);
    let linked_before = (!old_roots.is_empty()).then(|| {
        reachable_allocated_with(tree, &old_roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        })
    });

    let before_nodes = spec.nodes.clone();
    if class_changed {
        spec.nodes.retain(|&id| {
            if Some(id) == new_class_start {
                return true;
            }
            Some(id) != old_class_start
                && tree.node(id).is_none_or(|node| {
                    node.kind != NodeKind::ClassStart && node.ascendancy_name.is_none()
                })
        });
    } else if asc_changed {
        spec.nodes.retain(|&id| {
            tree.node(id).is_none_or(|node| {
                !is_removed_asc_node(
                    node,
                    old.ascendancy_name.as_deref(),
                    new_asc_name.as_deref(),
                )
            })
        });
    }

    push_unique(&mut spec.nodes, new_class_start);
    push_unique(&mut spec.nodes, new_asc_start);

    let roots = root_nodes(tree, spec);
    if let (false, Some(before)) = (roots.is_empty(), linked_before) {
        let linked_after = reachable_allocated_with(tree, &roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        });
        spec.nodes
            .retain(|id| !before.contains(id) || linked_after.contains(id));
    }

    let removed: Vec<u32> = before_nodes
        .into_iter()
        .filter(|id| !spec.nodes.contains(id))
        .collect();
    if !removed.is_empty() {
        remove_from_weapon_sets(spec, &removed);
        spec.mastery_effects
            .retain(|(mastery, _)| !removed.contains(mastery));
    }
}

/// Returns whether `id` is a class or ascendancy start node in `tree`.
pub(crate) fn is_start_node(tree: &PassiveTreeData, id: u32) -> bool {
    tree.node(id)
        .is_some_and(|node| matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart))
}

/// Validated class and regular node updates prepared from a decoded passive tree URL.
pub(super) struct DecodedSpecUpdate {
    pub(super) class_name: String,
    pub(super) ascend_class_name: Option<String>,
    nodes: Vec<u32>,
}

/// Validates the class, ascendancy, and secondary ascendancy of `decoded` against `tree`, and
/// resolves start nodes and valid regular node IDs.
pub(super) fn resolve_decoded_tree_url(
    decoded: &DecodedTreeUrl,
    tree: &PassiveTreeData,
) -> Result<DecodedSpecUpdate, AppError> {
    let cls = tree
        .classes
        .iter()
        .find(|c| c.id == u32::from(decoded.class_id))
        .ok_or_else(|| {
            AppError::InvalidInput(format!("unknown class ID {} in tree URL", decoded.class_id))
        })?;
    let ascend_name = resolve_ascendancy_name(cls, decoded.ascend_class_id)?;
    let mut nodes = Vec::new();
    push_unique(&mut nodes, cls.start_node);
    let asc_start = ascend_name
        .as_deref()
        .and_then(|name| ascendancy_start_node(tree, name));
    push_unique(&mut nodes, asc_start);
    push_unique(
        &mut nodes,
        secondary_ascendancy_start_node(tree, decoded.secondary_ascend_class_id)?,
    );
    for &id in &decoded.nodes {
        if tree.node(id).is_some() {
            push_unique(&mut nodes, Some(id));
        }
    }
    Ok(DecodedSpecUpdate {
        class_name: cls.name.clone(),
        ascend_class_name: ascend_name,
        nodes,
    })
}

/// Returns the start node of secondary ascendancy `id`, like upstream
/// `SelectSecondaryAscendClass`. Rejects an unknown non-zero ID when `tree` lists secondary
/// ascendancies.
fn secondary_ascendancy_start_node(
    tree: &PassiveTreeData,
    id: u8,
) -> Result<Option<u32>, AppError> {
    if id == 0 || tree.alternate_ascendancies.is_empty() {
        return Ok(None);
    }
    tree.alternate_ascendancy(u32::from(id))
        .map(|asc| asc.start_node)
        .ok_or_else(|| {
            AppError::InvalidInput(format!("unknown secondary ascendancy ID {id} in tree URL"))
        })
}

fn resolve_ascendancy_name(
    cls: &TreeClass,
    ascend_class_id: u8,
) -> Result<Option<String>, AppError> {
    if ascend_class_id == 0 {
        return Ok(None);
    }
    let idx = usize::from(ascend_class_id - 1);
    let asc = cls.ascendancies.get(idx).ok_or_else(|| {
        AppError::InvalidInput(format!(
            "unknown ascendancy ID {ascend_class_id} for class '{}'",
            cls.name
        ))
    })?;
    Ok(Some(asc.name.clone()))
}

fn mastery_effect_is_valid(tree: &PassiveTreeData, node_id: u32, effect_id: u32) -> bool {
    let Some(node) = tree.node(node_id) else {
        return true;
    };
    node.kind == NodeKind::Mastery
        && (node.mastery_effect_ids.is_empty() || node.mastery_effect_ids.contains(&effect_id))
}

fn filter_decoded_masteries(
    raw_effects: &[(u32, u32)],
    nodes: &[u32],
    tree: &PassiveTreeData,
) -> Vec<(u32, u32)> {
    let mut mastery_effects: Vec<(u32, u32)> = Vec::new();
    for &(node_id, effect_id) in raw_effects {
        if !nodes.contains(&node_id) || !mastery_effect_is_valid(tree, node_id, effect_id) {
            continue;
        }
        mastery_effects.retain(|&(existing, _)| existing != node_id);
        mastery_effects.push((node_id, effect_id));
    }
    mastery_effects
}

/// Applies the validated class and regular nodes of a [`DecodedSpecUpdate`] to `spec`.
///
/// `PoE` 2 has no secondary ascendancies, so like upstream `SelectSecondaryAscendClass` its
/// secondary ascendancy ID stays 0.
pub(super) fn apply_decoded_spec_update(
    game: Game,
    spec: &mut TreeSpec,
    decoded: &DecodedTreeUrl,
    update: DecodedSpecUpdate,
) {
    spec.class_id = Some(u32::from(decoded.class_id));
    spec.ascend_class_id = Some(u32::from(decoded.ascend_class_id));
    spec.secondary_ascend_class_id = match game {
        Game::Poe1 => u32::from(decoded.secondary_ascend_class_id),
        Game::Poe2 => 0,
    };
    if game == Game::Poe2 {
        spec.class_internal_id = Some(u32::from(decoded.class_id));
        spec.ascendancy_internal_id = None;
    }
    spec.nodes = update.nodes;
    spec.mastery_effects.clear();
    spec.weapon_sets.clear();
}

/// Adds the cluster nodes and mastery selections of `decoded` to `spec` and refreshes its URL.
///
/// Call after [`apply_decoded_spec_update`]: like upstream `DecodeURL`, a cluster node ID is kept
/// only when a cluster jewel mounted on the newly allocated sockets (`subgraphs`) generates it.
pub(super) fn finish_decoded_spec_update(
    game: Game,
    spec: &mut TreeSpec,
    decoded: &DecodedTreeUrl,
    tree: &PassiveTreeData,
    subgraphs: Option<&ClusterSubgraphs>,
) {
    for &id in &decoded.cluster_nodes {
        if subgraphs.is_some_and(|mounted| mounted.nodes.iter().any(|node| node.id == id)) {
            push_unique(&mut spec.nodes, Some(id));
        }
    }
    spec.mastery_effects = filter_decoded_masteries(&decoded.mastery_effects, &spec.nodes, tree);
    spec.url = crate::export::encode_spec_url(game, spec, Some(tree)).ok();
}
