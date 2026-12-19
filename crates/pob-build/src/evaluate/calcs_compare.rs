//! The rows of the Calcs comparison whose values match but whose modifiers or breakdown lines
//! differ (`calcRowMatchesBetweenBuilds` of upstream `CompareTab.lua`).

use std::collections::{BTreeSet, HashMap};

use pob_core::breakdown::BreakdownEntry;
use pob_core::build_xml::BuildDocument;

use super::calcs_tab::Calculation;
use super::display::{CalcSectionView, CellPart};
use super::{CalcsSkillTarget, check_target};
use crate::{BuildError, GameData};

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

/// The source, name, type, and value of a modifier row.
type ModRowKey = (String, String, String, u64);

fn entry_key(entry: &BreakdownEntry) -> ModRowKey {
    (
        entry.source.clone(),
        entry.mod_name.clone(),
        format!("{:?}", entry.mod_type),
        entry.value.to_bits(),
    )
}

/// What upstream compares of a part: its modifier rows as a multiset (`ModRowKey` and the value),
/// and its breakdown lines in order (`GetBreakdownLines`).
fn part_key(part: &CellPart<'_>) -> (Vec<ModRowKey>, Vec<String>) {
    let entries = part.mods.map_or(&[][..], |mods| mods.entries.as_slice());
    let mut rows: Vec<_> = entries.iter().map(entry_key).collect();
    rows.sort();
    let lines = part
        .breakdown
        .as_deref()
        .map_or_else(Vec::new, |breakdown| breakdown.lines.clone());
    (rows, lines)
}

/// The IDs of the first cells of the rows that show the same value for both builds but whose
/// modifiers or breakdown lines differ. Other rows differ in their values already.
///
/// # Errors
///
/// Returns the errors of [`super::calcs_view`].
pub fn calcs_breakdown_differences(
    game_data: &GameData,
    primary: CalcsSide<'_>,
    compared: CalcsSide<'_>,
) -> Result<BTreeSet<String>, BuildError> {
    check_target(primary.doc, game_data, primary.target)?;
    check_target(compared.doc, game_data, compared.target)?;
    let own = Calculation::run(primary.doc, game_data, primary.target)?;
    let other = Calculation::run(compared.doc, game_data, compared.target)?;
    let display = &game_data.display;
    let (own, other) = (
        own.sections(display, primary.target),
        other.sections(display, compared.target),
    );
    let other_cells = first_cells(&other.view(display));
    let differing = first_cells(&own.view(display))
        .into_iter()
        .filter(|(id, text)| other_cells.get(id) == Some(text))
        .filter(|(id, _)| {
            let (Some(mine), Some(theirs)) = (
                own.cell_breakdown(display, id),
                other.cell_breakdown(display, id),
            ) else {
                return false;
            };
            let keys = |parts: &[CellPart<'_>]| parts.iter().map(part_key).collect::<Vec<_>>();
            keys(&mine.parts) != keys(&theirs.parts)
        })
        .map(|(id, _)| id)
        .collect();
    Ok(differing)
}
