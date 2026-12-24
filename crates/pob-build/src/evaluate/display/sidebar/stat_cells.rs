//! The Calcs cells that explain the stats of the sidebar.

use std::collections::{BTreeMap, HashSet};

use pob_data_gen::display::{CalcCell, CalcText, DisplayData, DisplayLine, DisplayStat, TextPart};

use super::breakdown::{row_breakdown_key, stat_name};
use super::has_flags;
use crate::evaluate::display::actor::MINION_PREFIX;
use crate::evaluate::display::calcs::{CalcSectionView, CalcSections};

/// Breakdowns of sidebar stats that a skill or a game can show without a cell of their own, with
/// the output of the cell that explains them then.
const EXPLAINED_BY: [(&str, &str); 6] = [
    ("PreEffectiveCritChance", "CritChance"),
    ("HitChance", "AccuracyHitChance"),
    ("MeleeEvadeChance", "EvadeChance"),
    ("LifeLeechGain", "LifeLeechRateTotal"),
    ("ManaLeechGain", "ManaLeechRateTotal"),
    ("EnergyShieldLeechGain", "EnergyShieldLeechRateTotal"),
];

/// Whether `name` is the output `key`, or its value for one weapon of an attack.
fn is_output(name: &str, key: &str) -> bool {
    let of_hand = name
        .strip_prefix("MainHand.")
        .or_else(|| name.strip_prefix("OffHand."));
    name == key || of_hand == Some(key)
}

fn shows_output(text: Option<&CalcText>, keys: &[&str]) -> bool {
    text.is_some_and(|text| {
        text.0.iter().any(|part| match part {
            TextPart::Output { name, .. } => keys.iter().any(|key| is_output(name, key)),
            TextPart::Text(_) | TextPart::Color(_) | TextPart::Mods { .. } => false,
        })
    })
}

/// How well `cell` explains `stat` with the breakdown `keys[0]`, 0 first: its breakdown is the one
/// of the stat, it is about an output of `keys`, or it lists the modifiers of the stat.
fn rank(cell: &CalcCell, stat: &DisplayStat, keys: &[&str]) -> Option<u8> {
    let opens = |matches: &dyn Fn(&str) -> bool| {
        cell.entries.iter().any(|entry| {
            !entry.skip_side_bar_index && entry.breakdown.as_deref().is_some_and(matches)
        })
    };
    if opens(&|breakdown| keys.first() == Some(&breakdown)) {
        return Some(0);
    }
    if opens(&|breakdown| keys.iter().any(|key| is_output(breakdown, key))) {
        return Some(1);
    }
    if shows_output(cell.format.as_ref(), keys) {
        return Some(2);
    }
    let names = stat.mods.as_ref().map_or(&[][..], |query| &query.names);
    let lists_mods = cell
        .entries
        .iter()
        .filter_map(|entry| entry.mods.as_ref())
        .any(|query| {
            names
                .iter()
                .any(|name| !name.is_empty() && query.names.contains(name))
        });
    lists_mods.then_some(3)
}

/// The cells of the labeled rows with a breakdown, by their id.
fn cells_by_id(data: &DisplayData) -> impl Iterator<Item = (String, &CalcCell)> {
    let sections = data.calc_sections.iter().enumerate();
    let subs = sections.flat_map(|(section_index, section)| {
        let subs = section.sub_sections.iter().enumerate();
        subs.map(move |(index, sub)| (section_index, index, sub))
    });
    let rows = subs.flat_map(|(section, sub_index, sub)| {
        let rows = sub.rows.iter().enumerate();
        rows.filter(|(_, row)| row.label.is_some())
            .map(move |(index, row)| (section, sub_index, index, row))
    });
    rows.flat_map(|(section, sub, row_index, row)| {
        let cells = row.cells.iter().enumerate();
        cells
            .filter(|(_, cell)| !cell.entries.is_empty())
            .map(move |(index, cell)| (format!("{section}.{sub}.{row_index}.{index}"), cell))
    })
}

/// The id of the cell of `cells` that explains `stat` with the breakdown `key` best.
fn cell_of_stat<'a>(
    cells: &'a [(String, &CalcCell)],
    stat: &DisplayStat,
    key: &str,
) -> Option<&'a str> {
    let name = stat_name(stat);
    let explained_by = EXPLAINED_BY.iter().find(|(stat, _)| *stat == key);
    let mut keys = vec![key, name.as_str()];
    keys.extend(explained_by.map(|(_, output)| *output));
    let ranked = cells
        .iter()
        .filter_map(|(id, cell)| Some((rank(cell, stat, &keys)?, id.as_str())));
    // Of the cells with the same rank, the first one in the order of the sections.
    ranked.min_by_key(|(rank, _)| *rank).map(|(_, id)| id)
}

fn stats(lines: &[DisplayLine]) -> impl Iterator<Item = &DisplayStat> {
    lines.iter().filter_map(|line| match line {
        DisplayLine::Stat(stat) => Some(&**stat),
        _ => None,
    })
}

impl CalcSections<'_> {
    /// The id of the cell of `sections` that explains each sidebar stat of the shown actor, by
    /// the breakdown key of the row of the stat.
    pub(crate) fn stat_cells(
        &self,
        data: &DisplayData,
        sections: &[CalcSectionView],
        show_minion: bool,
    ) -> BTreeMap<String, String> {
        let shown: HashSet<&str> = sections
            .iter()
            .flat_map(|section| &section.sub_sections)
            .flat_map(|sub| &sub.rows)
            .flat_map(|row| &row.cells)
            .filter_map(|cell| cell.id.as_deref())
            .collect();
        let shown: Vec<_> = cells_by_id(data)
            .filter(|(id, _)| shown.contains(id.as_str()))
            .collect();
        let lines = if show_minion {
            &data.minion_sidebar
        } else {
            &data.sidebar
        };
        let mut cells = BTreeMap::new();
        for stat in stats(lines).filter(|stat| has_flags(stat, &self.actor)) {
            let Some(key) = row_breakdown_key(stat, &self.actor) else {
                continue;
            };
            let id = if show_minion {
                format!("{MINION_PREFIX}{key}")
            } else {
                key.clone()
            };
            if cells.contains_key(&id) {
                continue;
            }
            if let Some(cell) = cell_of_stat(&shown, stat, &key) {
                cells.insert(id, cell.to_owned());
            }
        }
        cells
    }
}

#[cfg(test)]
#[path = "stat_cells_tests.rs"]
mod tests;
