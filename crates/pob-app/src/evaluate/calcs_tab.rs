//! The Calcs tab: the sections of a calculation and the breakdowns of their cells.

use pob_core::breakdown::{BreakdownEntry, StatBreakdown};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModQuery, ModQueryResult};
use pob_core::{CalcLists, CalcMode, CalcRequest};
use serde::Serialize;

use super::display::{CalcSectionView, CalcSections, CellBreakdown, calc_sections};
use super::{
    CalcsSkillTarget, UnifiedCalcOutput, evaluate_request, stat_breakdown_in_mode, targeted_doc,
};
use crate::{AppError, GameBundle};

/// A calculation for the Calcs tab.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcsView {
    /// The calculation.
    pub output: UnifiedCalcOutput,
    /// Sections of the actor that the tab shows.
    pub sections: Vec<CalcSectionView>,
    /// Whether the skill has a minion to show.
    pub has_minion: bool,
    /// Breakdown of the open cell.
    pub cell_breakdown: Option<CellBreakdownView>,
}

/// Breakdown of a cell of the Calcs tab.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CellBreakdownView {
    /// Name of the row or the section.
    pub label: String,
    /// Parts of the breakdown.
    pub parts: Vec<CellBreakdownPart>,
}

/// A part of the breakdown of a cell.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CellBreakdownPart {
    /// Header.
    pub label: Option<String>,
    /// Breakdown of a stat.
    pub stat: Option<StatBreakdown>,
    /// Modifiers.
    pub mods: Vec<BreakdownEntry>,
}

/// A calculation and the modifiers that its display lists ask for.
struct Calculation<'a> {
    output: UnifiedCalcOutput,
    queries: Vec<&'a ModQuery>,
    mods: Vec<ModQueryResult>,
}

impl<'a> Calculation<'a> {
    fn run(
        doc: &BuildDocument,
        bundle: &'a GameBundle,
        target: &CalcsSkillTarget,
    ) -> Result<Self, AppError> {
        let mut queries: Vec<_> = bundle.display.mod_queries().collect();
        let mut seen = std::collections::HashSet::new();
        queries.retain(|query| seen.insert(*query));
        let request = CalcRequest {
            mode: target.mode,
            queries: &queries,
            queries_minion: target.show_minion,
            lists: CalcLists {
                effects: true,
                ..CalcLists::default()
            },
            ..CalcRequest::default()
        };
        let (output, mods) = evaluate_request(doc, bundle, &request)?;
        Ok(Self {
            output,
            queries,
            mods,
        })
    }

    fn sections(&self, target: &CalcsSkillTarget) -> CalcSections<'_> {
        let mods = self.queries.iter().copied().zip(&self.mods).collect();
        calc_sections(&self.output, target.show_minion, mods)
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
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<UnifiedCalcOutput, AppError> {
    let doc = targeted_doc(doc, bundle, target)?;
    let request = CalcRequest {
        mode: target.mode,
        lists: CalcLists {
            effects: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    Ok(evaluate_request(&doc, bundle, &request)?.0)
}

/// Calculates `doc` with the skill of `target` for the Calcs tab, without changing `doc`. `cell` is
/// the cell whose breakdown is open.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] when `target` selects a group, active skill, or skill part
/// that does not exist, and the errors of [`evaluate_build`](super::evaluate_build).
pub fn calcs_view(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
    cell: Option<&str>,
) -> Result<CalcsView, AppError> {
    let doc = targeted_doc(doc, bundle, target)?;
    let calculation = Calculation::run(&doc, bundle, target)?;
    let sections = calculation.sections(target);
    let breakdown = cell.and_then(|id| sections.cell_breakdown(&bundle.display, id));
    let cell_breakdown = breakdown
        .map(|breakdown| cell_breakdown_view(&doc, bundle, target.mode, breakdown))
        .transpose()?
        .flatten();
    let (has_minion, mut sections) = (sections.has_minion(), sections.view(&bundle.display));
    for section in &mut sections {
        for sub in &mut section.sub_sections {
            if let Some(collapsed) = doc.calcs.collapsed(&section.id, &sub.id) {
                sub.collapsed = collapsed;
            }
        }
    }
    Ok(CalcsView {
        sections,
        has_minion,
        cell_breakdown,
        output: calculation.output,
    })
}

/// The parts of the breakdown of a cell. `None` when all of them are empty.
fn cell_breakdown_view(
    doc: &BuildDocument,
    bundle: &GameBundle,
    mode: CalcMode,
    breakdown: CellBreakdown<'_>,
) -> Result<Option<CellBreakdownView>, AppError> {
    let mut parts = Vec::new();
    for part in breakdown.parts {
        let stat = match part.stat {
            Some(stat) => stat_breakdown_in_mode(doc, bundle, mode, stat)?,
            None => None,
        };
        let entries = part.mods.map(|mods| mods.entries.clone());
        parts.push(CellBreakdownPart {
            label: part.label.map(str::to_owned),
            stat,
            mods: entries.unwrap_or_default(),
        });
    }
    parts.retain(|part| part.stat.is_some() || !part.mods.is_empty());
    Ok((!parts.is_empty()).then(|| CellBreakdownView {
        label: breakdown.label.to_owned(),
        parts,
    }))
}
