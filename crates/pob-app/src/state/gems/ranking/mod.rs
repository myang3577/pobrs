//! Support gem ranking: the stat change of adding each compatible support gem to a skill group.
//!
//! Each delta matches adding the gem with the same level and quality to the group while the
//! group is the enabled main socket group.

mod cache;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::game_data::{GameDataBundle, GemDef, GemListing};
use serde::{Deserialize, Serialize};

pub(in crate::state) use self::cache::SupportRankingCache;
use super::{MAX_FORM_LEVEL, gem_color};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::state::edit::{active_skill_set_ref, not_found, skill_group_mut};
use crate::{AppError, AppState, GameBundle, UnifiedCalcOutput, evaluate_build};

/// Most worker threads that one request uses.
pub(super) const MAX_SUPPORT_WORKERS: usize = 16;

/// Highest gem quality that a ranking request accepts.
const MAX_RANK_QUALITY: u32 = 30;

/// Worker threads that one support ranking request uses on this host: the hardware parallelism,
/// at most [`MAX_SUPPORT_WORKERS`].
#[must_use]
pub fn support_ranking_workers() -> usize {
    available_workers(MAX_SUPPORT_WORKERS)
}

/// Stat that the support gem ranking compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportRankStat {
    /// Combined damage per second of the group skill (`CombinedDPS`, else `TotalDPS`).
    CombinedDps,
    /// Hit damage per second of the group skill (`TotalDPS`).
    HitDps,
    /// Damage per second of all skills in the full DPS (`FullDPS`).
    FullDps,
    /// Total effective hit pool (`TotalEHP`).
    Ehp,
    /// Maximum hit taken (`SecondMinimalMaximumHitTaken`, else `PhysicalMaximumHitTaken`).
    MaxHit,
}

impl SupportRankStat {
    /// Every stat, in [`SupportRankStat::index`] order.
    pub const ALL: [Self; 5] = [
        Self::CombinedDps,
        Self::HitDps,
        Self::FullDps,
        Self::Ehp,
        Self::MaxHit,
    ];

    /// Calculation output keys of the stat. The first key that the output has gives the value.
    #[must_use]
    pub const fn output_keys(self) -> &'static [&'static str] {
        match self {
            Self::CombinedDps => &["CombinedDPS", "TotalDPS"],
            Self::HitDps => &["TotalDPS"],
            Self::FullDps => &["FullDPS"],
            Self::Ehp => &["TotalEHP"],
            Self::MaxHit => &["SecondMinimalMaximumHitTaken", "PhysicalMaximumHitTaken"],
        }
    }

    /// Position of the stat in [`SupportRankStat::ALL`].
    pub(super) const fn index(self) -> usize {
        match self {
            Self::CombinedDps => 0,
            Self::HitDps => 1,
            Self::FullDps => 2,
            Self::Ehp => 3,
            Self::MaxHit => 4,
        }
    }

    /// Key and finite value of the stat in `output`, or `None` when it is missing or not finite.
    pub(super) fn resolve(self, output: &UnifiedCalcOutput) -> Option<(&'static str, f64)> {
        self.output_keys()
            .iter()
            .find_map(|&key| output.stat(key).map(|value| (key, value)))
            .filter(|(_, value)| value.is_finite())
            .map(|(key, value)| (key, normalize_zero(value)))
    }
}

/// Resolved output key and finite baseline value of each stat, in [`SupportRankStat::index`]
/// order.
pub(super) type ResolvedBaselines = [Option<(&'static str, f64)>; 5];

/// Normalizes `-0.0` to `+0.0` so JSON output and `f64::total_cmp` treat zero consistently.
fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

/// Reads each stat from `output` using the exact key resolved on the baseline.
pub(super) fn read_resolved(
    output: &UnifiedCalcOutput,
    baselines: &ResolvedBaselines,
) -> [Option<f64>; 5] {
    baselines.map(|resolved| {
        let (key, _) = resolved?;
        output.stat(key).filter(|value| value.is_finite())
    })
}

/// Computes `(delta, relative_delta)` from `before` and `after`, normalizing `-0.0` to `+0.0`
/// and returning `None` when `delta` is not finite.
pub(super) fn stat_deltas(before: f64, after: f64) -> Option<(f64, f64)> {
    let delta = normalize_zero(after - before);
    if !delta.is_finite() {
        return None;
    }
    let relative_delta = (before > 0.0)
        .then(|| delta / before)
        .filter(|value| value.is_finite())
        .map_or(0.0, normalize_zero);
    Some((delta, relative_delta))
}

/// Stat change of adding one support gem to the group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SupportRankEntry {
    /// Upstream gem id.
    pub gem_id: String,
    /// Id of the support skill that the gem grants.
    pub skill_id: String,
    /// Display name of the gem.
    pub name: String,
    /// Gem color: `str`, `dex`, `int`, or `none`.
    pub color: String,
    /// Gem level of the evaluation.
    pub level: u32,
    /// Gem quality of the evaluation.
    pub quality: u32,
    /// Sorted gem tags.
    pub tags: Vec<String>,
    /// Finite stat change `after - before`.
    pub delta: f64,
    /// `delta / before` when the baseline is positive, else `0`.
    pub relative_delta: f64,
}

/// Ranking of the compatible support gems of one skill group for one stat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SupportRankingResult {
    /// Index of the skill group in the active skill set.
    pub group_index: usize,
    /// Compared stat.
    pub stat: SupportRankStat,
    /// Stat value without a new gem, or `0` when the build has no finite value.
    pub baseline_value: f64,
    /// Entries by descending delta, then name, then skill id. Supports without a finite delta
    /// are absent.
    pub entries: Vec<SupportRankEntry>,
}

impl SupportRankingResult {
    fn empty(group_index: usize, stat: SupportRankStat) -> Self {
        Self {
            group_index,
            stat,
            baseline_value: 0.0,
            entries: Vec::new(),
        }
    }
}

/// Result of each stat, in [`SupportRankStat::index`] order. `None` when the stat was not
/// calculated.
pub(super) type SupportRankSlots = [Option<SupportRankingResult>; 5];

/// Build state, skill group, and gem settings that a support ranking belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::state) struct SupportRankingCacheKey {
    pub(super) build_generation: u64,
    pub(super) revision: u64,
    pub(super) group_index: usize,
    /// Gem level of every candidate. `None` uses the natural maximum level of each gem.
    pub(super) level_override: Option<u32>,
    pub(super) quality: u32,
}

/// Support ranking of one request. It holds all five stats when the requested stat has a finite
/// baseline, and only the requested stat otherwise.
#[derive(Debug, Clone)]
pub struct SupportRankingBatch {
    pub(super) key: SupportRankingCacheKey,
    pub(super) results: SupportRankSlots,
}

impl SupportRankingBatch {
    /// Returns the result of `stat`, if the batch calculated it.
    #[must_use]
    pub fn result(&self, stat: SupportRankStat) -> Option<&SupportRankingResult> {
        self.results[stat.index()].as_ref()
    }

    /// Takes the result of `stat`. A stat that the batch did not calculate has no entries.
    #[must_use]
    pub fn into_result(mut self, stat: SupportRankStat) -> SupportRankingResult {
        self.results[stat.index()]
            .take()
            .unwrap_or_else(|| SupportRankingResult::empty(self.key.group_index, stat))
    }
}

/// Copy of the active build, prepared for ranking, and its game data. It lets the evaluation
/// run without the state.
///
/// The copy makes the ranked group the enabled main socket group, so that `CombinedDPS` and
/// `TotalDPS` belong to its skill. `include_in_full_dps` of the group stays as it is, so a
/// `FullDPS` delta is the change that adding the gem makes to the full DPS of the build: zero
/// when the group is not in the full DPS.
#[derive(Debug, Clone)]
pub struct SupportRankingSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    key: SupportRankingCacheKey,
}

/// One support gem to evaluate.
struct Candidate<'a> {
    gem: &'a GemDef,
    spec: GemSpec,
}

/// Stats of the build after one candidate gem is added.
struct CandidateRow<'c, 'a> {
    candidate: &'c Candidate<'a>,
    /// Finite value of each stat, in [`SupportRankStat::index`] order.
    after: [Option<f64>; 5],
}

fn validate_overrides(level: Option<u32>, quality: Option<u32>) -> Result<(), AppError> {
    if let Some(level) = level.filter(|level| !(1..=MAX_FORM_LEVEL).contains(level)) {
        return Err(AppError::InvalidInput(format!(
            "gem level {level} is not in 1..={MAX_FORM_LEVEL}"
        )));
    }
    if let Some(quality) = quality.filter(|&quality| quality > MAX_RANK_QUALITY) {
        return Err(AppError::InvalidInput(format!(
            "gem quality {quality} is not in 0..={MAX_RANK_QUALITY}"
        )));
    }
    Ok(())
}

impl AppState {
    /// Key of the current build state for a ranking of `group_index`.
    pub(super) fn support_ranking_key(
        &self,
        group_index: usize,
        level_override: Option<u32>,
        quality_override: Option<u32>,
    ) -> Result<SupportRankingCacheKey, AppError> {
        validate_overrides(level_override, quality_override)?;
        let doc = self.active_build_ref()?;
        if self.bundle(doc.game).is_none() {
            return Err(AppError::BundleNotLoaded(doc.game));
        }
        let groups = active_skill_set_ref(doc).map_or(0, |set| set.groups.len());
        if group_index >= groups {
            return Err(not_found(format_args!("skill group {group_index}")));
        }
        Ok(SupportRankingCacheKey {
            build_generation: self.build_generation,
            revision: self.revision,
            group_index,
            level_override,
            quality: quality_override.unwrap_or(0),
        })
    }

    /// Copies the active build and its game data for [`SupportRankingSnapshot::compute`].
    ///
    /// `level_override` sets the level of every candidate gem (`1..=40`). Without it, each gem
    /// has its natural maximum level. `quality_override` sets the quality (`0..=30`, default 0).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the skill group
    /// does not exist, or an override is out of range.
    pub fn support_ranking_snapshot(
        &self,
        group_index: usize,
        level_override: Option<u32>,
        quality_override: Option<u32>,
    ) -> Result<SupportRankingSnapshot, AppError> {
        let key = self.support_ranking_key(group_index, level_override, quality_override)?;
        let mut doc = self.active_build_ref()?.clone();
        let bundle = self
            .bundle_shared(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let main_socket_group = u32::try_from(group_index + 1)
            .map_err(|_| not_found(format_args!("skill group {group_index}")))?;
        skill_group_mut(&mut doc, group_index)?.enabled = true;
        doc.meta.main_socket_group = main_socket_group;
        Ok(SupportRankingSnapshot { doc, bundle, key })
    }
}

/// Skill ids of the supports that the game engine of `doc` can add to the group.
fn compatible_ids(doc: &BuildDocument, group: usize, data: &GameDataBundle) -> Vec<String> {
    match doc.game {
        Game::Poe1 => pob_poe1::calc::compatible_support_skill_ids(doc, group, data),
        Game::Poe2 => pob_poe2::calc::compatible_support_skill_ids(doc, group, data),
    }
}

impl SupportRankingSnapshot {
    /// Compatible support gems, one for each support skill, sorted by skill id.
    fn candidates(&self) -> Vec<Candidate<'_>> {
        let data = &self.bundle.data;
        compatible_ids(&self.doc, self.key.group_index, data)
            .iter()
            .filter_map(|id| {
                data.gems
                    .iter()
                    .find(|gem| gem.is_support && gem.granted_effect_id == *id)
                    .filter(|gem| gem.listing == GemListing::Listed)
            })
            .map(|gem| Candidate {
                gem,
                spec: self.candidate_spec(gem),
            })
            .collect()
    }

    /// The gem that [`AppState::add_gem`] adds for `gem` with the level and quality of the key.
    fn candidate_spec(&self, gem: &GemDef) -> GemSpec {
        let level = self
            .key
            .level_override
            .unwrap_or_else(|| gem.natural_max_level.clamp(1, MAX_FORM_LEVEL));
        GemSpec {
            name_spec: gem.name.clone(),
            skill_id: Some(gem.granted_effect_id.clone()),
            gem_id: Some(gem.id.clone()),
            level: Some(level),
            quality: Some(self.key.quality),
            enabled: true,
            count: 1,
            enable_global1: true,
            enable_global2: true,
            ..GemSpec::default()
        }
    }

    /// Number of support gems that a request evaluates.
    #[must_use]
    pub fn candidate_count(&self) -> usize {
        self.candidates().len()
    }

    /// Ranks the compatible support gems of the group by their change of `stat`.
    ///
    /// The baseline is calculated once. Supports whose stat is missing or not finite have no
    /// entry. The state and history stay unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error if the baseline calculation fails.
    pub fn compute(&self, stat: SupportRankStat) -> Result<SupportRankingResult, AppError> {
        Ok(self.compute_batch(stat)?.into_result(stat))
    }

    /// Like [`SupportRankingSnapshot::compute`], but when the baseline of `stat` is finite it
    /// also returns the other four stats from the same candidate evaluations.
    ///
    /// # Errors
    ///
    /// Returns an error if the baseline calculation fails.
    pub fn compute_batch(&self, stat: SupportRankStat) -> Result<SupportRankingBatch, AppError> {
        self.compute_batch_on(stat, support_ranking_workers())
    }

    /// [`SupportRankingSnapshot::compute_batch`] on at most `workers` threads.
    pub(super) fn compute_batch_on(
        &self,
        stat: SupportRankStat,
        workers: usize,
    ) -> Result<SupportRankingBatch, AppError> {
        let key = self.key.clone();
        let baseline = evaluate_build(&self.doc, &self.bundle)?;
        let baselines = SupportRankStat::ALL.map(|each| each.resolve(&baseline));
        let mut results = SupportRankSlots::default();
        if baselines[stat.index()].is_none() {
            // The other stats are not evaluated, so they stay uncalculated.
            results[stat.index()] = Some(SupportRankingResult::empty(key.group_index, stat));
            return Ok(SupportRankingBatch { key, results });
        }
        let candidates = self.candidates();
        let rows = evaluate_parallel(
            &candidates,
            workers,
            || self.doc.clone(),
            |doc, candidate| self.evaluate_candidate(doc, candidate, &baselines),
        );
        for (each, resolved) in SupportRankStat::ALL.into_iter().zip(baselines) {
            results[each.index()] = Some(resolved.map_or_else(
                || SupportRankingResult::empty(key.group_index, each),
                |(_, before)| self.ranking(each, before, &rows),
            ));
        }
        Ok(SupportRankingBatch { key, results })
    }

    /// Adds the candidate gem to the group of `doc`, evaluates the build, and removes the gem.
    fn evaluate_candidate<'c, 'a>(
        &self,
        doc: &mut BuildDocument,
        candidate: &'c Candidate<'a>,
        baselines: &ResolvedBaselines,
    ) -> Option<CandidateRow<'c, 'a>> {
        skill_group_mut(doc, self.key.group_index)
            .ok()?
            .gems
            .push(candidate.spec.clone());
        let after = evaluate_build(doc, &self.bundle);
        if let Ok(group) = skill_group_mut(doc, self.key.group_index) {
            group.gems.pop();
        }
        let after = after.ok()?;
        Some(CandidateRow {
            candidate,
            after: read_resolved(&after, baselines),
        })
    }

    /// Entries of `stat` with a finite delta from `before`, ranked.
    fn ranking(
        &self,
        stat: SupportRankStat,
        before: f64,
        rows: &[CandidateRow<'_, '_>],
    ) -> SupportRankingResult {
        let mut entries: Vec<SupportRankEntry> = rows
            .iter()
            .filter_map(|row| {
                let (delta, relative_delta) = stat_deltas(before, row.after[stat.index()]?)?;
                Some(entry(row.candidate, delta, relative_delta))
            })
            .collect();
        entries.sort_by(|a, b| {
            b.delta
                .total_cmp(&a.delta)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.skill_id.cmp(&b.skill_id))
        });
        SupportRankingResult {
            group_index: self.key.group_index,
            stat,
            baseline_value: before,
            entries,
        }
    }
}

fn entry(candidate: &Candidate<'_>, delta: f64, relative_delta: f64) -> SupportRankEntry {
    let gem = candidate.gem;
    SupportRankEntry {
        gem_id: gem.id.clone(),
        skill_id: gem.granted_effect_id.clone(),
        name: gem.name.clone(),
        color: gem_color(gem).to_owned(),
        level: candidate.spec.level.unwrap_or(1),
        quality: candidate.spec.quality.unwrap_or(0),
        tags: gem.tags.clone(),
        delta,
        relative_delta,
    }
}
