//! The breakdowns of the sidebar stats (`Build.lua` `GetStatBreakdownKey`, `SetDisplayStat`, and
//! `GetSidebarBreakdown`).

use std::borrow::Cow;
use std::collections::HashSet;

use pob_data_gen::display::{
    CalcEntry, CalcRow, DisplayCondition, DisplayData, DisplayLine, DisplayStat,
};

use super::breakdown_index::{BreakdownCell, breakdown_cell};
use super::has_flags;
use crate::evaluate::display::actor::Actor;
use crate::evaluate::display::calcs::{CalcSections, CellBreakdown, CellPart};

/// The output name of a stat.
pub(super) fn stat_name(stat: &DisplayStat) -> String {
    match &stat.child_stat {
        Some(child) => format!("{}.{child}", stat.stat),
        None => stat.stat.clone(),
    }
}

/// The breakdown key of the row of a stat, without the prefix of the actor: the key of upstream,
/// or the output name when only the modifiers of `modNames` show. Upstream shows these
/// modifiers on hover without a key.
pub(super) fn row_breakdown_key(stat: &DisplayStat, actor: &Actor<'_>) -> Option<String> {
    let lists_mods = stat
        .mods
        .as_ref()
        .is_some_and(|query| query.names.iter().any(|name| !name.is_empty()));
    upstream_key(stat, actor).or_else(|| lists_mods.then(|| stat_name(stat)))
}

/// The breakdown key of upstream for a stat (`GetStatBreakdownKey`). `None` for an empty key.
fn upstream_key(stat: &DisplayStat, actor: &Actor<'_>) -> Option<String> {
    let key = match &stat.breakdown {
        Some(key) => key.clone(),
        None => Some(stat_name(stat)).filter(|name| actor.has_breakdown(name))?,
    };
    // Modifier-only breakdowns do not need a calculated breakdown.
    let shows = stat.mods.is_some() || actor.breakdown(&key).is_some();
    (shows && !key.is_empty()).then_some(key)
}

/// A part that the breakdown of a sidebar stat shows (an entry of `displayData`).
struct SidebarPart<'a> {
    entry: &'a CalcEntry,
    label: Option<&'a str>,
    /// Row whose condition the part has too: a cell of a modifier name copies its row.
    row: Option<&'a CalcRow>,
}

impl<'a> CalcSections<'a> {
    /// The breakdown that the sidebar shows for the row with the breakdown key `key` of the shown
    /// actor: the whole Calcs cell of the breakdown of upstream with the cells of the `modNames`
    /// of the stat, or the calculated breakdown and the modifiers of `modNames` without a cell.
    /// `None` when nothing shows.
    pub(crate) fn sidebar_breakdown(
        &self,
        data: &'a DisplayData,
        key: &'a str,
        show_minion: bool,
    ) -> Option<CellBreakdown<'a>> {
        let stat = self.sidebar_stat(data, key, show_minion);
        let upstream = match stat {
            Some(stat) => upstream_key(stat, &self.actor),
            None => Some(key.to_owned()),
        };
        let indexed = upstream
            .as_deref()
            .and_then(|key| breakdown_cell(data, key));
        let (label, parts) = match indexed {
            Some(indexed) => (
                indexed.row.label.as_deref().unwrap_or(&indexed.sub.label),
                self.indexed_parts(&indexed, stat, upstream.as_deref()),
            ),
            None => (
                stat.map_or(key, |stat| stat.label.as_str()),
                self.unindexed_parts(stat, upstream.as_deref()),
            ),
        };
        (!parts.is_empty()).then_some(CellBreakdown { label, parts })
    }

    /// The first stat of the sidebar of the actor whose row has the breakdown key `key`.
    fn sidebar_stat(
        &self,
        data: &'a DisplayData,
        key: &str,
        show_minion: bool,
    ) -> Option<&'a DisplayStat> {
        let lines = if show_minion {
            &data.minion_sidebar
        } else {
            &data.sidebar
        };
        lines.iter().find_map(|line| match line {
            DisplayLine::Stat(stat)
                if has_flags(stat, &self.actor)
                    && row_breakdown_key(stat, &self.actor).as_deref() == Some(key) =>
            {
                Some(&**stat)
            }
            _ => None,
        })
    }

    /// The parts of the cell of the breakdown and of the cells of the `modNames` of `stat` in the
    /// same part of the section, without the ignored and the repeated labels.
    fn indexed_parts(
        &self,
        indexed: &BreakdownCell<'a>,
        stat: Option<&'a DisplayStat>,
        key: Option<&str>,
    ) -> Vec<CellPart<'a>> {
        let cell = indexed.cell.entries.iter().map(|entry| SidebarPart {
            entry,
            label: entry.label.as_deref(),
            row: None,
        });
        let names = stat
            .and_then(|stat| stat.mods.as_ref())
            .map_or(&[][..], |query| &query.names);
        let mod_cells = names.iter().flat_map(|name| {
            indexed.sub.rows.iter().flat_map(move |row| {
                row.cells
                    .iter()
                    .flat_map(|cell| &cell.entries)
                    .filter(move |entry| {
                        entry
                            .mods
                            .as_ref()
                            .is_some_and(|query| query.names.contains(name))
                    })
                    .map(move |entry| SidebarPart {
                        entry,
                        label: entry.label.as_deref().or(row.label.as_deref()),
                        row: Some(row),
                    })
            })
        });
        let ignored = stat.map_or(&[][..], |stat| &stat.ignored_sections);
        let mut seen = HashSet::new();
        // The last part of a label stays.
        let mut shown: Vec<_> = cell
            .chain(mod_cells)
            .rev()
            .filter(|part| {
                part.label.is_none_or(|label| {
                    seen.insert(label) && !ignored.iter().any(|ignored| ignored == label)
                })
            })
            .collect();
        shown.reverse();
        if shown.is_empty() {
            return self.unindexed_parts(None, key);
        }
        shown
            .into_iter()
            .filter(|part| match part.row {
                Some(row) => self.meets(&overridden(&row.condition, &part.entry.condition)),
                None => self.meets(&part.entry.condition),
            })
            .map(|part| CellPart {
                label: part.label,
                ..self.part(part.entry)
            })
            .filter(|part| part.breakdown.is_some() || part.mods.is_some())
            .collect()
    }

    /// The calculated breakdown of `key` and the modifiers of the `modNames` of `stat`, when no
    /// Calcs cell has the breakdown.
    fn unindexed_parts(
        &self,
        stat: Option<&'a DisplayStat>,
        key: Option<&str>,
    ) -> Vec<CellPart<'a>> {
        let breakdown = key
            .and_then(|key| self.actor.breakdown(key))
            .map(|breakdown| CellPart {
                label: None,
                breakdown: Some(Cow::Borrowed(breakdown)),
                mods: None,
                explicit_mod_type: None,
                multi_stat: true,
            });
        let mods = stat
            .and_then(|stat| stat.mods.as_ref())
            .and_then(|query| self.mods.get(query).copied())
            .filter(|result| !result.entries.is_empty())
            .map(|mods| CellPart {
                label: None,
                breakdown: None,
                mods: Some(mods),
                explicit_mod_type: None,
                multi_stat: true,
            });
        breakdown.into_iter().chain(mods).collect()
    }
}

/// The condition of a row with the fields that `entry` sets in place of those of the row: a
/// modifier cell of a sidebar breakdown copies its row and then the fields of the cell.
fn overridden(row: &DisplayCondition, entry: &DisplayCondition) -> DisplayCondition {
    let field =
        |entry: &Option<String>, row: &Option<String>| entry.clone().or_else(|| row.clone());
    let list =
        |entry: &Vec<String>, row: &Vec<String>| if entry.is_empty() { row } else { entry }.clone();
    DisplayCondition {
        flag: field(&entry.flag, &row.flag),
        flag_list: list(&entry.flag_list, &row.flag_list),
        player_flag: field(&entry.player_flag, &row.player_flag),
        not_flag: field(&entry.not_flag, &row.not_flag),
        not_flag_list: list(&entry.not_flag_list, &row.not_flag_list),
        skill_data: field(&entry.skill_data, &row.skill_data),
        not_skill_data: field(&entry.not_skill_data, &row.not_skill_data),
        have_output: field(&entry.have_output, &row.have_output),
    }
}
