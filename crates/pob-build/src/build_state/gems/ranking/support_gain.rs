//! The damage that each support gem of a skill group adds to the skill of the group: the combined
//! damage per second with the gem and without it.

use std::sync::Arc;

use pob_core::build_xml::BuildDocument;

use super::super::gem_is_support;
use super::{GemRankStat, gem_ranking_workers};
use crate::build_state::edit::{active_skill_set_ref, not_found, skill_group_mut};
use crate::evaluate::evaluate_parallel;
use crate::{BuildError, BuildState, CancelToken, GameData, evaluate_build};

/// The damage of the main active skill of a skill group with and without one of its supports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SupportGain {
    /// Index of the support in the group.
    pub gem_index: usize,
    /// Combined damage per second without the support.
    pub without: f64,
    /// Combined damage per second with the support.
    pub with: f64,
}

impl SupportGain {
    /// The damage that the support adds, in percent of the damage without it. `None` when the
    /// skill has no damage without the support.
    #[must_use]
    pub fn percent(&self) -> Option<f64> {
        (self.without > 0.0).then(|| (self.with / self.without - 1.0) * 100.0)
    }
}

/// Copy of the active build and its game data, with the skill group as the main skill. It lets the
/// evaluation run without the state.
#[derive(Debug, Clone)]
pub struct SupportGainSnapshot {
    doc: BuildDocument,
    game_data: Arc<GameData>,
    group_index: usize,
}

impl BuildState {
    /// Copies the active build and its game data for [`SupportGainSnapshot::compute`].
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the skill group
    /// does not exist.
    pub fn support_gain_snapshot(
        &self,
        group_index: usize,
    ) -> Result<SupportGainSnapshot, BuildError> {
        let missing = || not_found(format_args!("skill group {group_index}"));
        let mut doc = self.active_build_ref()?.clone();
        let game_data = self
            .game_data_shared(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        active_skill_set_ref(&doc)
            .and_then(|set| set.groups.get(group_index))
            .ok_or_else(missing)?;
        doc.meta.main_socket_group = u32::try_from(group_index + 1).map_err(|_| missing())?;
        Ok(SupportGainSnapshot {
            doc,
            game_data,
            group_index,
        })
    }
}

impl SupportGainSnapshot {
    /// The gain of each support of the group, in gem order. A disabled support has the gain that
    /// it would add. The list is empty when the skill of the group has no damage value.
    ///
    /// # Errors
    ///
    /// Returns an error if the calculation of the build fails or `cancel` is canceled (stopping
    /// before the next support).
    pub fn compute(&self, cancel: &CancelToken) -> Result<Vec<SupportGain>, BuildError> {
        cancel.check()?;
        let supports: Vec<(usize, bool)> = active_skill_set_ref(&self.doc)
            .and_then(|set| set.groups.get(self.group_index))
            .map_or_default(|group| {
                let gems = group.gems.iter().enumerate();
                gems.filter(|(_, gem)| gem_is_support(Some(&self.game_data.data), gem))
                    .map(|(index, gem)| (index, gem.enabled))
                    .collect()
            });
        if supports.is_empty() {
            return Ok(Vec::new());
        }
        let stat = GemRankStat::CombinedDps;
        let baseline = evaluate_build(&self.doc, &self.game_data)?;
        let Some((key, current)) = stat.resolve(&baseline) else {
            return Ok(Vec::new());
        };
        let mut gains = evaluate_parallel(
            &supports,
            gem_ranking_workers(),
            || self.doc.clone(),
            |doc, &(gem_index, enabled)| {
                if cancel.is_canceled() {
                    return None;
                }
                let toggled = self.toggled(doc, gem_index, key)?;
                let (with, without) = if enabled {
                    (current, toggled)
                } else {
                    (toggled, current)
                };
                Some(SupportGain {
                    gem_index,
                    without,
                    with,
                })
            },
        );
        cancel.check()?;
        gains.sort_by_key(|gain| gain.gem_index);
        Ok(gains)
    }

    /// The finite value of `key` with gem `gem_index` toggled. `doc` keeps its gems.
    fn toggled(&self, doc: &mut BuildDocument, gem_index: usize, key: &str) -> Option<f64> {
        let toggle = |doc: &mut BuildDocument| {
            let group = skill_group_mut(doc, self.group_index).ok()?;
            let gem = group.gems.get_mut(gem_index)?;
            gem.enabled = !gem.enabled;
            Some(())
        };
        toggle(doc)?;
        let output = evaluate_build(doc, &self.game_data);
        toggle(doc)?;
        output
            .ok()?
            .stat_with_minion(key)
            .filter(|value| value.is_finite())
    }
}
