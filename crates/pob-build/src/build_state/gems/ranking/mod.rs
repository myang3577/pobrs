//! Gem ranking: the stat change of choosing each gem that can matter in a gem slot of a skill
//! group: the compatible support gems, and the active gems with a global effect, such as auras
//! (`GemSelectControl:UpdateSortCache`).
//!
//! Each delta is the change of the stat of the build when the gem replaces the gem of the slot, or
//! is added in the slot after the last gem (`GemSelectControl:CalcOutputWithThisGem`).

mod cache;
#[cfg(test)]
mod cancel_tests;
mod stat;
#[cfg(test)]
mod stat_tests;
mod support_gain;
#[cfg(test)]
mod support_gain_tests;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::game_data::{GemDef, GemListing, SkillDef};

pub(in crate::build_state) use self::cache::GemRankingCache;
pub use self::stat::GemRankStat;
use self::stat::{RANK_STAT_COUNT, ResolvedBaselines, normalize_zero, read_resolved};
pub use self::support_gain::{SupportGain, SupportGainSnapshot};
use super::{chosen_gem_spec, place_gem, unplace_gem};
use crate::build_state::edit::{active_skill_set_ref, not_found, skill_group_mut};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::{BuildError, BuildState, CancelToken, GameData, evaluate_build};

/// Most worker threads that one request uses.
pub(super) const MAX_GEM_WORKERS: usize = 16;

/// Worker threads that one gem ranking request uses on this host: the hardware parallelism,
/// at most [`MAX_GEM_WORKERS`].
#[must_use]
pub fn gem_ranking_workers() -> usize {
    available_workers(MAX_GEM_WORKERS)
}

/// The finite stat change `after - before`, with `-0.0` as `+0.0`. `None` when it is not finite.
pub(super) fn finite_delta(before: f64, after: f64) -> Option<f64> {
    Some(normalize_zero(after - before)).filter(|delta| delta.is_finite())
}

/// Stat change of choosing one gem in the gem slot.
#[derive(Debug, Clone, PartialEq)]
pub struct GemRankEntry {
    /// Upstream gem id.
    pub gem_id: String,
    /// Display name of the gem.
    pub name: String,
    /// Whether the gem is a support gem that can support the group (`canSupport`). Else it is an
    /// active gem with a global effect.
    pub is_support: bool,
    /// Finite stat change `after - before`. `None` when the build has no finite value of the
    /// stat before or after.
    pub delta: Option<f64>,
}

/// Ranking of the gems of one gem slot for one stat.
#[derive(Debug, Clone, PartialEq)]
pub struct GemRankingResult {
    /// Index of the skill group in the active skill set.
    pub group_index: usize,
    /// Index of the gem slot in the group. The gem count is the slot after the last gem.
    pub gem_index: usize,
    /// Compared stat.
    pub stat: GemRankStat,
    /// Entries by descending delta, then name, then gem id. Entries without a delta come last.
    pub entries: Vec<GemRankEntry>,
}

/// Result of each stat, in [`GemRankStat::index`] order. `None` when the stat was not
/// calculated.
pub(super) type GemRankSlots = [Option<GemRankingResult>; RANK_STAT_COUNT];

/// Build state and gem slot that a gem ranking belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::build_state) struct GemRankingCacheKey {
    pub(super) build_generation: u64,
    pub(super) revision: u64,
    pub(super) group_index: usize,
    pub(super) gem_index: usize,
}

/// Gem ranking of one request. It holds every stat when the requested stat has a finite
/// baseline, and only the requested stat otherwise.
#[derive(Debug, Clone)]
pub struct GemRankingBatch {
    pub(super) key: GemRankingCacheKey,
    pub(super) results: GemRankSlots,
}

impl GemRankingBatch {
    /// Returns the result of `stat`, if the batch calculated it.
    #[must_use]
    pub fn result(&self, stat: GemRankStat) -> Option<&GemRankingResult> {
        self.results[stat.index()].as_ref()
    }

    /// Takes the result of `stat`. A stat that the batch did not calculate has no entries.
    #[must_use]
    pub fn into_result(mut self, stat: GemRankStat) -> GemRankingResult {
        self.results[stat.index()]
            .take()
            .unwrap_or_else(|| GemRankingResult {
                group_index: self.key.group_index,
                gem_index: self.key.gem_index,
                stat,
                entries: Vec::new(),
            })
    }
}

/// Copy of the active build and its game data. It lets the evaluation run without the state.
#[derive(Debug, Clone)]
pub struct GemRankingSnapshot {
    doc: BuildDocument,
    game_data: Arc<GameData>,
    key: GemRankingCacheKey,
}

/// One gem to evaluate.
struct Candidate<'a> {
    gem: &'a GemDef,
    spec: GemSpec,
}

/// Stats of the build with one candidate gem in the slot.
struct CandidateRow<'c, 'a> {
    candidate: &'c Candidate<'a>,
    /// Finite value of each stat, in [`GemRankStat::index`] order. All `None` when the
    /// calculation fails.
    after: [Option<f64>; RANK_STAT_COUNT],
}

impl BuildState {
    /// Key of the current build state for a ranking of gem slot `gem_index` of `group_index`.
    pub(super) fn gem_ranking_key(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<GemRankingCacheKey, BuildError> {
        let doc = self.active_build_ref()?;
        if self.game_data(doc.game).is_none() {
            return Err(BuildError::GameDataNotLoaded(doc.game));
        }
        let group = active_skill_set_ref(doc)
            .and_then(|set| set.groups.get(group_index))
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
        if gem_index > group.gems.len() {
            return Err(not_found(format_args!(
                "gem slot {gem_index} of skill group {group_index}"
            )));
        }
        Ok(GemRankingCacheKey {
            build_generation: self.build_generation,
            revision: self.revision,
            group_index,
            gem_index,
        })
    }

    /// Copies the active build and its game data for [`GemRankingSnapshot::compute`]. The
    /// ranking puts each candidate in gem slot `gem_index` of the group: the gem count is the
    /// slot after the last gem.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the skill group
    /// or the gem slot does not exist.
    pub fn gem_ranking_snapshot(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<GemRankingSnapshot, BuildError> {
        let key = self.gem_ranking_key(group_index, gem_index)?;
        let doc = self.active_build_ref()?.clone();
        let game_data = self
            .game_data_shared(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        Ok(GemRankingSnapshot {
            doc,
            game_data,
            key,
        })
    }
}

/// Skill ids of the supports that the game engine of `doc` can add to the group.
fn compatible_ids(doc: &BuildDocument, group: usize, game_data: &GameData) -> Vec<String> {
    let data = &game_data.data;
    match &game_data.mod_parser {
        crate::GameModParser::Poe1(parser) if doc.game == Game::Poe1 => {
            pob_poe1::calc::compatible_support_skill_ids(doc, group, data, parser)
        }
        crate::GameModParser::Poe2(_) if doc.game == Game::Poe2 => {
            pob_poe2::calc::compatible_support_skill_ids(doc, group, data)
        }
        _ => Vec::new(),
    }
}

/// Whether the skill changes more than itself, as an aura does.
fn has_global_effect(game: Game, skill: &SkillDef) -> bool {
    match game {
        Game::Poe1 => pob_poe1::calc::has_global_effect(skill),
        Game::Poe2 => pob_poe2::calc::has_global_effect(skill),
    }
}

impl GemRankingSnapshot {
    /// The compatible support gems, one for each support skill, and the active gems with a global
    /// effect.
    fn candidates(&self) -> Vec<Candidate<'_>> {
        let data = &self.game_data.data;
        let supports = compatible_ids(&self.doc, self.key.group_index, &self.game_data);
        let gem_of = |id: &String| {
            let mut gems = data.gems.iter();
            gems.find(|gem| gem.is_support && gem.granted_effect_id == *id)
        };
        let actives = data.gems.iter().filter(|gem| {
            let skill = data.skill_by_id(&gem.granted_effect_id);
            !gem.is_support && skill.is_some_and(|skill| has_global_effect(self.doc.game, skill))
        });
        supports
            .iter()
            .filter_map(gem_of)
            .chain(actives)
            .filter(|gem| matches!(gem.listing, GemListing::Listed | GemListing::Legacy))
            .map(|gem| Candidate {
                gem,
                spec: self.candidate_spec(gem),
            })
            .collect()
    }

    /// The gem that choosing `gem` puts in the slot.
    fn candidate_spec(&self, gem: &GemDef) -> GemSpec {
        let current = active_skill_set_ref(&self.doc)
            .and_then(|set| set.groups.get(self.key.group_index))
            .and_then(|group| group.gems.get(self.key.gem_index));
        chosen_gem_spec(&self.doc, &self.game_data.data, gem, current)
    }

    /// Number of gems that a request evaluates.
    #[must_use]
    pub fn candidate_count(&self) -> usize {
        self.candidates().len()
    }

    /// Ranks the gems for the slot by their change of `stat`.
    ///
    /// The baseline is calculated once. Gems whose stat is missing or not finite have no delta.
    /// The state and history stay unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error if the baseline calculation fails or `cancel` is canceled (stopping
    /// before the next candidate).
    pub fn compute(
        &self,
        stat: GemRankStat,
        cancel: &CancelToken,
    ) -> Result<GemRankingResult, BuildError> {
        Ok(self.compute_batch(stat, cancel)?.into_result(stat))
    }

    /// Like [`GemRankingSnapshot::compute`], but when the baseline of `stat` is finite it
    /// also returns the other stats from the same candidate evaluations.
    ///
    /// # Errors
    ///
    /// Returns an error if the baseline calculation fails or `cancel` is canceled (stopping
    /// before the next candidate).
    pub fn compute_batch(
        &self,
        stat: GemRankStat,
        cancel: &CancelToken,
    ) -> Result<GemRankingBatch, BuildError> {
        self.compute_batch_on(stat, gem_ranking_workers(), cancel)
    }

    /// [`GemRankingSnapshot::compute_batch`] on at most `workers` threads.
    pub(super) fn compute_batch_on(
        &self,
        stat: GemRankStat,
        workers: usize,
        cancel: &CancelToken,
    ) -> Result<GemRankingBatch, BuildError> {
        let key = self.key.clone();
        cancel.check()?;
        let baseline = evaluate_build(&self.doc, &self.game_data)?;
        let baselines = GemRankStat::ALL.map(|each| each.resolve(&baseline));
        let candidates = self.candidates();
        cancel.check()?;
        let mut results = GemRankSlots::default();
        if baselines[stat.index()].is_none() {
            // Without a baseline no gem has a delta, and the other stats stay uncalculated.
            let rows: Vec<CandidateRow<'_, '_>> = candidates
                .iter()
                .map(|candidate| CandidateRow {
                    candidate,
                    after: [None; RANK_STAT_COUNT],
                })
                .collect();
            results[stat.index()] = Some(self.ranking(stat, None, &rows));
            return Ok(GemRankingBatch { key, results });
        }
        let rows = evaluate_parallel(
            &candidates,
            workers,
            || self.doc.clone(),
            |doc, candidate| {
                (!cancel.is_canceled()).then(|| self.evaluate_candidate(doc, candidate, &baselines))
            },
        );
        cancel.check()?;
        for (each, resolved) in GemRankStat::ALL.into_iter().zip(baselines) {
            let before = resolved.map(|(_, value)| value);
            results[each.index()] = Some(self.ranking(each, before, &rows));
        }
        Ok(GemRankingBatch { key, results })
    }

    /// Puts the candidate gem in the slot of `doc`, evaluates the build, and puts the slot back.
    fn evaluate_candidate<'c, 'a>(
        &self,
        doc: &mut BuildDocument,
        candidate: &'c Candidate<'a>,
        baselines: &ResolvedBaselines,
    ) -> CandidateRow<'c, 'a> {
        let (group_index, gem_index) = (self.key.group_index, self.key.gem_index);
        let placed = skill_group_mut(doc, group_index)
            .and_then(|group| place_gem(group, gem_index, candidate.spec.clone()));
        let after = placed
            .as_ref()
            .ok()
            .and_then(|_| evaluate_build(doc, &self.game_data).ok())
            .map_or([None; RANK_STAT_COUNT], |output| {
                read_resolved(&output, baselines)
            });
        if let (Ok(replaced), Ok(group)) = (placed, skill_group_mut(doc, group_index)) {
            unplace_gem(group, gem_index, replaced);
        }
        CandidateRow { candidate, after }
    }

    /// Entries of `stat` with their delta from `before`, ranked.
    fn ranking(
        &self,
        stat: GemRankStat,
        before: Option<f64>,
        rows: &[CandidateRow<'_, '_>],
    ) -> GemRankingResult {
        let mut entries: Vec<GemRankEntry> = rows
            .iter()
            .map(|row| {
                let gem = row.candidate.gem;
                let after = row.after[stat.index()];
                GemRankEntry {
                    gem_id: gem.id.clone(),
                    name: gem.name.clone(),
                    is_support: gem.is_support,
                    delta: before.zip(after).and_then(|(b, a)| finite_delta(b, a)),
                }
            })
            .collect();
        entries.sort_by(|a, b| {
            let delta = |entry: &GemRankEntry| entry.delta.unwrap_or(f64::NEG_INFINITY);
            delta(b)
                .total_cmp(&delta(a))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.gem_id.cmp(&b.gem_id))
        });
        GemRankingResult {
            group_index: self.key.group_index,
            gem_index: self.key.gem_index,
            stat,
            entries,
        }
    }
}
