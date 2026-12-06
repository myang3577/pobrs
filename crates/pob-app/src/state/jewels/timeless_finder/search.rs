//! Parallel seed search of a timeless jewel in one socket, outside the state lock.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{TimelessModRef, TimelessSeedScan};

use super::types::{
    TimelessMatchedNode, TimelessModFilter, TimelessSeedMatch, TimelessSeedSearchRequest,
    TimelessSeedSearchResult,
};
use super::{MAX_RESULTS, jewel_kind, validate_conqueror, validate_socket};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::state::passive::spec_and_tree;
use crate::{AppError, AppState, GameBundle};

/// Most worker threads of one search.
const MAX_SEARCH_WORKERS: usize = 16;

/// Copy of the active build, its game data, and a checked request, for a seed search outside
/// the state lock.
#[derive(Debug, Clone)]
pub struct TimelessSeedSearchSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    request: TimelessSeedSearchRequest,
}

/// A tree passive that gets the Legion passive of a filter.
struct Hit<'a> {
    node_id: u32,
    filter: usize,
    found: TimelessModRef<'a>,
}

/// Score of one seed before its stat lines are read.
struct SeedScore<'a> {
    seed: u32,
    total_score: f64,
    hits: Vec<Hit<'a>>,
}

impl AppState {
    /// Checks `request` and copies the active build and its game data for
    /// [`TimelessSeedSearchSnapshot::run`].
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build is imported, its game data is not loaded, it has no
    /// passive spec, or the request is not valid: an unknown jewel type, socket, or conqueror, no
    /// filters, a repeated or unknown Legion passive id, or a weight that is not finite and at
    /// least zero.
    pub fn timeless_search_snapshot(
        &self,
        request: &TimelessSeedSearchRequest,
    ) -> Result<TimelessSeedSearchSnapshot, AppError> {
        let context = self.finder_context()?;
        let kind = jewel_kind(request.jewel_type)?;
        validate_socket(context.tree, request.socket_node_id)?;
        if let Some(conqueror) = &request.conqueror {
            validate_conqueror(kind, conqueror)?;
        }
        if request.filters.is_empty() {
            return Err(AppError::InvalidInput(
                "a timeless jewel search needs at least one filter".to_owned(),
            ));
        }
        let searchable: HashSet<&str> = kind
            .searchable_mods(&context.bundle.data.legion)
            .into_iter()
            .map(|found| found.def.id.as_str())
            .collect();
        let mut seen = HashSet::new();
        for filter in &request.filters {
            validate_filter(filter, &searchable, kind.name)?;
            if !seen.insert(filter.mod_id.as_str()) {
                return Err(AppError::InvalidInput(format!(
                    "filter {:?} is repeated",
                    filter.mod_id
                )));
            }
        }
        let bundle = self
            .bundle_shared(context.doc.game)
            .ok_or(AppError::BundleNotLoaded(context.doc.game))?;
        let mut request = request.clone();
        request.max_results = request.max_results.clamp(1, MAX_RESULTS);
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

fn validate_filter(
    filter: &TimelessModFilter,
    searchable: &HashSet<&str>,
    jewel: &str,
) -> Result<(), AppError> {
    if !filter.weight.is_finite() || filter.weight < 0.0 {
        return Err(AppError::InvalidInput(format!(
            "weight of filter {:?} must be finite and at least zero",
            filter.mod_id
        )));
    }
    if !searchable.contains(filter.mod_id.as_str()) {
        return Err(AppError::InvalidInput(format!(
            "{jewel} cannot give Legion passive {:?}",
            filter.mod_id
        )));
    }
    Ok(())
}

impl TimelessSeedSearchSnapshot {
    /// Reads every seed of the jewel type on parallel worker threads and returns the best seeds.
    ///
    /// # Errors
    ///
    /// Returns an error if the build has no passive spec or the lookup table of the jewel type
    /// is not in the timeless data directory.
    pub fn run(&self) -> Result<TimelessSeedSearchResult, AppError> {
        let request = &self.request;
        let (spec, tree) = spec_and_tree(&self.doc, &self.bundle)?;
        let scan = TimelessSeedScan::new(
            &self.bundle.data,
            tree,
            spec,
            request.jewel_type,
            request.socket_node_id,
            request.allocated_only,
        )
        .map_err(|err| AppError::InvalidInput(err.to_string()))?;
        let seeds = scan.seeds();
        let workers = available_workers(MAX_SEARCH_WORKERS);
        let mut scores = evaluate_parallel(
            &seeds,
            workers,
            || (),
            |(), &seed| score_seed(&scan, &request.filters, seed),
        );
        let total_matches = scores.len();
        scores.sort_by(compare_scores);
        scores.truncate(request.max_results);
        let results = scores
            .into_iter()
            .map(|score| seed_match(&scan, tree, spec, &request.filters, &score))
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

/// Matches of one seed, or `None` when it has none or fewer than the `min_count` of a filter.
fn score_seed<'a>(
    scan: &TimelessSeedScan<'a>,
    filters: &[TimelessModFilter],
    seed: u32,
) -> Option<SeedScore<'a>> {
    let mut counts = vec![0_usize; filters.len()];
    let mut total_score = 0.0;
    let mut hits = Vec::new();
    for node in scan.seed_nodes(seed) {
        for (filter, (wanted, count)) in filters.iter().zip(&mut counts).enumerate() {
            let Some(found) = node.mods.iter().find(|found| found.def.id == wanted.mod_id) else {
                continue;
            };
            *count += 1;
            total_score += wanted.weight;
            hits.push(Hit {
                node_id: node.node_id,
                filter,
                found: *found,
            });
        }
    }
    let enough = filters
        .iter()
        .zip(&counts)
        .all(|(filter, count)| *count >= filter.min_count);
    (enough && !hits.is_empty()).then_some(SeedScore {
        seed,
        total_score,
        hits,
    })
}

/// Higher score first, then more matches, then the lower seed.
fn compare_scores(a: &SeedScore<'_>, b: &SeedScore<'_>) -> Ordering {
    b.total_score
        .total_cmp(&a.total_score)
        .then_with(|| b.hits.len().cmp(&a.hits.len()))
        .then_with(|| a.seed.cmp(&b.seed))
}

fn seed_match(
    scan: &TimelessSeedScan<'_>,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    filters: &[TimelessModFilter],
    score: &SeedScore<'_>,
) -> TimelessSeedMatch {
    let matches = score
        .hits
        .iter()
        .filter_map(|hit| {
            let filter = filters.get(hit.filter)?;
            let change = scan.node_change(score.seed, hit.node_id);
            Some(TimelessMatchedNode {
                node_id: hit.node_id,
                original_name: tree.node(hit.node_id)?.name.clone(),
                allocated: spec.nodes.contains(&hit.node_id),
                mod_id: filter.mod_id.clone(),
                mod_name: hit.found.def.name.clone(),
                stat_lines: change.map_or_default(|change| change.stat_lines),
                is_replacement: hit.found.replaces,
                weight: filter.weight,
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
