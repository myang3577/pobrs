//! Passive node power: the stat change of allocating each reachable notable or keystone.
//!
//! Each delta includes the complete allocation path to the node, so it matches a path preview
//! of the same nodes.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::thread;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use pob_poe1::calc::ClusterSubgraphs;
use serde::{Deserialize, Serialize};

use super::weapon_sets::{node_weapon_set, stays_main, validate_weapon_set};
use super::{apply_nodes_allocation, cluster_subgraphs_for, neighbors_with_clusters, root_nodes};
use crate::evaluate::active_spec;
use crate::state::edit::{active_spec_mut, not_found};
use crate::{AppError, AppState, GameBundle, evaluate_build};

/// Longest allocation path, in points, that a candidate can need. It keeps the evaluation fast.
pub(super) const MAX_POWER_PATH_POINTS: usize = 10;

/// Most candidates that one request evaluates. The nearest candidates come first.
pub(super) const MAX_POWER_CANDIDATES: usize = 256;

/// Stat that the node power heatmap compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerStat {
    /// Total damage per second (`TotalDPS`).
    Dps,
    /// Maximum life (`Life`).
    Life,
    /// Maximum energy shield (`EnergyShield`).
    Es,
    /// Total effective hit pool (`TotalEHP`).
    Ehp,
}

impl PowerStat {
    /// Returns the calculation output key of the stat.
    #[must_use]
    pub const fn output_key(self) -> &'static str {
        match self {
            Self::Dps => "TotalDPS",
            Self::Life => "Life",
            Self::Es => "EnergyShield",
            Self::Ehp => "TotalEHP",
        }
    }
}

/// Stat change of allocating one candidate node and its path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodePowerEntry {
    /// Candidate notable or keystone node ID.
    pub node_id: u32,
    /// Finite stat change `after - before` of allocating the complete path.
    pub delta: f64,
    /// Passive points that the path needs, including the candidate.
    pub points: usize,
}

/// Node power of every reachable candidate with a finite delta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodePowerResult {
    /// Compared stat.
    pub stat: PowerStat,
    /// Entries sorted by node ID. Candidates without a finite delta are absent.
    pub entries: Vec<NodePowerEntry>,
    /// Largest absolute delta of the entries, or `0` when there are none.
    pub max_abs_delta: f64,
}

/// Copy of the active build and its game data. It lets the evaluation run without the state.
#[derive(Debug, Clone)]
pub struct NodePowerSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
}

impl AppState {
    /// Copies the active build and its game data for [`NodePowerSnapshot::compute`].
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the game data of the build is not loaded.
    pub fn node_power_snapshot(&self) -> Result<NodePowerSnapshot, AppError> {
        let doc = self.active_build_ref()?.clone();
        let bundle = self
            .bundle_shared(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        Ok(NodePowerSnapshot { doc, bundle })
    }
}

/// Graph of the active tree, with mounted `PoE` 1 cluster subgraphs.
struct PowerGraph<'a> {
    tree: &'a PassiveTreeData,
    subgraphs: Option<&'a ClusterSubgraphs>,
}

impl PowerGraph<'_> {
    /// Kind of a node, and whether it belongs to an ascendancy.
    fn node(&self, id: u32) -> Option<(NodeKind, bool)> {
        if let Some(node) = self.tree.node(id) {
            return Some((node.kind, node.ascendancy_name.is_some()));
        }
        self.subgraphs?
            .nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| (node.kind, false))
    }

    /// A path can cross the node: it is not a mastery leaf, a start, or an ascendancy node.
    fn crossable(&self, id: u32) -> Option<NodeKind> {
        self.node(id).and_then(|(kind, ascendancy)| {
            let blocked = ascendancy
                || matches!(
                    kind,
                    NodeKind::Mastery | NodeKind::ClassStart | NodeKind::AscendancyStart
                );
            (!blocked).then_some(kind)
        })
    }
}

/// Allocated nodes that a new path for `weapon_set` can start from.
fn anchors(graph: &PowerGraph<'_>, spec: &TreeSpec, weapon_set: u32) -> Vec<u32> {
    let allocated = spec.nodes.iter().copied().filter(|&id| {
        let set = node_weapon_set(spec, id);
        let compatible = set == 0 || (weapon_set > 0 && set == weapon_set);
        compatible
            && graph
                .node(id)
                .is_some_and(|(kind, _)| kind != NodeKind::Mastery)
    });
    let mut anchors: Vec<u32> = root_nodes(graph.tree, spec)
        .into_iter()
        .chain(allocated)
        .collect();
    anchors.sort_unstable();
    anchors.dedup();
    anchors
}

/// Whether a path in `weapon_set` mode can step from a frontier node onto `next`, and whether
/// the path stays on the main tree after the step.
///
/// In weapon-set mode, new travel nodes join the weapon set. Main-only nodes (keystones and jewel
/// sockets) must connect to the main tree through main nodes, so a frontier that left the main
/// tree cannot cross them.
fn step_on_main(graph: &PowerGraph<'_>, weapon_set: u32, on_main: bool, next: u32) -> Option<bool> {
    if weapon_set == 0 {
        return Some(true);
    }
    if stays_main(Some(graph.tree), next) {
        return on_main.then_some(true);
    }
    Some(false)
}

/// Shortest allocation paths to the nearest unallocated notables and keystones. Each path ends
/// with its candidate.
fn candidate_paths(graph: &PowerGraph<'_>, spec: &TreeSpec, weapon_set: u32) -> Vec<Vec<u32>> {
    let allocated: HashSet<u32> = spec.nodes.iter().copied().collect();
    let mut seen: HashSet<u32> = HashSet::new();
    // Parent of each reached node. Anchors have no entry.
    let mut parents: HashMap<u32, u32> = HashMap::new();
    let mut queue = VecDeque::new();
    for anchor in anchors(graph, spec, weapon_set) {
        seen.insert(anchor);
        queue.push_back((anchor, node_weapon_set(spec, anchor) == 0, 0));
    }
    let mut candidates = Vec::new();
    while let Some((current, on_main, depth)) = queue.pop_front() {
        if depth == MAX_POWER_PATH_POINTS {
            continue;
        }
        for next in neighbors_with_clusters(graph.tree, graph.subgraphs, current) {
            if allocated.contains(&next) || seen.contains(&next) {
                continue;
            }
            let Some(kind) = graph.crossable(next) else {
                continue;
            };
            // A main-only node stays unseen here, so a main frontier can still reach it later.
            let Some(next_on_main) = step_on_main(graph, weapon_set, on_main, next) else {
                continue;
            };
            seen.insert(next);
            parents.insert(next, current);
            queue.push_back((next, next_on_main, depth + 1));
            if matches!(kind, NodeKind::Notable | NodeKind::Keystone) {
                candidates.push(next);
            }
        }
    }
    candidates.truncate(MAX_POWER_CANDIDATES);
    candidates
        .into_iter()
        .map(|target| path_to(&parents, target))
        .collect()
}

/// Nodes from the anchor side to `target`. The anchor itself is not part of the path.
fn path_to(parents: &HashMap<u32, u32>, target: u32) -> Vec<u32> {
    let mut path = vec![target];
    let mut current = target;
    while let Some(&parent) = parents.get(&current)
        && parents.contains_key(&parent)
    {
        path.push(parent);
        current = parent;
    }
    path.reverse();
    path
}

/// A finite stat of an output, or `None`.
pub(super) fn finite_stat(output: &crate::UnifiedCalcOutput, key: &str) -> Option<f64> {
    output.stat(key).filter(|value| value.is_finite())
}

impl NodePowerSnapshot {
    fn spec_and_tree(&self) -> Result<(&TreeSpec, &PassiveTreeData), AppError> {
        let spec = active_spec(&self.doc).ok_or_else(|| not_found("passive tree spec"))?;
        let tree = self.bundle.tree_for_version(spec.tree_version.as_deref());
        Ok((spec, tree))
    }

    /// Shortest allocation paths to the nearest unallocated notables and keystones for
    /// `weapon_set`. Each path ends with its candidate.
    ///
    /// # Errors
    ///
    /// Returns an error if `weapon_set` is invalid or the build has no passive spec.
    pub(super) fn candidate_paths(&self, weapon_set: u32) -> Result<Vec<Vec<u32>>, AppError> {
        validate_weapon_set(self.doc.game, weapon_set)?;
        let (spec, tree) = self.spec_and_tree()?;
        let subgraphs = cluster_subgraphs_for(&self.doc, tree);
        let graph = PowerGraph {
            tree,
            subgraphs: subgraphs.as_ref(),
        };
        Ok(candidate_paths(&graph, spec, weapon_set))
    }

    /// Evaluates the allocation path of every candidate on a copy of the build.
    ///
    /// The baseline is calculated once. Candidates whose path is not valid for `weapon_set`, or
    /// whose stat is missing or not finite, have no entry. The state and history stay unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error if `weapon_set` is invalid, the build has no passive spec, or the
    /// baseline calculation fails.
    pub fn compute(&self, stat: PowerStat, weapon_set: u32) -> Result<NodePowerResult, AppError> {
        let paths = self.candidate_paths(weapon_set)?;
        let (_, tree) = self.spec_and_tree()?;
        let key = stat.output_key();
        let baseline = finite_stat(&evaluate_build(&self.doc, &self.bundle)?, key);
        let entries = baseline.map_or_else(Vec::new, |before| {
            self.evaluate_paths(tree, &paths, weapon_set, |after| {
                finite_stat(after, key).map(|value| value - before)
            })
        });
        let max_abs_delta = entries
            .iter()
            .map(|entry| entry.delta.abs())
            .fold(0.0, f64::max);
        Ok(NodePowerResult {
            stat,
            entries,
            max_abs_delta,
        })
    }

    /// Evaluates paths on worker threads. Results are sorted by node ID.
    fn evaluate_paths(
        &self,
        tree: &PassiveTreeData,
        paths: &[Vec<u32>],
        weapon_set: u32,
        delta: impl Fn(&crate::UnifiedCalcOutput) -> Option<f64> + Sync,
    ) -> Vec<NodePowerEntry> {
        let workers = thread::available_parallelism().map_or(1, usize::from);
        let chunk = paths.len().div_ceil(workers).max(1);
        let mut entries: Vec<NodePowerEntry> = thread::scope(|scope| {
            let handles: Vec<_> = paths
                .chunks(chunk)
                .map(|part| {
                    scope.spawn(|| {
                        part.iter()
                            .filter_map(|path| self.evaluate_path(tree, path, weapon_set, &delta))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok())
                .flatten()
                .collect()
        });
        entries.sort_by_key(|entry| entry.node_id);
        entries
    }

    fn evaluate_path(
        &self,
        tree: &PassiveTreeData,
        path: &[u32],
        weapon_set: u32,
        delta: &impl Fn(&crate::UnifiedCalcOutput) -> Option<f64>,
    ) -> Option<NodePowerEntry> {
        let node_id = *path.last()?;
        let mut doc = self.doc.clone();
        apply_nodes_allocation(active_spec_mut(&mut doc)?, Some(tree), path, weapon_set).ok()?;
        let after = evaluate_build(&doc, &self.bundle).ok()?;
        let delta = delta(&after).filter(|value| value.is_finite())?;
        Some(NodePowerEntry {
            node_id,
            delta,
            points: path.len(),
        })
    }
}
