//! Types, numeric helpers, filtering, and cache keys for the anoint power finder.

use serde::{Deserialize, Serialize};

use super::super::node_power::types::{PowerStat, normalize_zero};
use crate::state::EvalCache;

/// Stat change from anointing or instilling one passive tree notable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnointRankEntry {
    /// Passive tree node ID of the notable.
    pub node_id: u32,
    /// Display name of the notable.
    pub name: String,
    /// Stat lines granted by the notable.
    pub stats: Vec<String>,
    /// Blight oil (`PoE` 1) or Distilled Emotion (`PoE` 2) recipe names. Empty when the tree
    /// bundle has no recipe metadata.
    pub recipe: Vec<String>,
    /// Finite stat change `after - before`.
    pub delta: f64,
    /// `delta / before` when `before > 0` and the ratio is finite, or `None` otherwise.
    pub relative_delta: Option<f64>,
}

/// Ranking of direct-notable anoints or instills for one compared stat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnointRankResult {
    /// Compared stat.
    pub stat: PowerStat,
    /// Stat value of the build before applying a candidate anoint, or `0` when no finite baseline
    /// exists.
    pub baseline_value: f64,
    /// Notable currently anointed on the equipped amulet, if any.
    pub current_anoint: Option<String>,
    /// Whether the tree bundle supplied recipe metadata to filter eligible notables.
    pub used_recipe_filter: bool,
    /// Entries sorted by descending delta, then name ascending, then node ID ascending.
    /// Candidates without a finite delta are omitted.
    pub entries: Vec<AnointRankEntry>,
}

impl AnointRankResult {
    /// Keeps only entries that match `query` against the notable name, stat lines, or recipe
    /// names (case-insensitive substring). Metadata and sort order are kept. An empty or
    /// whitespace-only query keeps all entries.
    #[must_use]
    pub fn filtered(mut self, query: Option<&str>) -> Self {
        if let Some(needle) = normalized_query(query) {
            self.entries
                .retain(|entry| matches_query(&entry.name, &entry.stats, &entry.recipe, &needle));
        }
        self
    }

    pub(super) fn empty(
        stat: PowerStat,
        current_anoint: Option<String>,
        used_recipe_filter: bool,
    ) -> Self {
        Self {
            stat,
            baseline_value: 0.0,
            current_anoint,
            used_recipe_filter,
            entries: Vec::new(),
        }
    }
}

/// Result of each stat, in `PowerStat::ALL` order. `None` when the stat was not calculated.
pub(super) type AnointRankSlots = [Option<AnointRankResult>; PowerStat::ALL.len()];

/// Build state and tree version that an anoint ranking result belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::state) struct AnointRankingCacheKey {
    pub(super) build_generation: u64,
    pub(super) revision: u64,
    pub(super) tree_version: String,
    pub(super) anoint: usize,
}

/// Bounded cache of anoint ranking results by key, least recently used first.
pub(in crate::state) type AnointRankingCache =
    EvalCache<AnointRankingCacheKey, AnointRankResult, { PowerStat::ALL.len() }>;

/// Anoint ranking of one request. It holds every stat when the requested stat has a finite
/// baseline, and only the requested stat otherwise.
#[derive(Debug, Clone)]
pub struct AnointRankingBatch {
    pub(super) key: AnointRankingCacheKey,
    pub(super) current_anoint: Option<String>,
    pub(super) used_recipe_filter: bool,
    pub(super) results: AnointRankSlots,
}

impl AnointRankingBatch {
    /// Returns the result of `stat`, if the batch calculated it.
    #[must_use]
    pub fn result(&self, stat: PowerStat) -> Option<&AnointRankResult> {
        self.results[stat.index()].as_ref()
    }

    /// Takes the result of `stat`. A stat that the batch did not calculate has no entries.
    #[must_use]
    pub fn into_result(mut self, stat: PowerStat) -> AnointRankResult {
        self.results[stat.index()].take().unwrap_or_else(|| {
            AnointRankResult::empty(stat, self.current_anoint, self.used_recipe_filter)
        })
    }
}

/// Normalizes an optional search query. Empty or whitespace-only queries match all candidates.
pub(super) fn normalized_query(query: Option<&str>) -> Option<String> {
    query
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_lowercase)
}

/// Whether a notable matches the normalized lowercase substring `query` against its name, stat
/// lines, or recipe oil/emotion names.
pub(super) fn matches_query(name: &str, stats: &[String], recipe: &[String], query: &str) -> bool {
    name.to_lowercase().contains(query)
        || stats.iter().any(|stat| stat.to_lowercase().contains(query))
        || recipe.iter().any(|oil| oil.to_lowercase().contains(query))
}

/// Computes `(delta, relative_delta)` from `before` and `after`, normalizing `-0.0` to `+0.0`.
///
/// Returns `None` when either input or `after - before` is not finite. `relative_delta` is `None`
/// when `before <= 0.0` or `delta / before` is not finite.
pub(super) fn anoint_deltas(before: f64, after: f64) -> Option<(f64, Option<f64>)> {
    if !before.is_finite() || !after.is_finite() {
        return None;
    }
    let delta = normalize_zero(after - before);
    if !delta.is_finite() {
        return None;
    }
    let relative_delta = (before > 0.0)
        .then(|| delta / before)
        .filter(|ratio| ratio.is_finite())
        .map(normalize_zero);
    Some((delta, relative_delta))
}

/// Sorts entries descending by delta, tie-breaking by notable name ascending then node ID
/// ascending.
pub(super) fn sort_entries(entries: &mut [AnointRankEntry]) {
    entries.sort_by(|a, b| {
        b.delta
            .total_cmp(&a.delta)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.node_id.cmp(&b.node_id))
    });
}
