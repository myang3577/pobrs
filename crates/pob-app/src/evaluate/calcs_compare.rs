//! The rows of the Calcs comparison whose values match but whose modifiers or stat breakdowns
//! differ (`calcRowMatchesBetweenBuilds` of upstream `CompareTab.lua`).

use std::collections::{BTreeSet, HashMap};

use pob_core::breakdown::{BreakdownEntry, StatBreakdown};
use pob_core::build_xml::BuildDocument;

use super::calcs_tab::Calculation;
use super::display::{CalcSectionView, CellPart};
use super::{
    CalcsSkillTarget, available_workers, evaluate_parallel, stat_breakdown_in_mode, targeted_doc,
};
use crate::{AppError, GameBundle};

const MAX_WORKERS: usize = 8;

/// A build of the Calcs comparison and the skill that it shows.
#[derive(Debug, Clone, Copy)]
pub struct CalcsSide<'a> {
    /// The build.
    pub doc: &'a BuildDocument,
    /// The skill, the calculation mode, and the actor.
    pub target: &'a CalcsSkillTarget,
}

/// The texts of the first cell of each row that has a breakdown, by cell ID.
fn first_cells(sections: &[CalcSectionView]) -> HashMap<String, String> {
    let rows = sections
        .iter()
        .flat_map(|section| &section.sub_sections)
        .flat_map(|sub| &sub.rows);
    rows.filter(|row| row.label.is_some())
        .filter_map(|row| {
            let cell = row.cells.first()?;
            let text = cell.text.iter().map(|span| span.text.as_str()).collect();
            Some((cell.id.clone()?, text))
        })
        .collect()
}

/// The modifier rows of a part as a sorted list, to compare them as a multiset (`ModRowKey` and
/// the value).
fn mod_rows(part: &CellPart<'_>) -> Vec<(String, String, String, u64)> {
    let entries = part.mods.map_or(&[][..], |mods| mods.entries.as_slice());
    let mut rows: Vec<_> = entries.iter().map(entry_key).collect();
    rows.sort();
    rows
}

fn entry_key(entry: &BreakdownEntry) -> (String, String, String, u64) {
    (
        entry.source.clone(),
        entry.mod_name.clone(),
        format!("{:?}", entry.mod_type),
        entry.value.to_bits(),
    )
}

/// A stat breakdown with its modifiers in a stable order.
fn sorted(breakdown: Option<StatBreakdown>) -> Option<StatBreakdown> {
    breakdown.map(|mut breakdown| {
        breakdown.entries.sort_by_key(entry_key);
        breakdown
    })
}

/// The IDs of the first cells of the rows that show the same value for both builds but whose
/// modifiers or stat breakdowns differ. Other rows differ in their values already.
///
/// # Errors
///
/// Returns the errors of [`super::calcs_view`].
pub fn calcs_breakdown_differences(
    bundle: &GameBundle,
    primary: CalcsSide<'_>,
    compared: CalcsSide<'_>,
) -> Result<BTreeSet<String>, AppError> {
    let own_doc = targeted_doc(primary.doc, bundle, primary.target)?;
    let other_doc = targeted_doc(compared.doc, bundle, compared.target)?;
    let own = Calculation::run(&own_doc, bundle, primary.target)?;
    let other = Calculation::run(&other_doc, bundle, compared.target)?;
    let (own, other) = (
        own.sections(primary.target),
        other.sections(compared.target),
    );
    let display = &bundle.display;
    let own_cells = first_cells(&own.view(display));
    let other_cells = first_cells(&other.view(display));
    let mut differing = BTreeSet::new();
    let mut with_stats: Vec<(String, Vec<&'static str>)> = Vec::new();
    for (id, text) in &own_cells {
        if other_cells.get(id) != Some(text) {
            continue;
        }
        let (Some(mine), Some(theirs)) = (
            own.cell_breakdown(display, id),
            other.cell_breakdown(display, id),
        ) else {
            continue;
        };
        let same_mods = mine.parts.len() == theirs.parts.len()
            && mine
                .parts
                .iter()
                .zip(&theirs.parts)
                .all(|(a, b)| mod_rows(a) == mod_rows(b));
        if !same_mods {
            differing.insert(id.clone());
            continue;
        }
        let stats: Vec<_> = mine.parts.iter().filter_map(|part| part.stat).collect();
        if !stats.is_empty() {
            with_stats.push((id.clone(), stats));
        }
    }
    let stats: Vec<&'static str> = with_stats
        .iter()
        .flat_map(|(_, stats)| stats.iter().copied())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let breakdowns: HashMap<&str, bool> = evaluate_parallel(
        &stats,
        available_workers(MAX_WORKERS),
        || (),
        |(), stat| {
            let mine = stat_breakdown_in_mode(&own_doc, bundle, primary.target.mode, stat);
            let theirs = stat_breakdown_in_mode(&other_doc, bundle, compared.target.mode, stat);
            Some((*stat, sorted(mine.ok()?) == sorted(theirs.ok()?)))
        },
    )
    .into_iter()
    .collect();
    for (id, stats) in with_stats {
        if stats
            .iter()
            .any(|stat| breakdowns.get(stat) == Some(&false))
        {
            differing.insert(id);
        }
    }
    Ok(differing)
}
