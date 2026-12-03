//! Passive-tree node preview sweep: one full recalculation per toggled node.

use std::collections::BTreeSet;
use std::time::Instant;

use pob_app::{GameBundle, active_spec, evaluate_build};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::load::{CorpusBuild, elapsed_ms};

/// Result of a node sweep on one build.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SweepResult {
    /// File stem of the swept build.
    pub(super) build_id: String,
    /// Nodes that were toggled and recalculated.
    pub(super) nodes: usize,
    /// Total time of all toggles and recalculations, in milliseconds.
    pub(super) total_ms: f64,
}

/// Unallocated nodes that the preview of the UI can offer: they have a group, so they are not
/// proxy nodes, and they are not a class or ascendancy start. At most `limit`, in tree order.
fn candidate_nodes(tree: &PassiveTreeData, allocated: &[u32], limit: usize) -> Vec<u32> {
    let taken: BTreeSet<u32> = allocated.iter().copied().collect();
    tree.nodes
        .iter()
        .filter(|node| {
            node.group_id.is_some()
                && !matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart)
                && !taken.contains(&node.id)
        })
        .map(|node| node.id)
        .take(limit)
        .collect()
}

/// Index of the active spec. It follows `active_spec` of `pob-app`.
fn active_spec_index(doc: &BuildDocument) -> Option<usize> {
    let index = usize::try_from(doc.active_spec)
        .ok()
        .and_then(|pos| pos.checked_sub(1))
        .filter(|&i| i < doc.specs.len());
    index.or_else(|| (!doc.specs.is_empty()).then_some(0))
}

/// The build that has the most allocated nodes. The first in name order wins a tie.
fn heaviest<'a>(builds: &[&'a CorpusBuild]) -> Option<&'a CorpusBuild> {
    let mut best: Option<&CorpusBuild> = None;
    for &build in builds {
        let size = |b: &CorpusBuild| active_spec(&b.doc).map_or(0, |spec| spec.nodes.len());
        if best.is_none_or(|current| size(build) > size(current)) {
            best = Some(build);
        }
    }
    best
}

/// Allocates up to `limit` unallocated nodes, one at a time, on a copy of the heaviest build, and
/// recalculates the build each time. It returns `None` when no build or node qualifies.
pub(super) fn run_sweep(
    builds: &[&CorpusBuild],
    bundle: &GameBundle,
    limit: usize,
) -> Option<SweepResult> {
    let build = heaviest(builds)?;
    let spec = active_spec(&build.doc)?;
    let tree = bundle.tree_for_version(spec.tree_version.as_deref());
    let nodes = candidate_nodes(tree, &spec.nodes, limit);
    let index = active_spec_index(&build.doc)?;
    let start = Instant::now();
    let mut done = 0;
    for node_id in &nodes {
        let mut preview = build.doc.clone();
        preview.specs.get_mut(index)?.nodes.push(*node_id);
        if evaluate_build(&preview, bundle).is_ok() {
            done += 1;
        }
    }
    (done > 0).then(|| SweepResult {
        build_id: build.id.clone(),
        nodes: done,
        total_ms: elapsed_ms(start),
    })
}
