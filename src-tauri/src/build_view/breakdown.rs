//! Tauri commands for the Calcs view: opt-in modifier breakdowns of calculated stats and
//! calculations of another skill than the main skill.

use std::collections::BTreeMap;

use pob_app::{AppError, CalcsSkillTarget, FullDpsSkillRow, SkillChoices, StatBreakdown};
use serde::Serialize;
use tauri::State;

use super::{NonFiniteKind, split_stats};
use crate::{DesktopState, run_blocking};

/// Calculated stats of the active build with the main skill of a [`CalcsSkillTarget`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct CalcsInspectView {
    /// Finite numeric stats.
    pub(crate) stats: BTreeMap<String, f64>,
    /// Stats that are `NaN` or infinite, with the kind of each.
    pub(crate) non_finite_stats: BTreeMap<String, NonFiniteKind>,
    /// Boolean stats.
    pub(crate) flags: BTreeMap<String, bool>,
    /// Text stats.
    pub(crate) strings: BTreeMap<String, String>,
    /// Contributions of the skills included in Full DPS.
    pub(crate) full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the skill, when a gem grants it.
    pub(crate) skill_choices: Option<SkillChoices>,
    /// Messages about input that the calculation could not use.
    pub(crate) warnings: Vec<String>,
}

impl DesktopState {
    pub(crate) fn stat_breakdown(
        &self,
        stat: &str,
        target: &CalcsSkillTarget,
    ) -> Result<Option<StatBreakdown>, String> {
        let state = self.lock()?;
        let Some(doc) = state.active_build() else {
            return Ok(None);
        };
        let Some(bundle) = state.bundle(doc.game) else {
            return Ok(None);
        };
        pob_app::stat_breakdown_for_target(doc, bundle, stat, target).map_err(|err| err.to_string())
    }

    /// Calculates the active build with the main skill of `target`. The build stays unchanged.
    pub(crate) fn inspect_calcs(
        &self,
        target: &CalcsSkillTarget,
    ) -> Result<CalcsInspectView, String> {
        let state = self.lock()?;
        let doc = state
            .active_build()
            .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
        let bundle = state
            .bundle(doc.game)
            .ok_or_else(|| AppError::BundleNotLoaded(doc.game).to_string())?;
        let out =
            pob_app::evaluate_calcs_target(doc, bundle, target).map_err(|err| err.to_string())?;
        let (finite_stats, non_finite_stats) = split_stats(out.stats);
        Ok(CalcsInspectView {
            stats: finite_stats,
            non_finite_stats,
            flags: out.flags,
            strings: out.strings,
            full_dps_skills: out.full_dps_skills,
            skill_choices: out.skill_choices,
            warnings: out.warnings,
        })
    }
}

/// Returns the modifier breakdown of one calculated `mainOutput` stat for the active build. A
/// `target` calculates the stat with another main skill without changing the build.
#[tauri::command]
pub(crate) async fn get_stat_breakdown(
    stat: String,
    target: Option<CalcsSkillTarget>,
    state: State<'_, DesktopState>,
) -> Result<Option<StatBreakdown>, String> {
    let target = target.unwrap_or_default();
    run_blocking(state, move |desktop| desktop.stat_breakdown(&stat, &target)).await
}

/// Calculates the active build with the main skill of `target` without changing the build.
#[tauri::command]
pub(crate) async fn inspect_calcs(
    target: CalcsSkillTarget,
    state: State<'_, DesktopState>,
) -> Result<CalcsInspectView, String> {
    run_blocking(state, move |desktop| desktop.inspect_calcs(&target)).await
}
