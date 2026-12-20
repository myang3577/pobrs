//! The Calcs cells that the breakdowns of the sidebar stats show (`Build.lua`
//! `BuildBreakdownIndex`).

use pob_data_gen::display::{CalcCell, CalcRow, CalcSubSection, DisplayData};

/// The first Calcs cell with an entry of a breakdown, and the part of its section.
pub(crate) struct BreakdownCell<'a> {
    /// Part of the section with the cell. The breakdown also shows its cells of the `modNames`
    /// of the stat.
    pub(crate) sub: &'a CalcSubSection,
    /// Row of the cell.
    pub(crate) row: &'a CalcRow,
    /// The cell.
    pub(crate) cell: &'a CalcCell,
}

/// The first cell of the Calcs sections with an entry of the breakdown `key`, in the order of
/// upstream, skipping the entries with `skip_side_bar_index`.
pub(crate) fn breakdown_cell<'a>(data: &'a DisplayData, key: &str) -> Option<BreakdownCell<'a>> {
    let subs = data
        .calc_sections
        .iter()
        .flat_map(|section| &section.sub_sections);
    subs.flat_map(|sub| {
        sub.rows
            .iter()
            .flat_map(move |row| row.cells.iter().map(move |cell| (sub, row, cell)))
    })
    .find(|(_, _, cell)| {
        cell.entries
            .iter()
            .any(|entry| !entry.skip_side_bar_index && entry.breakdown.as_deref() == Some(key))
    })
    .map(|(sub, row, cell)| BreakdownCell { sub, row, cell })
}
