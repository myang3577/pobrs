//! The Calcs view: opt-in modifier breakdowns of calculated stats and
//! calculations of another skill than the main skill.

use crate::WorkbenchError;

use std::collections::BTreeMap;

use pob_app::{
    AppError, CalcSectionView, CalcsSkillTarget, CalcsView, CellBreakdownView, FullDpsSkillRow,
    GameBundle, SkillChoices, StatBreakdown,
};
use pob_core::build_xml::BuildDocument;
use serde::Serialize;

use super::{NonFiniteKind, split_stats};
use crate::Workbench;

/// Calculated stats of the active build with the main skill of a [`CalcsSkillTarget`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CalcsInspectView {
    /// Finite numeric stats.
    pub stats: BTreeMap<String, f64>,
    /// Stats that are `NaN` or infinite, with the kind of each.
    pub non_finite_stats: BTreeMap<String, NonFiniteKind>,
    /// Boolean stats.
    pub flags: BTreeMap<String, bool>,
    /// Text stats.
    pub strings: BTreeMap<String, String>,
    /// Contributions of the skills included in Full DPS.
    pub full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the skill, when a gem grants it.
    pub skill_choices: Option<SkillChoices>,
    /// Messages about input that the calculation could not use.
    pub warnings: Vec<String>,
    /// Sections of the actor that the tab shows.
    pub sections: Vec<CalcSectionView>,
    /// Whether the skill has a minion to show.
    pub has_minion: bool,
    /// Breakdown of the open cell.
    pub cell_breakdown: Option<CellBreakdownView>,
}

impl Workbench {
    /// Runs `read` on the active build and its game data. `None` without either.
    fn read_active_build<T>(
        &self,
        read: impl FnOnce(&BuildDocument, &GameBundle) -> Result<Option<T>, AppError>,
    ) -> Result<Option<T>, WorkbenchError> {
        let state = self.lock()?;
        let Some(doc) = state.active_build() else {
            return Ok(None);
        };
        let Some(bundle) = state.bundle(doc.game) else {
            return Ok(None);
        };
        read(doc, bundle).map_err(WorkbenchError::from)
    }

    /// Returns the modifier breakdown for a calculation stat.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn stat_breakdown(
        &self,
        stat: &str,
        target: &CalcsSkillTarget,
    ) -> Result<Option<StatBreakdown>, WorkbenchError> {
        self.read_active_build(|doc, bundle| {
            pob_app::stat_breakdown_for_target(doc, bundle, stat, target)
        })
    }

    /// The breakdown that the sidebar shows for the stat with the breakdown `key`. `None` without
    /// a build, its game data, or a breakdown.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn sidebar_breakdown(
        &self,
        key: &str,
    ) -> Result<Option<CellBreakdownView>, WorkbenchError> {
        self.read_active_build(|doc, bundle| pob_app::sidebar_breakdown(doc, bundle, key))
    }

    /// Calculates the active build with the main skill of `target`. The build stays unchanged.
    /// `cell` is the cell of the Calcs tab whose breakdown is open.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn inspect_calcs(
        &self,
        target: &CalcsSkillTarget,
        cell: Option<&str>,
    ) -> Result<CalcsInspectView, WorkbenchError> {
        let state = self.lock()?;
        let view = state.calcs_view(target, cell)?;
        Ok(calcs_inspect_view_from(view))
    }
}

/// Calculates `doc` with the main skill of `target` for the Calcs sections. `cell` is the cell
/// whose breakdown is open.
pub(crate) fn calcs_inspect_view(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
    cell: Option<&str>,
) -> Result<CalcsInspectView, WorkbenchError> {
    let view = pob_app::calcs_view(doc, bundle, target, cell)?;
    Ok(calcs_inspect_view_from(view))
}

fn calcs_inspect_view_from(view: CalcsView) -> CalcsInspectView {
    let out = view.output;
    let (finite_stats, non_finite_stats) = split_stats(out.stats);
    CalcsInspectView {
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
    }
}

#[cfg(test)]
mod tests;
