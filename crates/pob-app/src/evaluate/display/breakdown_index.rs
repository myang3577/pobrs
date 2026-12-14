//! The Calcs cells that the breakdowns of the sidebar stats show (`Build.lua`
//! `BuildBreakdownIndex` and `GetSidebarBreakdown`).

use pob_data_gen::display::{DisplayData, DisplayLine};

/// The id of the first cell of the Calcs sections with an entry of the breakdown `key`, in the
/// order of upstream, skipping `gear_only` entries (`skipSideBarIndex`). The sidebar shows the
/// whole breakdown of that cell for the stat.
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
                                cell.entries.iter().any(|entry| {
                                    !entry.gear_only && entry.breakdown.as_deref() == Some(key)
                                })
                            })
                            .map(|cell_index| {
                                format!("{section_index}.{sub_index}.{row_index}.{cell_index}")
                            })
                    })
                })
        })
}

/// The sidebar label of a stat whose breakdown is `key`, for direct breakdowns without a Calcs
/// cell.
pub(crate) fn sidebar_breakdown_label<'a>(
    data: &'a DisplayData,
    minion: bool,
    key: &str,
) -> Option<&'a str> {
    let lines = if minion {
        &data.minion_sidebar
    } else {
        &data.sidebar
    };
    lines.iter().find_map(|line| {
        let DisplayLine::Stat(stat) = line else {
            return None;
        };
        let matches = stat.breakdown.as_deref() == Some(key)
            || (stat.breakdown.is_none()
                && stat.child_stat.as_deref().map_or_else(
                    || stat.stat == key,
                    |child| {
                        key.strip_prefix(&stat.stat)
                            .and_then(|rest| rest.strip_prefix('.'))
                            == Some(child)
                    },
                ));
        matches.then_some(stat.label.as_str())
    })
}
