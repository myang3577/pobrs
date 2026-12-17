//! The stat rows of the Summary view (`CompareTab:DrawSummary`): the sidebar rows of both builds,
//! grouped into upstream's spacer blocks, with the change from the active build to the compared
//! build.

use std::collections::{BTreeMap, HashSet};

use pob_app::SidebarRow;

use super::number::{grouped_number, signed_change};
use crate::BuildView;
use crate::views::{DeltaDirection, NonFiniteKind};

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
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

/// The value of a numeric row that a build does not show.
const NO_NUMERIC_VALUE: &str = "0";
/// The value of a label-only row that a build does not show.
const NO_LABEL_VALUE: &str = "-";

/// Every numeric stat of a build, with the non-finite stats as infinities and `NaN`.
fn merged_stats(build: &BuildView) -> BTreeMap<&str, f64> {
    let mut stats: BTreeMap<&str, f64> = build
        .stats
        .iter()
        .map(|(key, value)| (key.as_str(), *value))
        .collect();
    for (key, kind) in &build.non_finite_stats {
        let value = match kind {
            NonFiniteKind::Inf => f64::INFINITY,
            NonFiniteKind::NegInf => f64::NEG_INFINITY,
            NonFiniteKind::Nan => f64::NAN,
        };
        stats.insert(key.as_str(), value);
    }
    stats
}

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
/// stat that the baseline lacks counts as 0 there. A move between a finite and a non-finite value
/// has no size, so it shows as a neutral `from → to`.
fn stat_change(
    stats: &BTreeMap<&str, f64>,
    baseline: &BTreeMap<&str, f64>,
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
    let current = current?;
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

/// Upstream skips the rows of the skills of Full DPS: they do not fit two columns.
fn is_shown(row: &SidebarRow) -> bool {
    row.skill_part.is_none() && row.key != "SkillDPS"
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
    primary_stats: BTreeMap<&'a str, f64>,
    compared_stats: BTreeMap<&'a str, f64>,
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
            let text = |row: Option<&&SidebarRow>| {
                row.map_or_else(|| NO_NUMERIC_VALUE.to_owned(), |row| row.text.clone())
            };
            (
                text(own),
                text(other),
                stat_change(&self.compared_stats, &self.primary_stats, row),
            )
        };
        Some(SummaryRow {
            key: key.to_owned(),
            label: row.label.clone(),
            color: row.color.clone(),
            primary_text,
            compared_text,
            change,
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
        primary_stats: merged_stats(primary),
        compared_stats: merged_stats(compared),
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
