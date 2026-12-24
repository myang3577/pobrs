//! The stat rows of the Summary view (`CompareTab:DrawSummary`): the sidebar rows of both builds,
//! grouped into upstream's spacer blocks, with the change from the active build to the compared
//! build.

use std::collections::{BTreeMap, HashSet};

use pob_build::SidebarRow;

use super::number::{grouped_number, signed_change};
use crate::BuildView;
use crate::views::DeltaDirection;

/// A signed change of a stat, for example `+124 (+4.2%)`, or a `from → to` move between a finite
/// and a non-finite value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatChange {
    /// The text of the change.
    pub text: String,
    /// Whether the change is an improvement. A move without a size is neutral.
    pub direction: DeltaDirection,
}

/// A stat row of the Summary view.
#[derive(Debug, Clone, PartialEq)]
pub struct SummaryRow {
    /// Output name of the stat.
    pub key: String,
    /// Label of the stat.
    pub label: String,
    /// Upstream color name of the label.
    pub color: Option<String>,
    /// Value in the active build.
    pub primary_text: String,
    /// Value in the compared build.
    pub compared_text: String,
    /// The change from the active build. `None` when the stat is the same or label-only.
    pub change: Option<StatChange>,
    /// How large the change is, to order the changes of different stats: percent of the value
    /// before. A stat that is a percentage has its change in points when that is smaller, so that a
    /// change from 1% to 2% is small.
    pub change_size: f64,
    /// Whether the stat is 0 in one of the builds. Its change size then does not show if it moved
    /// together with another stat.
    pub is_zero_in_one: bool,
    /// Whether the change has no real size: the stat is 0 in the active build and is not a
    /// percentage. `change_size` is then a fixed value.
    pub is_from_zero: bool,
}

/// The size of a change from 0, which has no percentage.
const SIZE_FROM_ZERO: f64 = 100.;

fn change_size(before: f64, after: f64, is_percentage: bool) -> f64 {
    let difference = (after - before).abs();
    if !difference.is_finite() {
        return 0.;
    }
    let percent = if before.abs() < f64::EPSILON {
        SIZE_FROM_ZERO
    } else {
        difference / before.abs() * 100.
    };
    if is_percentage {
        percent.min(difference)
    } else {
        percent
    }
}

/// The value of a label-only row that a build does not show.
const NO_LABEL_VALUE: &str = "-";

/// The text of a non-finite value.
fn non_finite_text(value: f64) -> &'static str {
    if value == f64::INFINITY {
        "inf"
    } else if value == f64::NEG_INFINITY {
        "-inf"
    } else {
        "nan"
    }
}

fn transition(from: &str, to: &str) -> StatChange {
    StatChange {
        text: format!("{from} → {to}"),
        direction: DeltaDirection::Neutral,
    }
}

/// Whether two non-finite values are the same (`NaN` equals `NaN`).
fn same_non_finite(left: f64, right: f64) -> bool {
    non_finite_text(left) == non_finite_text(right)
}

/// The change of the stat of `row` from `baseline` to `stats`, or `None` when nothing shows. A
/// stat that one of them lacks counts as 0 there. A move between a finite and a non-finite value
/// has no size, so it shows as a neutral `from → to`.
fn stat_change(
    stats: &BTreeMap<String, f64>,
    baseline: &BTreeMap<String, f64>,
    row: &SidebarRow,
) -> Option<StatChange> {
    let current = stats.get(row.key.as_str()).copied();
    let previous = baseline.get(row.key.as_str()).copied();
    if let Some(previous) = previous.filter(|value| !value.is_finite()) {
        let current = current?;
        if current.is_finite() {
            return Some(transition(
                non_finite_text(previous),
                &grouped_number(current, 2),
            ));
        }
        return (!same_non_finite(current, previous))
            .then(|| transition(non_finite_text(previous), non_finite_text(current)));
    }
    let current = current.or(previous.and(Some(0.)))?;
    if !current.is_finite() {
        return previous
            .map(|previous| transition(&grouped_number(previous, 2), non_finite_text(current)));
    }
    let previous = previous.unwrap_or(0.0);
    let mut change = signed_change(current * row.scale, previous * row.scale)?;
    if row.lower_is_better {
        change.direction = match change.direction {
            DeltaDirection::Positive => DeltaDirection::Negative,
            DeltaDirection::Negative | DeltaDirection::Neutral => DeltaDirection::Positive,
        };
    }
    Some(change)
}

/// The value of the stat of `row` in `stats` of a build whose stats list does not show the row,
/// for example because another stat of the list includes it.
fn hidden_text(row: &SidebarRow, stats: &BTreeMap<String, f64>) -> String {
    let value = stats.get(&row.key).copied().unwrap_or_default();
    if !value.is_finite() {
        return non_finite_text(value).to_owned();
    }
    let number = grouped_number(value * row.scale, 2);
    if row.text.ends_with('%') {
        format!("{number}%")
    } else {
        number
    }
}

/// Upstream skips the rows of the skills of Full DPS: they do not fit two columns.
fn is_shown(row: &SidebarRow) -> bool {
    row.skill_part.is_none() && !row.key.starts_with("SkillDPS:")
}

/// The non-empty stat blocks of the minion when either main skill has a minion, else the player.
fn blocks_of(build: &BuildView, minion: bool) -> Vec<Vec<&SidebarRow>> {
    let blocks = if minion {
        build.sidebar.minion.as_deref().unwrap_or_default()
    } else {
        build.sidebar.player.as_slice()
    };
    blocks
        .iter()
        .map(|block| block.iter().filter(|row| is_shown(row)).collect::<Vec<_>>())
        .filter(|block| !block.is_empty())
        .collect()
}

/// The rows and the stats of both builds.
struct Context<'a> {
    own: BTreeMap<&'a str, &'a SidebarRow>,
    other: BTreeMap<&'a str, &'a SidebarRow>,
    primary_stats: &'a BTreeMap<String, f64>,
    compared_stats: &'a BTreeMap<String, f64>,
}

impl Context<'_> {
    /// Whether `row` is label-only (upstream `labelStat`, such as `Chaos Resistance: Immune`): it
    /// has a note and a key that is not a stat of either build.
    fn is_label_only(&self, row: &SidebarRow) -> bool {
        row.note.is_some()
            && !self.primary_stats.contains_key(row.key.as_str())
            && !self.compared_stats.contains_key(row.key.as_str())
    }

    fn row(&self, key: &str) -> Option<SummaryRow> {
        let row = self.own.get(key).or_else(|| self.other.get(key))?;
        let own = self.own.get(key);
        let other = self.other.get(key);
        let (primary_text, compared_text, change) = if self.is_label_only(row) {
            let text = |row: Option<&&SidebarRow>| {
                row.and_then(|row| row.note.clone())
                    .unwrap_or_else(|| NO_LABEL_VALUE.to_owned())
            };
            (text(own), text(other), None)
        } else {
            let text = |shown: Option<&&SidebarRow>, stats: &BTreeMap<String, f64>| {
                shown.map_or_else(|| hidden_text(row, stats), |shown| shown.text.clone())
            };
            (
                text(own, self.primary_stats),
                text(other, self.compared_stats),
                stat_change(self.compared_stats, self.primary_stats, row),
            )
        };
        let value =
            |stats: &BTreeMap<String, f64>| stats.get(key).copied().unwrap_or_default() * row.scale;
        let (before, after) = (value(self.primary_stats), value(self.compared_stats));
        let is_zero = |value: f64| value.abs() < f64::EPSILON;
        let is_percentage = row.text.ends_with('%');
        let size = if change.is_some() {
            change_size(before, after, is_percentage)
        } else {
            0.
        };
        Some(SummaryRow {
            key: key.to_owned(),
            label: row.label.clone(),
            color: row.color.clone(),
            primary_text,
            compared_text,
            change,
            change_size: size,
            is_zero_in_one: is_zero(before) != is_zero(after),
            is_from_zero: is_zero(before) && !is_zero(after) && !is_percentage,
        })
    }
}

/// The first row of each key of `blocks`.
fn rows_by_key<'a>(blocks: &[Vec<&'a SidebarRow>]) -> BTreeMap<&'a str, &'a SidebarRow> {
    let mut rows = BTreeMap::new();
    for row in blocks.iter().flatten() {
        rows.entry(row.key.as_str()).or_insert(*row);
    }
    rows
}

/// The stat blocks of both builds with upstream's spacer gaps between the blocks: the blocks of
/// the active build first, then the blocks of the compared build with rows that the active build
/// lacks. Each stat shows once.
#[must_use]
pub fn summary_blocks(primary: &BuildView, compared: &BuildView) -> Vec<Vec<SummaryRow>> {
    let has_minion =
        |build: &BuildView| build.sidebar.minion.as_ref().is_some_and(|m| !m.is_empty());
    let minion = has_minion(primary) || has_minion(compared);
    let own_blocks = blocks_of(primary, minion);
    let other_blocks = blocks_of(compared, minion);
    let context = Context {
        own: rows_by_key(&own_blocks),
        other: rows_by_key(&other_blocks),
        primary_stats: &primary.stats,
        compared_stats: &compared.stats,
    };
    let mut seen = HashSet::new();
    own_blocks
        .iter()
        .chain(&other_blocks)
        .map(|block| {
            block
                .iter()
                .filter(|row| seen.insert(row.key.as_str()))
                .filter_map(|row| context.row(&row.key))
                .collect::<Vec<_>>()
        })
        .filter(|rows| !rows.is_empty())
        .collect()
}

#[cfg(test)]
mod tests;
