//! Tauri commands for the Calcs view: opt-in modifier breakdowns of calculated stats and
//! calculations of another skill than the main skill.

use std::collections::BTreeMap;

use pob_app::{
    AppError, CalcSectionView, CalcsSkillTarget, CellBreakdownView, FullDpsSkillRow, GameBundle,
    SkillChoices, StatBreakdown,
};
use pob_core::build_xml::BuildDocument;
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
    /// Sections of the actor that the tab shows.
    pub(crate) sections: Vec<CalcSectionView>,
    /// Whether the skill has a minion to show.
    pub(crate) has_minion: bool,
    /// Breakdown of the open cell.
    pub(crate) cell_breakdown: Option<CellBreakdownView>,
}

impl DesktopState {
    /// Runs `read` on the active build and its game data. `None` without either.
    fn read_active_build<T>(
        &self,
        read: impl FnOnce(&BuildDocument, &GameBundle) -> Result<Option<T>, AppError>,
    ) -> Result<Option<T>, String> {
        let state = self.lock()?;
        let Some(doc) = state.active_build() else {
            return Ok(None);
        };
        let Some(bundle) = state.bundle(doc.game) else {
            return Ok(None);
        };
        read(doc, bundle).map_err(|err| err.to_string())
    }

    pub(crate) fn stat_breakdown(
        &self,
        stat: &str,
        target: &CalcsSkillTarget,
    ) -> Result<Option<StatBreakdown>, String> {
        self.read_active_build(|doc, bundle| {
            pob_app::stat_breakdown_for_target(doc, bundle, stat, target)
        })
    }

    /// The breakdown that the sidebar shows for the stat with the breakdown `key`. `None` without
    /// a build, its game data, or a breakdown.
    pub(crate) fn sidebar_breakdown(&self, key: &str) -> Result<Option<CellBreakdownView>, String> {
        self.read_active_build(|doc, bundle| pob_app::sidebar_breakdown(doc, bundle, key))
    }

    /// Calculates the active build with the main skill of `target`. The build stays unchanged.
    /// `cell` is the cell of the Calcs tab whose breakdown is open.
    pub(crate) fn inspect_calcs(
        &self,
        target: &CalcsSkillTarget,
        cell: Option<&str>,
    ) -> Result<CalcsInspectView, String> {
        let state = self.lock()?;
        let doc = state
            .active_build()
            .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
        let bundle = state
            .bundle(doc.game)
            .ok_or_else(|| AppError::BundleNotLoaded(doc.game).to_string())?;
        calcs_inspect_view(doc, bundle, target, cell)
    }
}

/// Calculates `doc` with the main skill of `target` for the Calcs sections. `cell` is the cell
/// whose breakdown is open.
pub(crate) fn calcs_inspect_view(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
    cell: Option<&str>,
) -> Result<CalcsInspectView, String> {
    let view = pob_app::calcs_view(doc, bundle, target, cell).map_err(|err| err.to_string())?;
    let out = view.output;
    let (finite_stats, non_finite_stats) = split_stats(out.stats);
    Ok(CalcsInspectView {
        stats: finite_stats,
        non_finite_stats,
        flags: out.flags,
        strings: out.strings,
        full_dps_skills: out.full_dps_skills,
        skill_choices: out.skill_choices,
        warnings: out.warnings,
        sections: view.sections,
        has_minion: view.has_minion,
        cell_breakdown: view.cell_breakdown,
    })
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

/// Returns the breakdown that the sidebar shows for the stat with the breakdown `key`.
#[tauri::command]
pub(crate) async fn get_sidebar_breakdown(
    key: String,
    state: State<'_, DesktopState>,
) -> Result<Option<CellBreakdownView>, String> {
    run_blocking(state, move |desktop| desktop.sidebar_breakdown(&key)).await
}

/// Calculates the active build with the main skill of `target` without changing the build.
#[tauri::command]
pub(crate) async fn inspect_calcs(
    target: CalcsSkillTarget,
    cell: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<CalcsInspectView, String> {
    run_blocking(state, move |desktop| {
        desktop.inspect_calcs(&target, cell.as_deref())
    })
    .await
}
