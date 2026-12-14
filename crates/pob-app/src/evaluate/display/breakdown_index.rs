//! The Calcs cells that the breakdowns of the sidebar stats show (`Build.lua`
//! `BuildBreakdownIndex` and `GetSidebarBreakdown`).

use pob_data_gen::display::DisplayData;

/// The id of the first cell of the Calcs sections with an entry of the breakdown `key`, in the
/// order of upstream. The sidebar shows the whole breakdown of that cell for the stat.
pub(crate) fn breakdown_cell(data: &DisplayData, key: &str) -> Option<String> {
    data.calc_sections
        .iter()
        .enumerate()
        .find_map(|(section_index, section)| {
            section
                .sub_sections
                .iter()
                .enumerate()
                .find_map(|(sub_index, sub)| {
                    sub.rows.iter().enumerate().find_map(|(row_index, row)| {
                        row.cells
                            .iter()
                            .position(|cell| {
                                cell.entries
                                    .iter()
                                    .any(|entry| entry.breakdown.as_deref() == Some(key))
                            })
                            .map(|cell_index| {
                                format!("{section_index}.{sub_index}.{row_index}.{cell_index}")
                            })
                    })
                })
        })
}
