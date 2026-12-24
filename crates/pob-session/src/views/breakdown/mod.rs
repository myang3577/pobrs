//! The Calcs view: opt-in modifier breakdowns of calculated stats and
//! calculations of another skill than the main skill.

use crate::SessionError;

use std::collections::BTreeMap;

use pob_build::{
    BuildError, CalcSectionView, CalcsSkillTarget, CalcsView, CellBreakdownView, GameData,
    SkillChoices,
};
use pob_core::build_xml::BuildDocument;

use crate::BuildSession;

/// Calculated stats of the active build with the main skill of a [`CalcsSkillTarget`].
#[derive(Debug, Clone, PartialEq)]
pub struct CalcsInspectView {
    /// Text stats.
    pub strings: BTreeMap<String, String>,
    /// Choices of the skill, when a gem grants it.
    pub skill_choices: Option<SkillChoices>,
    /// Sections of the actor that the tab shows.
    pub sections: Vec<CalcSectionView>,
    /// Whether the skill has a minion to show.
    pub has_minion: bool,
    /// The id of the cell that explains each sidebar stat of the shown actor, by the breakdown key
    /// of the row of the stat.
    pub stat_cells: BTreeMap<String, String>,
    /// Breakdown of the open cell.
    pub cell_breakdown: Option<CellBreakdownView>,
}

impl BuildSession {
    /// Runs `read` on the active build and its game data. `None` without either.
    fn read_active_build<T>(
        &self,
        read: impl FnOnce(&BuildDocument, &GameData) -> Result<Option<T>, BuildError>,
    ) -> Result<Option<T>, SessionError> {
        let state = self.lock()?;
        let Some(doc) = state.active_build() else {
            return Ok(None);
        };
        let Some(game_data) = state.game_data(doc.game) else {
            return Ok(None);
        };
        read(doc, game_data).map_err(SessionError::from)
    }

    /// The breakdown that the sidebar shows for the stat with the breakdown `key`. `None` without
    /// a build, its game data, or a breakdown.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn sidebar_breakdown(&self, key: &str) -> Result<Option<CellBreakdownView>, SessionError> {
        self.read_active_build(|doc, game_data| pob_build::sidebar_breakdown(doc, game_data, key))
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
    ) -> Result<CalcsInspectView, SessionError> {
        let state = self.lock()?;
        let view = state.calcs_view(target, cell)?;
        Ok(calcs_inspect_view_from(view))
    }
}

/// Calculates `doc` with the main skill of `target` for the Calcs sections. `cell` is the cell
/// whose breakdown is open.
pub(crate) fn calcs_inspect_view(
    doc: &BuildDocument,
    game_data: &GameData,
    target: &CalcsSkillTarget,
    cell: Option<&str>,
) -> Result<CalcsInspectView, SessionError> {
    let view = pob_build::calcs_view(doc, game_data, target, cell)?;
    Ok(calcs_inspect_view_from(view))
}

fn calcs_inspect_view_from(view: CalcsView) -> CalcsInspectView {
    let out = view.output;
    CalcsInspectView {
        strings: out.strings,
        skill_choices: out.skill_choices,
        sections: view.sections,
        has_minion: view.has_minion,
        stat_cells: view.stat_cells,
        cell_breakdown: view.cell_breakdown,
    }
}

#[cfg(test)]
mod tests;
