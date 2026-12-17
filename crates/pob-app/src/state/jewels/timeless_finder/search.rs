//! Parallel seed search of a timeless jewel in one socket, outside the state lock.

use std::collections::HashSet;
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::NodeKind;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{TimelessScanError, TimelessSeedScan, timeless_radius_nodes};

use super::score::{
    ProtectedNotables, Protection, SeedScore, Wanted, compare_scores, score_seed, wanted_filters,
};
use super::totals::MILITANT_FAITH;
use super::types::{
    TimelessMatchedNode, TimelessModFilter, TimelessSeedMatch, TimelessSeedSearchRequest,
    TimelessSeedSearchResult,
};
use super::{MAX_RESULTS, jewel_kind, searchable_mods, validate_conqueror, validate_socket};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::state::passive::{spec_and_tree, unallocated_within};
use crate::{AppError, AppState, CancelToken, GameBundle};

/// Most worker threads of one search.
const MAX_SEARCH_WORKERS: usize = 16;

/// Largest `Node Distance` (`socketFilterAdditionalDistanceMAX`).
const MAX_NODE_DISTANCE: u32 = 10;

/// Jewel types that can protect allocated passives: Militant Faith and Reclaimed Malevolence.
const PROTECTING_TYPES: [u8; 2] = [MILITANT_FAITH, RECLAIMED_MALEVOLENCE];
const RECLAIMED_MALEVOLENCE: u8 = 11;

/// Copy of the active build, its game data, and a checked request, for a seed search outside
/// the state lock.
#[derive(Debug, Clone)]
pub struct TimelessSeedSearchSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    request: TimelessSeedSearchRequest,
}

impl AppState {
    /// Checks `request` and copies the active build and its game data for
    /// [`TimelessSeedSearchSnapshot::run`].
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build is imported, its game data is not loaded, it has no
    /// passive spec, or the request is not valid: an unknown jewel type, socket, or conqueror, no
    /// filters, a repeated or unknown Legion passive id, a non-finite weight, or a negative
    /// minimum weight.
    pub fn timeless_search_snapshot(
        &self,
        request: &TimelessSeedSearchRequest,
    ) -> Result<TimelessSeedSearchSnapshot, AppError> {
        let context = self.finder_context()?;
        let kind = jewel_kind(request.jewel_type)?;
        validate_socket(context.tree, request.socket_node_id)?;
        validate_conqueror(kind, &request.conqueror)?;
        if request.filters.is_empty()
            && request.fallback_filters.is_empty()
            && request.unweighted_desired_ids.is_empty()
        {
            return Err(AppError::InvalidInput(
                "a timeless jewel search needs at least one filter".to_owned(),
            ));
        }
        let mods = searchable_mods(kind, &context.bundle.data);
        let searchable: HashSet<&str> = mods.iter().map(|found| found.id.as_str()).collect();
        validate_node_filter(request, context.spec)?;
        let filters = FilterCheck {
            searchable: &searchable,
            jewel: kind.name,
        };
        filters.all(&request.filters)?;
        filters.all(&request.fallback_filters)?;
        let bundle = self
            .bundle_shared(context.doc.game)
            .ok_or(AppError::BundleNotLoaded(context.doc.game))?;
        let request = request.clone();
        Ok(TimelessSeedSearchSnapshot {
            doc: context.doc.clone(),
            bundle,
            request,
        })
    }

    /// Searches the seeds of a timeless jewel in one socket for the Legion passives of the
    /// filters. It holds `self` for the whole search: callers that share the state should use
    /// [`Self::timeless_search_snapshot`] and run the search outside the lock.
    ///
    /// # Errors
    ///
    /// Returns an error if the request is not valid (see [`Self::timeless_search_snapshot`]) or
    /// the lookup table of the jewel type is not in the timeless data directory.
    pub fn find_timeless_seeds(
        &self,
        request: &TimelessSeedSearchRequest,
    ) -> Result<TimelessSeedSearchResult, AppError> {
        self.timeless_search_snapshot(request)?.run()
    }
}

/// Checks `Total Minimum Weight`, `Node Distance`, and the protected passives.
fn validate_node_filter(
    request: &TimelessSeedSearchRequest,
    spec: &TreeSpec,
) -> Result<(), AppError> {
    if request
        .total_minimum_weight
        .is_some_and(|weight| !weight.is_finite() || weight < 0.0)
    {
        return Err(AppError::InvalidInput(
            "total minimum weight must be finite and at least zero".to_owned(),
        ));
    }
    if request.node_distance > MAX_NODE_DISTANCE {
        return Err(AppError::InvalidInput(format!(
            "node distance must be at most {MAX_NODE_DISTANCE}"
        )));
    }
    if request.protected_nodes.is_empty() {
        return Ok(());
    }
    if !request.allocated_only || !PROTECTING_TYPES.contains(&request.jewel_type) {
        return Err(AppError::InvalidInput(
            "only Militant Faith and Reclaimed Malevolence with Filter Nodes protect passives"
                .to_owned(),
        ));
    }
    match request
        .protected_nodes
        .iter()
        .find(|id| !spec.nodes.contains(id))
    {
        Some(id) => Err(AppError::InvalidInput(format!(
            "protected passive {id} is not allocated"
        ))),
        None => Ok(()),
    }
}

/// Checks the filters of a search against the searchable Legion passives of its jewel type.
struct FilterCheck<'a> {
    searchable: &'a HashSet<&'a str>,
    jewel: &'a str,
}

impl FilterCheck<'_> {
    /// Checks `filters`: each id once, finite weights, and a nonnegative minimum.
    fn all(&self, filters: &[TimelessModFilter]) -> Result<(), AppError> {
        let mut seen = HashSet::new();
        for filter in filters {
            let weights = [filter.weight, filter.second_weight];
            if weights.iter().any(|weight| !weight.is_finite()) {
                return Err(AppError::InvalidInput(format!(
                    "weight of filter {:?} must be finite",
                    filter.mod_id
                )));
            }
            if !filter.min_weight.is_finite() || filter.min_weight < 0.0 {
                return Err(AppError::InvalidInput(format!(
                    "minimum weight of filter {:?} must be finite and at least zero",
                    filter.mod_id
                )));
            }
            if !self.searchable.contains(filter.mod_id.as_str()) {
                return Err(AppError::InvalidInput(format!(
                    "{} cannot give Legion passive {:?}",
                    self.jewel, filter.mod_id
                )));
            }
            if !seen.insert(filter.mod_id.as_str()) {
                return Err(AppError::InvalidInput(format!(
                    "filter {:?} is repeated",
                    filter.mod_id
                )));
            }
        }
        Ok(())
    }
}

/// The filters, then the fallback filters of the Legion passives that the filters leave out
/// (`searchListCombinedTbl`).
fn combined_filters(request: &TimelessSeedSearchRequest) -> Vec<TimelessModFilter> {
    let fallback = request.fallback_filters.iter().filter(|fallback| {
        !request.unweighted_desired_ids.contains(&fallback.mod_id)
            && !request
                .filters
                .iter()
                .any(|filter| filter.mod_id == fallback.mod_id)
    });
    request.filters.iter().chain(fallback).cloned().collect()
}

impl TimelessSeedSearchSnapshot {
    /// The passives that the scan reads (`Filter Nodes`): the allocated passives, and the
    /// unallocated passives within `Node Distance`. `None` reads every passive. Reclaimed
    /// Malevolence follows its path to the class start, so it reads every passive.
    fn scanned_nodes(&self, spec: &TreeSpec) -> Result<Option<HashSet<u32>>, AppError> {
        let request = &self.request;
        if !request.allocated_only || request.jewel_type == RECLAIMED_MALEVOLENCE {
            return Ok(None);
        }
        let mut nodes: HashSet<u32> = spec.nodes.iter().copied().collect();
        if request.node_distance > 0 {
            nodes.extend(unallocated_within(
                &self.doc,
                &self.bundle,
                request.node_distance,
            )?);
        }
        Ok(Some(nodes))
    }

    /// Reads every seed of the jewel type on parallel worker threads and returns the best seeds.
    ///
    /// # Errors
    ///
    /// Returns an error if the build has no passive spec or the lookup table of the jewel type
    /// is not in the timeless data directory.
    pub fn run(&self) -> Result<TimelessSeedSearchResult, AppError> {
        self.run_cancellable(&CancelToken::new())
    }

    /// [`TimelessSeedSearchSnapshot::run`] that stops before the next seed when `cancel` is
    /// cancelled.
    ///
    /// # Errors
    ///
    /// The errors of [`TimelessSeedSearchSnapshot::run`], and [`AppError::Cancelled`].
    pub fn run_cancellable(
        &self,
        cancel: &CancelToken,
    ) -> Result<TimelessSeedSearchResult, AppError> {
        let request = &self.request;
        let (spec, tree) = spec_and_tree(&self.doc, &self.bundle)?;
        let only = self.scanned_nodes(spec)?;
        let scan = TimelessSeedScan::new(
            &self.bundle.data,
            tree,
            spec,
            request.jewel_type,
            request.socket_node_id,
            only.as_ref(),
        )
        .map_err(|err| match err {
            TimelessScanError::Table(message) => AppError::Bundle(message),
            err => AppError::InvalidInput(err.to_string()),
        })?;
        let seeds = scan.seeds();
        let workers = available_workers(MAX_SEARCH_WORKERS);
        let protection = Protection::new(
            &request.protected_nodes,
            request.jewel_type == RECLAIMED_MALEVOLENCE,
        );
        let allocated = timeless_radius_nodes(tree, request.socket_node_id)
            .into_iter()
            .filter(|id| spec.nodes.contains(id))
            .filter(|&id| {
                tree.node(id)
                    .is_some_and(|node| node.kind == NodeKind::Notable)
            })
            .count();
        let notables = ProtectedNotables {
            protected: request.protected_nodes.len(),
            allocated,
        };
        let filters = combined_filters(request);
        let wanted = wanted_filters(&filters, request.jewel_type, &scan, &notables);
        let mut scores = evaluate_parallel(
            &seeds,
            workers,
            || (),
            |(), &seed| {
                if cancel.is_cancelled() {
                    return None;
                }
                score_seed(&scan, (&wanted, &protection), seed)
            },
        );
        cancel.check()?;
        if let Some(least) = request.total_minimum_weight {
            scores.retain(|score| score.total_score >= least);
        }
        let total_matches = scores.len();
        scores.sort_by(compare_scores);
        scores.truncate(MAX_RESULTS);
        let results = scores
            .into_iter()
            .map(|score| seed_match(&scan, tree, spec, &wanted, &score))
            .collect();
        Ok(TimelessSeedSearchResult {
            jewel_type: request.jewel_type,
            socket_node_id: request.socket_node_id,
            seeds_scanned: seeds.len(),
            total_matches,
            results,
        })
    }
}

fn seed_match(
    scan: &TimelessSeedScan<'_>,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    wanted: &[Wanted],
    score: &SeedScore<'_>,
) -> TimelessSeedMatch {
    let matches = score
        .hits
        .iter()
        .filter_map(|hit| {
            let filter = wanted.get(hit.filter)?;
            let change = scan.node_change(score.seed, hit.node_id);
            Some(TimelessMatchedNode {
                node_id: hit.node_id,
                original_name: tree.node(hit.node_id)?.name.clone(),
                allocated: spec.nodes.contains(&hit.node_id),
                mod_id: filter.mod_id.clone(),
                mod_name: hit.found.def.name.clone(),
                stat_lines: change.map_or_default(|change| change.stat_lines),
                is_replacement: hit.found.replaces,
                weight: hit.score,
            })
        })
        .collect();
    TimelessSeedMatch {
        seed: score.seed,
        total_score: score.total_score,
        matched_count: score.hits.len(),
        matches,
    }
}
