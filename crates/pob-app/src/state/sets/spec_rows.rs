//! Rows of the tree spec list and the spec tooltip (upstream `TreeTab` `specSelect.tooltipFunc`,
//! `TreeTab:GetSpecList`, and `PassiveSpecListControl:GetRowValue`).

use std::collections::HashSet;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::{Deserialize, Serialize};

use super::{spec_class_names, spec_pos};
use crate::evaluate::{CLUSTER_NODE_ID_MIN, StatDelta, count_nodes, stat_deltas};
use crate::state::AppState;
use crate::state::passive::{cluster_subgraphs_for, spec_class};
use crate::{AppError, GameBundle, evaluate_build};

/// Upstream ascendancy refunds cost five times the gold of a passive refund.
const ASCENDANCY_REFUND_FACTOR: u64 = 5;

/// One row of the tree spec list. It needs no calculation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeSpecRow {
    /// 1-based position of the spec.
    pub id: u32,
    /// Spec title. Upstream shows `Default` for a spec without one.
    pub title: String,
    /// Class of the spec.
    pub class_name: String,
    /// Ascendancy of the spec. `None` when it has none.
    pub ascendancy_name: Option<String>,
    /// Allocated passive points, without ascendancy and start nodes (`CountAllocNodes`).
    pub points_used: usize,
    /// Display of the tree version, for example `3.28`.
    pub version: String,
    /// Whether the spec uses the target tree version. Upstream prefixes the title of another
    /// version with `[version] `.
    pub version_is_latest: bool,
}

/// The gold and nodes that a switch to another spec of the same class refunds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecRefund {
    /// Gold at the character level of the build.
    pub gold: u64,
    /// Refunded passive nodes.
    pub passive_nodes: u32,
    /// Refunded ascendancy nodes.
    pub ascendancy_nodes: u32,
}

/// What a switch from the active spec to another spec changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpecSwitch {
    /// Stat changes of the build with the other spec active.
    pub deltas: Vec<StatDelta>,
    /// Refund of the switch. `None` for another class or when no node refunds.
    pub refund: Option<SpecRefund>,
}

/// Tooltip of a tree spec in the spec selector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeSpecTooltip {
    /// The row of the spec.
    pub row: TreeSpecRow,
    /// Allocated jewel sockets, cluster jewel sockets included.
    pub jewel_sockets: usize,
    /// The change of a switch to this spec. `None` for the active spec.
    pub switch: Option<SpecSwitch>,
}

fn version_label(version: &str) -> String {
    version.trim().replace('_', ".")
}

/// Display of the tree version of `spec` when it is not the target tree, which upstream
/// `TreeTab:GetSpecList` puts before the spec title as `[version] `. `None` for the target tree.
#[must_use]
pub fn older_tree_version(spec: &TreeSpec, bundle: &GameBundle) -> Option<String> {
    let version = version_label(spec.tree_version.as_deref()?);
    (version != version_label(&bundle.tree.tree_version)).then_some(version)
}

/// `doc` with the spec at `index` active, and the class names of that spec.
fn with_active_spec(doc: &BuildDocument, index: usize, tree: &PassiveTreeData) -> BuildDocument {
    let mut copy = doc.clone();
    copy.active_spec = u32::try_from(index + 1).unwrap_or(u32::MAX);
    if let Some((class_name, ascendancy)) = spec_class_names(tree, &doc.specs[index]) {
        copy.meta.class_name = Some(class_name);
        copy.meta.ascend_class_name = ascendancy;
    }
    copy
}

/// Allocated jewel sockets of the spec at `index`, cluster jewel sockets included.
fn jewel_sockets(doc: &BuildDocument, index: usize, tree: &PassiveTreeData) -> usize {
    let spec = &doc.specs[index];
    let allocated: HashSet<u32> = spec.nodes.iter().copied().collect();
    let in_tree = allocated
        .iter()
        .filter(|&&id| {
            tree.node(id)
                .is_some_and(|node| node.kind == NodeKind::JewelSocket)
        })
        .count();
    if !allocated.iter().any(|&id| id >= CLUSTER_NODE_ID_MIN) {
        return in_tree;
    }
    let in_clusters =
        cluster_subgraphs_for(&with_active_spec(doc, index, tree), tree).map_or(0, |subgraphs| {
            subgraphs
                .nodes
                .iter()
                .filter(|node| {
                    node.id >= CLUSTER_NODE_ID_MIN
                        && node.kind == NodeKind::JewelSocket
                        && allocated.contains(&node.id)
                })
                .count()
        });
    in_tree + in_clusters
}

fn spec_row(
    doc: &BuildDocument,
    bundle: &GameBundle,
    index: usize,
) -> Result<TreeSpecRow, AppError> {
    let spec = &doc.specs[index];
    let tree = bundle.tree_for_version(spec.tree_version.as_deref())?;
    let (class_name, ascendancy_name) = spec_class_names(tree, spec)
        .unwrap_or_else(|| (doc.meta.class_name.clone().unwrap_or_default(), None));
    Ok(TreeSpecRow {
        id: u32::try_from(index + 1).unwrap_or(u32::MAX),
        title: spec.title.clone().unwrap_or_else(|| "Default".to_owned()),
        class_name,
        ascendancy_name,
        points_used: count_nodes(spec, Some(tree)).0.points,
        version: version_label(&tree.tree_version),
        version_is_latest: version_label(&tree.tree_version)
            == version_label(&bundle.tree.tree_version),
    })
}

/// Nodes of `active` that `target` does not allocate, as upstream counts them: no start nodes and
/// no cluster jewel passives. Returns the passive and the ascendancy counts.
fn refunded_nodes(tree: &PassiveTreeData, active: &TreeSpec, target: &TreeSpec) -> (u32, u32) {
    let kept: HashSet<u32> = target.nodes.iter().copied().collect();
    let mut seen = HashSet::new();
    let (mut passive, mut ascendancy) = (0, 0);
    for &id in &active.nodes {
        let Some(node) = tree.node(id) else {
            continue;
        };
        let start = matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart);
        if start || id >= CLUSTER_NODE_ID_MIN || kept.contains(&id) || !seen.insert(id) {
            continue;
        }
        if node.ascendancy_name.is_some() {
            ascendancy += 1;
        } else {
            passive += 1;
        }
    }
    (passive, ascendancy)
}

/// The refund of a switch from the active spec to `target`. `None` for another class or when no
/// node refunds.
fn switch_refund(
    doc: &BuildDocument,
    bundle: &GameBundle,
    active: &TreeSpec,
    target: &TreeSpec,
) -> Result<Option<SpecRefund>, AppError> {
    let tree = bundle.tree_for_version(active.tree_version.as_deref())?;
    let class_id = |spec| spec_class(tree, spec).map(|class| class.id);
    if class_id(active) != class_id(target) {
        return Ok(None);
    }
    let (passive_nodes, ascendancy_nodes) = refunded_nodes(tree, active, target);
    if passive_nodes == 0 && ascendancy_nodes == 0 {
        return Ok(None);
    }
    let price = u64::from(bundle.constants.gold_respec_price(doc.meta.level));
    Ok(Some(SpecRefund {
        gold: price * u64::from(passive_nodes)
            + price * ASCENDANCY_REFUND_FACTOR * u64::from(ascendancy_nodes),
        passive_nodes,
        ascendancy_nodes,
    }))
}

impl AppState {
    fn spec_bundle(&self) -> Result<(&BuildDocument, &GameBundle), AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        Ok((doc, bundle))
    }

    /// Rows of the tree specs of the active build, in order. It calculates nothing.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or a spec uses a
    /// tree version that is not loaded.
    pub fn list_tree_spec_rows(&self) -> Result<Vec<TreeSpecRow>, AppError> {
        let (doc, bundle) = self.spec_bundle()?;
        (0..doc.specs.len())
            .map(|index| spec_row(doc, bundle, index))
            .collect()
    }

    /// Tooltip of the tree spec at the 1-based `spec_index`. For a spec that is not active it
    /// calculates the build with that spec active.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, no spec has the
    /// index, a tree version is not loaded, or the calculation fails.
    pub fn tree_spec_tooltip(&self, spec_index: u32) -> Result<TreeSpecTooltip, AppError> {
        let (doc, bundle) = self.spec_bundle()?;
        let index = spec_pos(&doc.specs, spec_index)?;
        let spec = &doc.specs[index];
        let tree = bundle.tree_for_version(spec.tree_version.as_deref())?;
        let active = crate::evaluate::active_spec_index(doc);
        let switch = match active {
            Some(active) if active != index => {
                let before = self.evaluate_cached_output(doc, bundle)?;
                let after = evaluate_build(&with_active_spec(doc, index, tree), bundle)?;
                Some(SpecSwitch {
                    deltas: stat_deltas(&bundle.display, &before, &after),
                    refund: switch_refund(doc, bundle, &doc.specs[active], spec)?,
                })
            }
            _ => None,
        };
        Ok(TreeSpecTooltip {
            row: spec_row(doc, bundle, index)?,
            jewel_sockets: jewel_sockets(doc, index, tree),
            switch,
        })
    }
}
