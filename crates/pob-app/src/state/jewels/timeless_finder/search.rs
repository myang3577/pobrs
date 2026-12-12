//! Parallel seed search of a timeless jewel in one socket, outside the state lock.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{TimelessModRef, TimelessScanError, TimelessSeedNode, TimelessSeedScan};

use super::types::{
    TimelessMatchedNode, TimelessModFilter, TimelessSeedMatch, TimelessSeedSearchRequest,
    TimelessSeedSearchResult,
};
use super::{MAX_RESULTS, jewel_kind, validate_conqueror, validate_socket};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::state::passive::{spec_and_tree, unallocated_within};
use crate::{AppError, AppState, GameBundle};

/// Most worker threads of one search.
const MAX_SEARCH_WORKERS: usize = 16;

/// Largest `Node Distance` (`socketFilterAdditionalDistanceMAX`).
const MAX_NODE_DISTANCE: u32 = 10;

/// Jewel types that can protect allocated passives: Militant Faith and Reclaimed Malevolence.
const PROTECTING_TYPES: [u8; 2] = [MILITANT_FAITH, RECLAIMED_MALEVOLENCE];
const MILITANT_FAITH: u8 = 4;
const RECLAIMED_MALEVOLENCE: u8 = 11;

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
        validate_conqueror(kind, &request.conqueror)?;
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
        validate_node_filter(request, context.spec)?;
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

/// Checks `Node Distance` and the protected passives.
fn validate_node_filter(
    request: &TimelessSeedSearchRequest,
    spec: &TreeSpec,
) -> Result<(), AppError> {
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

/// Allocated passives that a seed must not change (`protectedNodes`).
pub(super) struct Protection {
    nodes: HashSet<u32>,
    /// Whether any change of a protected passive drops the seed (Reclaimed Malevolence), or
    /// only a replacement (Militant Faith).
    any_change: bool,
}

impl Protection {
    pub(super) fn new(nodes: &[u32], any_change: bool) -> Self {
        Self {
            nodes: nodes.iter().copied().collect(),
            any_change,
        }
    }

    /// Whether the change of `node` drops the seed.
    pub(super) fn breaks(&self, node: &TimelessSeedNode<'_>) -> bool {
        self.nodes.contains(&node.node_id)
            && (self.any_change || node.mods.iter().any(|found| found.replaces))
    }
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
        let mut scores = evaluate_parallel(
            &seeds,
            workers,
            || (),
            |(), &seed| score_seed(&scan, (&request.filters, &protection), seed),
        );
        let total_matches = scores.len();
        scores.sort_by(compare_scores);
        scores.truncate(MAX_RESULTS);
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

/// Matches of one seed, or `None` when it has none, fewer than the `min_count` of a filter, or
/// it changes a protected passive.
fn score_seed<'a>(
    scan: &TimelessSeedScan<'a>,
    (filters, protection): (&[TimelessModFilter], &Protection),
    seed: u32,
) -> Option<SeedScore<'a>> {
    let mut counts = vec![0_usize; filters.len()];
    let mut total_score = 0.0;
    let mut hits = Vec::new();
    for node in scan.seed_nodes(seed) {
        if protection.breaks(&node) {
            return None;
        }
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
