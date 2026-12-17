//! Passive node power (`CalcsTab:PowerBuilder`): the stat change of allocating each unallocated
//! node alone, or of removing each allocated node, and of its whole path.
//!
//! A node gets the change of the node alone. The report also divides the change of the whole
//! path (the path to an unallocated node, or the nodes that depend on an allocated node) by its
//! points.

mod cache;
#[cfg(test)]
mod cache_tests;
mod candidates;
#[cfg(test)]
mod clusters_tests;
mod metric;
#[cfg(test)]
mod metric_tests;
mod paths;
#[cfg(test)]
mod paths_tests;
mod single_key;
#[cfg(test)]
mod single_key_tests;
#[cfg(test)]
mod tests;
mod types;

use std::collections::HashMap;
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::PassiveTreeData;

use super::weapon_sets::validate_weapon_set;
use super::{
    AllocationMode, PassiveAttribute, apply_nodes_allocation, choose_attribute,
    cluster_subgraphs_for, forget_node_choices, spec_and_tree,
};
use crate::evaluate::{
    available_workers, evaluate_parallel, evaluate_summary, passive_tree_annotations,
};
use crate::state::edit::active_spec_mut;
use crate::{AppError, AppState, CancelToken, GameBundle, UnifiedCalcOutput, evaluate_build};
pub(in crate::state) use cache::NodePowerCache;
use candidates::{Candidate, CandidateSource};
pub(in crate::state) use metric::stat_value;
use metric::{StatFormat, offence_defence};
use paths::{NodePaths, PowerGraph};
use single_key::KeySource;
use types::NodePowerCacheKey;
pub use types::{
    ClusterNotablePower, NodePowerEntry, NodePowerRequest, NodePowerResult, PowerMetric,
};

/// Most worker threads that one request uses.
pub(in crate::state::passive) const MAX_POWER_WORKERS: usize = 16;

/// Worker threads that one node power request uses on this host: the hardware parallelism, at
/// most `MAX_POWER_WORKERS`.
#[must_use]
pub fn node_power_workers() -> usize {
    available_workers(MAX_POWER_WORKERS)
}

/// Copy of the active build and its game data. It lets the evaluation run without the state.
#[derive(Debug, Clone)]
pub struct NodePowerSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    build_generation: u64,
    revision: u64,
    attribute: PassiveAttribute,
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
        Ok(NodePowerSnapshot {
            doc,
            bundle,
            build_generation: self.build_generation,
            revision: self.revision,
            attribute: self.path_attribute,
        })
    }
}

/// Unallocated main-tree nodes that a path of at most `distance` points reaches from the
/// allocated nodes of `doc` (`node.pathDist`).
///
/// # Errors
///
/// Returns an error if the build has no passive spec or its tree is not in `bundle`.
pub(in crate::state) fn unallocated_within(
    doc: &BuildDocument,
    bundle: &GameBundle,
    distance: u32,
) -> Result<std::collections::HashSet<u32>, AppError> {
    let (spec, tree) = spec_and_tree(doc, bundle)?;
    let subgraphs = cluster_subgraphs_for(doc, tree);
    let graph = PowerGraph {
        tree,
        subgraphs: subgraphs.as_ref(),
    };
    Ok(NodePaths::build(&graph, spec, 0).within(distance))
}

/// One change of the active spec that a candidate measures.
#[derive(Debug, Clone, Copy)]
enum Change<'a> {
    /// Only the node of the candidate.
    Single,
    /// The whole path of the candidate.
    Path(&'a [u32]),
}

/// One calculation: a candidate and the change that measures it.
#[derive(Debug, Clone, Copy)]
struct Job<'a> {
    candidate: &'a Candidate,
    change: Change<'a>,
}

/// The stat value, or the offence and defence, of one calculation against the baseline.
#[derive(Debug, Clone, Copy)]
struct Power {
    power: f64,
    defence: Option<f64>,
}

impl NodePowerSnapshot {
    fn spec_and_tree(&self) -> Result<(&TreeSpec, &PassiveTreeData), AppError> {
        spec_and_tree(&self.doc, &self.bundle)
    }

    /// Key of the result of `request`.
    pub(super) fn key(&self, request: &NodePowerRequest) -> Result<NodePowerCacheKey, AppError> {
        let (_, tree) = self.spec_and_tree()?;
        Ok(NodePowerCacheKey {
            build_generation: self.build_generation,
            revision: self.revision,
            tree_version: tree.tree_version.clone(),
            attribute: self.attribute,
            request: request.clone(),
        })
    }

    /// Measures every candidate of `request` on a copy of the build. The state and history stay
    /// unchanged. Candidates without a finite power have no entry.
    ///
    /// # Errors
    ///
    /// Returns an error if the weapon set is invalid, the build has no passive spec, or the
    /// baseline calculation fails.
    pub fn compute(&self, request: &NodePowerRequest) -> Result<NodePowerResult, AppError> {
        self.compute_cancellable(request, &CancelToken::new())
    }

    /// [`NodePowerSnapshot::compute`] that stops before the next node when `cancel` is cancelled.
    ///
    /// # Errors
    ///
    /// The errors of [`NodePowerSnapshot::compute`], and [`AppError::Cancelled`].
    pub fn compute_cancellable(
        &self,
        request: &NodePowerRequest,
        cancel: &CancelToken,
    ) -> Result<NodePowerResult, AppError> {
        self.compute_on(request, node_power_workers(), cancel)
    }

    /// [`NodePowerSnapshot::compute`] on at most `workers` threads.
    pub(super) fn compute_on(
        &self,
        request: &NodePowerRequest,
        workers: usize,
        cancel: &CancelToken,
    ) -> Result<NodePowerResult, AppError> {
        validate_weapon_set(self.doc.game, request.weapon_set)?;
        let (spec, tree) = self.spec_and_tree()?;
        let subgraphs = cluster_subgraphs_for(&self.doc, tree);
        let graph = PowerGraph {
            tree,
            subgraphs: subgraphs.as_ref(),
        };
        let paths = NodePaths::build(&graph, spec, request.weapon_set);
        let stat = match &request.metric {
            PowerMetric::Stat(stat) => Some(stat.as_str()),
            PowerMetric::OffenceDefence => None,
        };
        let keys = KeySource::new(&passive_tree_annotations(&self.doc, &self.bundle)?, spec);
        let source = CandidateSource {
            graph: &graph,
            spec,
            paths: &paths,
            keys: &keys,
            max_depth: request.max_depth,
            allocated: stat.is_some(),
        };
        let mut candidates = source.candidates();
        // Only the report of a single stat lists the cluster notables.
        if stat.is_some() {
            candidates.extend(source.cluster_candidates());
        }
        cancel.check()?;
        let base = evaluate_for_stat(&self.doc, &self.bundle, stat)?;
        let measure = Measure {
            snapshot: self,
            spec,
            tree,
            base: &base,
            stat,
            weapon_set: request.weapon_set,
            cancel,
        };
        let singles = measure.singles(&candidates, workers);
        cancel.check()?;
        let format = stat.map(|stat| StatFormat::of(&self.bundle.display, stat));
        let (entries, clusters) = match (&format, stat) {
            (Some(format), Some(_)) => (
                stat_entries(&measure, &candidates, &singles, format, workers),
                cluster_entries(&graph, &candidates, &singles, format),
            ),
            _ => (offence_defence_entries(&candidates, &singles), Vec::new()),
        };
        cancel.check()?;
        Ok(NodePowerResult {
            request: request.clone(),
            lower_is_better: format.is_some_and(|format| format.lower_is_better),
            entries,
            clusters,
        })
    }
}

/// Calculations of the changes of candidates against the baseline.
struct Measure<'a> {
    snapshot: &'a NodePowerSnapshot,
    spec: &'a TreeSpec,
    tree: &'a PassiveTreeData,
    base: &'a UnifiedCalcOutput,
    /// The measured stat. `None` measures the offence and defence.
    stat: Option<&'a str>,
    weapon_set: u32,
    /// Skips the remaining jobs when cancelled.
    cancel: &'a CancelToken,
}

impl Measure<'_> {
    /// The power of each candidate alone, in candidate order. Candidates with the same key share
    /// one calculation (`cache[node.modKey]`).
    fn singles(&self, candidates: &[Candidate], workers: usize) -> Vec<Option<Power>> {
        let mut first: HashMap<&str, usize> = HashMap::new();
        let mut jobs = Vec::new();
        let slots: Vec<usize> = candidates
            .iter()
            .map(|candidate| {
                *first.entry(&candidate.key).or_insert_with(|| {
                    jobs.push(Job {
                        candidate,
                        change: Change::Single,
                    });
                    jobs.len() - 1
                })
            })
            .collect();
        let powers = self.all(&jobs, workers);
        slots.into_iter().map(|slot| powers[slot]).collect()
    }

    /// The power of each job, in job order. `None` when the change is not valid or its
    /// calculation fails.
    fn all(&self, jobs: &[Job<'_>], workers: usize) -> Vec<Option<Power>> {
        let indexed: Vec<(usize, &Job<'_>)> = jobs.iter().enumerate().collect();
        let rows = evaluate_parallel(
            &indexed,
            workers,
            || self.snapshot.doc.clone(),
            |doc, &(index, job)| {
                (!self.cancel.is_cancelled())
                    .then(|| (index, self.one(doc, job.candidate, job.change)))
            },
        );
        let mut powers = vec![None; jobs.len()];
        for (index, power) in rows {
            powers[index] = power;
        }
        powers
    }

    fn one(
        &self,
        doc: &mut BuildDocument,
        candidate: &Candidate,
        change: Change<'_>,
    ) -> Option<Power> {
        let spec = active_spec_mut(doc)?;
        *spec = self.spec.clone();
        let nodes = match change {
            Change::Single => std::slice::from_ref(&candidate.node_id),
            Change::Path(path) => path,
        };
        if candidate.allocated {
            spec.nodes.retain(|id| !nodes.contains(id));
            forget_node_choices(spec, nodes);
        } else if self.weapon_set == 0 {
            // The nodes join the main tree, and the weapon-set nodes stay in their sets
            // (`addNodes` with `allocMode` 0), also when a path starts at a weapon-set node.
            let new: Vec<u32> = nodes
                .iter()
                .copied()
                .filter(|id| !spec.nodes.contains(id))
                .collect();
            spec.nodes.extend(&new);
            choose_attribute(spec, Some(self.tree), &new, self.snapshot.attribute);
        } else {
            let mode = AllocationMode {
                weapon_set: self.weapon_set,
                attribute: self.snapshot.attribute,
            };
            apply_nodes_allocation(spec, Some(self.tree), nodes, mode).ok()?;
        }
        if !candidate.allocated
            && let Some(effect) = candidate.effect
        {
            spec.mastery_effects
                .retain(|(node, _)| *node != candidate.node_id);
            spec.mastery_effects.push((candidate.node_id, effect));
        }
        let output = evaluate_for_stat(doc, &self.snapshot.bundle, self.stat).ok()?;
        let Some(stat) = self.stat else {
            let (offence, defence) = offence_defence(&output, self.base);
            return Some(Power {
                power: offence,
                defence: Some(defence),
            });
        };
        Some(Power {
            power: stat_value(&output, stat) - stat_value(self.base, stat),
            defence: None,
        })
    }
}

/// Whether the report needs the change of the whole path of a candidate: it lists the node, and
/// the path has more than one node. The unallocated report lists only a positive power.
fn needs_path(candidate: &Candidate, single: Option<Power>) -> bool {
    let listed = candidate.allocated || single.is_some_and(|single| single.power > 0.0);
    candidate.report && listed && candidate.path.len() > 1
}

/// Entries of a single stat, with the path power of each listed candidate.
fn stat_entries(
    measure: &Measure<'_>,
    candidates: &[Candidate],
    singles: &[Option<Power>],
    format: &StatFormat,
    workers: usize,
) -> Vec<NodePowerEntry> {
    let queued: Vec<usize> = (0..candidates.len())
        .filter(|&index| needs_path(&candidates[index], singles[index]))
        .collect();
    let jobs: Vec<Job<'_>> = queued
        .iter()
        .map(|&index| Job {
            candidate: &candidates[index],
            change: Change::Path(&candidates[index].path),
        })
        .collect();
    let mut path_powers = vec![None; candidates.len()];
    for (index, power) in queued.into_iter().zip(measure.all(&jobs, workers)) {
        path_powers[index] = power.map(|power| power.power);
    }
    let mut entries: Vec<NodePowerEntry> = candidates
        .iter()
        .zip(singles)
        .zip(path_powers)
        .filter(|((candidate, _), _)| !candidate.cluster)
        .filter_map(|((candidate, single), path_power)| {
            let single = single.filter(|single| single.power.is_finite())?;
            Some(stat_entry(candidate, single.power, path_power, format))
        })
        .collect();
    sort_entries(&mut entries);
    entries
}

fn stat_entry(
    candidate: &Candidate,
    single: f64,
    path_power: Option<f64>,
    format: &StatFormat,
) -> NodePowerEntry {
    // A path of one node has the power of the node. An unreachable node has no path power.
    let whole = path_power.unwrap_or(if candidate.path.len() <= 1 && candidate.points.is_some() {
        single
    } else {
        0.0
    });
    let points = candidate.points.map_or(UNREACHABLE_DISTANCE, f64::from);
    let per_point = Some(whole / points * format.factor)
        .filter(|value| value.is_finite())
        .unwrap_or(0.0);
    let power = single * format.factor;
    NodePowerEntry {
        node_id: candidate.node_id,
        mastery_effect: candidate.effect,
        allocated: candidate.allocated,
        power,
        defence: None,
        points: candidate.points,
        per_point,
        power_text: format.text(power),
        per_point_text: format.text(per_point),
    }
}

/// Entries of the cluster notables, sorted by node ID.
fn cluster_entries(
    graph: &PowerGraph<'_>,
    candidates: &[Candidate],
    singles: &[Option<Power>],
    format: &StatFormat,
) -> Vec<ClusterNotablePower> {
    candidates
        .iter()
        .zip(singles)
        .filter(|(candidate, _)| candidate.cluster)
        .filter_map(|(candidate, single)| {
            let single = single.filter(|single| single.power.is_finite())?;
            let node = graph.tree.node(candidate.node_id)?;
            let power = single.power * format.factor;
            Some(ClusterNotablePower {
                node_id: node.id,
                name: node.name.clone(),
                kind: node.kind,
                stats: node.stats.clone(),
                power,
                power_text: format.text(power),
            })
        })
        .collect()
}

/// Path distance of a node that no path reaches (`node.pathDist or 1000`).
const UNREACHABLE_DISTANCE: f64 = 1000.0;

/// Entries of `Offence/Defence`: the offence and defence of each unallocated candidate.
fn offence_defence_entries(
    candidates: &[Candidate],
    singles: &[Option<Power>],
) -> Vec<NodePowerEntry> {
    let mut entries: Vec<NodePowerEntry> = candidates
        .iter()
        .zip(singles)
        .filter_map(|(candidate, single)| {
            let single = (*single)?;
            Some(NodePowerEntry {
                node_id: candidate.node_id,
                mastery_effect: candidate.effect,
                allocated: candidate.allocated,
                // A build without damage divides by zero. Its defence still counts.
                power: finite_or_zero(single.power),
                defence: single.defence.map(finite_or_zero),
                points: candidate.points,
                per_point: 0.0,
                power_text: String::new(),
                per_point_text: String::new(),
            })
        })
        .collect();
    sort_entries(&mut entries);
    entries
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn sort_entries(entries: &mut [NodePowerEntry]) {
    entries.sort_by_key(|entry| (entry.node_id, entry.mastery_effect));
}

fn evaluate_for_stat(
    doc: &BuildDocument,
    bundle: &GameBundle,
    stat: Option<&str>,
) -> Result<UnifiedCalcOutput, AppError> {
    let needs_hands =
        stat.is_some_and(|key| key.starts_with("MainHand.") || key.starts_with("OffHand."));
    if needs_hands {
        evaluate_build(doc, bundle)
    } else {
        evaluate_summary(doc, bundle)
    }
}
