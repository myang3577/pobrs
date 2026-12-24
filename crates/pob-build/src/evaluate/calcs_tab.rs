//! The Calcs tab: the sections of a calculation and the breakdowns of their cells.

use std::collections::BTreeMap;

use pob_core::breakdown::BreakdownEntry;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModQuery, ModQueryResult};
use pob_core::{CalcLists, CalcPurpose, CalcRequest};
use pob_data_gen::display::DisplayData;

use super::display::{
    BreakdownTableView, BreakdownView, CalcSectionView, CalcSections, CellBreakdown, ModTableSpec,
    calc_sections, mod_section_table,
};
use super::{CalcsSkillTarget, UnifiedCalcOutput, check_target, evaluate_request};
use crate::{BuildError, GameData};

/// A calculation for the Calcs tab.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcsView {
    /// The calculation.
    pub output: UnifiedCalcOutput,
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

/// Breakdown of a cell of the Calcs tab.
#[derive(Debug, Clone, PartialEq)]
pub struct CellBreakdownView {
    /// Name of the row or the section.
    pub label: String,
    /// Parts of the breakdown.
    pub parts: Vec<CellBreakdownPart>,
}

/// A part of the breakdown of a cell.
#[derive(Debug, Clone, PartialEq)]
pub struct CellBreakdownPart {
    /// Header.
    pub label: Option<String>,
    /// Breakdown that the calculation made.
    pub breakdown: Option<BreakdownView>,
    /// Raw modifier entries (used by Calcs comparison diffing).
    pub mods: Vec<BreakdownEntry>,
    /// Modifier table (`Value`, `Stat`, `Skill types`, `Notes`, `Source`, `Source Name`).
    pub mod_table: Option<BreakdownTableView>,
}

/// Unique modifier queries of `display` in deterministic display order.
fn unique_mod_queries(display: &DisplayData) -> Vec<&ModQuery> {
    let mut queries: Vec<_> = display.mod_queries().collect();
    let mut seen = std::collections::HashSet::new();
    queries.retain(|query| seen.insert(*query));
    queries
}

/// A calculation and the modifiers that its display lists ask for.
#[derive(Debug)]
pub(crate) struct Calculation {
    output: UnifiedCalcOutput,
    mods: Vec<ModQueryResult>,
}

impl Calculation {
    pub(crate) fn run(
        doc: &BuildDocument,
        game_data: &GameData,
        target: &CalcsSkillTarget,
    ) -> Result<Self, BuildError> {
        let queries = unique_mod_queries(&game_data.display);
        let request = CalcRequest {
            mode: target.mode,
            queries: &queries,
            queries_minion: target.show_minion,
            purpose: CalcPurpose::Calcs,
            calcs_group: target.group_index,
            lists: CalcLists {
                effects: true,
                ..CalcLists::default()
            },
            ..CalcRequest::default()
        };
        let (output, mods) = evaluate_request(doc, game_data, &request, None)?;
        Ok(Self { output, mods })
    }

    pub(super) fn sections<'a>(
        &'a self,
        display: &'a DisplayData,
        target: &CalcsSkillTarget,
    ) -> CalcSections<'a> {
        let queries = unique_mod_queries(display);
        let mods = queries.into_iter().zip(&self.mods).collect();
        calc_sections(&self.output, target.show_minion, mods)
    }

    /// Builds a [`CalcsView`] from this calculation without re-running the engine.
    pub(crate) fn view(
        &self,
        doc: &BuildDocument,
        game_data: &GameData,
        target: &CalcsSkillTarget,
        cell: Option<&str>,
    ) -> CalcsView {
        let sections = self.sections(&game_data.display, target);
        let breakdown = cell.and_then(|id| sections.cell_breakdown(&game_data.display, id));
        let cell_breakdown = breakdown.and_then(|b| cell_breakdown_view(b, doc, game_data));
        let has_minion = sections.has_minion();
        let show_minion = target.show_minion && has_minion;
        let mut views = sections.view(&game_data.display);
        let stat_cells = sections.stat_cells(&game_data.display, &views, show_minion);
        for section in &mut views {
            for sub in &mut section.sub_sections {
                if let Some(collapsed) = doc.calcs.collapsed(&section.id, &sub.id) {
                    sub.collapsed = collapsed;
                }
            }
        }
        CalcsView {
            sections: views,
            has_minion,
            stat_cells,
            cell_breakdown,
            output: self.output.clone(),
        }
    }
}

/// Calculates `doc` with the skill and the mode of `target`, and the lists of effects, as the
/// Calcs tab does (`calcsOutput`).
///
/// # Errors
///
/// Returns the errors of [`calcs_view`].
pub(crate) fn calcs_output(
    doc: &BuildDocument,
    game_data: &GameData,
    target: &CalcsSkillTarget,
) -> Result<UnifiedCalcOutput, BuildError> {
    check_target(doc, game_data, target)?;
    let request = CalcRequest {
        mode: target.mode,
        calcs_group: target.group_index,
        lists: CalcLists {
            effects: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    Ok(evaluate_request(doc, game_data, &request, None)?.0)
}

/// Calculates `doc` with the skill of `target` for the Calcs tab, without changing `doc`. `cell` is
/// the cell whose breakdown is open.
///
/// # Errors
///
/// Returns [`BuildError::InvalidInput`] when `target` selects a group, active skill, or skill part
/// that does not exist, and the errors of [`evaluate_build`](super::evaluate_build).
pub fn calcs_view(
    doc: &BuildDocument,
    game_data: &GameData,
    target: &CalcsSkillTarget,
    cell: Option<&str>,
) -> Result<CalcsView, BuildError> {
    check_target(doc, game_data, target)?;
    let calculation = Calculation::run(doc, game_data, target)?;
    Ok(calculation.view(doc, game_data, target, cell))
}

/// The breakdown that the sidebar shows for the row with the breakdown `key`
/// (`GetSidebarBreakdown`). A `Minion.` prefix names a row of the minion. `None` when the row
/// has no breakdown or it shows nothing.
///
/// # Errors
///
/// Returns the errors of [`evaluate_build`](super::evaluate_build).
pub fn sidebar_breakdown(
    doc: &BuildDocument,
    game_data: &GameData,
    key: &str,
) -> Result<Option<CellBreakdownView>, BuildError> {
    let (key, show_minion) = match key.strip_prefix("Minion.") {
        Some(key) => (key, true),
        None => (key, false),
    };
    if key.is_empty() {
        return Ok(None);
    }
    let target = CalcsSkillTarget {
        show_minion,
        ..CalcsSkillTarget::default()
    };
    let calculation = Calculation::run(doc, game_data, &target)?;
    let sections = calculation.sections(&game_data.display, &target);
    if show_minion && !sections.has_minion() {
        return Ok(None);
    }
    let breakdown = sections.sidebar_breakdown(&game_data.display, key, show_minion);
    Ok(breakdown.and_then(|b| cell_breakdown_view(b, doc, game_data)))
}

/// The parts of the breakdown of a cell. `None` when all of them are empty.
fn cell_breakdown_view(
    breakdown: CellBreakdown<'_>,
    doc: &BuildDocument,
    game_data: &GameData,
) -> Option<CellBreakdownView> {
    let parts: Vec<_> = breakdown
        .parts
        .into_iter()
        .map(|part| {
            let recorded = part.breakdown.as_deref();
            let mods = match (part.mods, recorded) {
                (Some(mods), _) => mods.entries.clone(),
                (None, Some(recorded)) => recorded.mods.clone(),
                (None, None) => Vec::new(),
            };
            let mod_table = match (part.mods, recorded) {
                (Some(mods), _) => mod_section_table(
                    &mods.entries,
                    &ModTableSpec {
                        label: part.label,
                        explicit_mod_type: part.explicit_mod_type,
                        show_stat_column: part.multi_stat,
                        source_totals: Some(&mods.source_totals),
                    },
                    doc,
                    game_data,
                ),
                (None, Some(recorded)) if !recorded.mods.is_empty() => mod_section_table(
                    &recorded.mods,
                    &ModTableSpec {
                        label: part.label,
                        explicit_mod_type: part.explicit_mod_type,
                        show_stat_column: true,
                        source_totals: None,
                    },
                    doc,
                    game_data,
                ),
                _ => None,
            };
            let shown = recorded
                .filter(|b| !b.lines.is_empty() || !b.tables.is_empty() || b.radius.is_some());
            CellBreakdownPart {
                label: part.label.map(str::to_owned),
                breakdown: shown.map(|b| BreakdownView::from_breakdown(b, doc)),
                mods,
                mod_table,
            }
        })
        .filter(|part| part.breakdown.is_some() || part.mod_table.is_some())
        .collect();
    (!parts.is_empty()).then(|| CellBreakdownView {
        label: breakdown.label.to_owned(),
        parts,
    })
}
