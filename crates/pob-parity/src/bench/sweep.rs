//! Full recalculation and desktop hover preview of the same passive nodes.

use std::collections::BTreeSet;
use std::time::Instant;

use pob_build::{BuildState, GameData, active_spec, active_spec_index, evaluate_build};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::load::{CorpusBuild, elapsed_ms};

/// Timings of both sweeps on one build.
pub(super) struct SweepResult {
    pub(super) build_id: String,
    pub(super) full: SweepTiming,
    pub(super) hover: SweepTiming,
}

/// One sweep over the candidate nodes.
pub(super) struct SweepTiming {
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

/// The build that has the most allocated nodes. The first in name order wins a tie.
pub(super) fn heaviest<'a>(builds: &[&'a CorpusBuild]) -> Option<&'a CorpusBuild> {
    let mut best: Option<&CorpusBuild> = None;
    for &build in builds {
        let size = |b: &CorpusBuild| active_spec(&b.doc).map_or(0, |spec| spec.nodes.len());
        if best.is_none_or(|current| size(build) > size(current)) {
            best = Some(build);
        }
    }
    best
}

/// Runs `step` on each node. A step returns the milliseconds of its successful evaluation, or
/// `None` when the evaluation failed. It returns the count and total time of the successes.
fn time_successes(nodes: &[u32], mut step: impl FnMut(u32) -> Option<f64>) -> SweepTiming {
    let (nodes, total_ms) = nodes
        .iter()
        .filter_map(|&node_id| step(node_id))
        .fold((0, 0.0), |(count, total), ms| (count + 1, total + ms));
    SweepTiming { nodes, total_ms }
}

/// Allocates up to `limit` unallocated nodes, one at a time, on a copy of the heaviest build, and
/// recalculates the build each time. The time covers the successful recalculations only. It
/// returns `None` when no build or node qualifies.
pub(super) fn run_sweep(
    build: &CorpusBuild,
    game_data: &GameData,
    state: &BuildState,
    limit: usize,
) -> Option<SweepResult> {
    let spec = active_spec(&build.doc)?;
    let tree = game_data
        .tree_for_version(spec.tree_version.as_deref())
        .ok()?;
    let nodes = candidate_nodes(tree, &spec.nodes, limit);
    let index = active_spec_index(&build.doc)?;
    let full = time_successes(&nodes, |node_id| {
        let mut preview = build.doc.clone();
        preview.specs.get_mut(index)?.nodes.push(node_id);
        let start = Instant::now();
        evaluate_build(&preview, game_data)
            .is_ok()
            .then(|| elapsed_ms(start))
    });
    let hover = time_successes(&nodes, |node_id| {
        let start = Instant::now();
        state.preview_node_toggle(node_id, 0).ok()?;
        Some(elapsed_ms(start))
    });
    (full.nodes > 0 || hover.nodes > 0).then(|| SweepResult {
        build_id: build.id.clone(),
        full,
        hover,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_successes_skips_failed_steps() {
        let costs = [Some(2.0), None, Some(3.5), None];
        let timing = time_successes(&[10, 11, 12, 13], |id| costs[(id - 10) as usize]);
        assert_eq!(timing.nodes, 2);
        assert!((timing.total_ms - 5.5).abs() < 1e-9);
        assert_eq!(time_successes(&[], |_| Some(1.0)).nodes, 0);
        assert_eq!(time_successes(&[1], |_| None).nodes, 0);
    }
}
