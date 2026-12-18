//! View models of the Preview tab: a read-only summary of the active build with its title, game,
//! tree version, key stats, gear, gems, passive tree, and notes.

mod gear;
mod gems;
mod header;
mod notes;
mod offence;
mod passives;
mod stats;

#[cfg(test)]
mod gear_tests;
#[cfg(test)]
mod gems_tests;
#[cfg(test)]
mod passives_tests;
#[cfg(test)]
mod tests;

pub use gear::{PreviewGearEntry, preview_gear};
pub use gems::{PreviewGem, PreviewGemGroup, preview_gem_groups};
pub use header::{PreviewHeader, preview_header};
pub use notes::{PreviewNotes, preview_notes};
pub use passives::{PreviewPassive, PreviewPassives, has_allocated_tree, preview_passives};
pub use stats::preview_stat_groups;

use std::collections::BTreeMap;

use super::compare::grouped_number;

/// A part of the value of a stat, such as one resistance of the Resistances stat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewStatPart {
    /// What the part is. The tooltip of the part shows it.
    pub label: Option<&'static str>,
    /// The formatted value.
    pub text: String,
    /// Upstream color name of the value.
    pub tone: Option<&'static str>,
}

/// A stat of the summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewStat {
    /// Output name of the stat, such as `Life` or `Minion.CombinedDPS`.
    pub key: &'static str,
    /// Short label.
    pub label: &'static str,
    /// The value, in one or more parts.
    pub parts: Vec<PreviewStatPart>,
    /// The long name of the stat, which its tooltip shows.
    pub title: Option<String>,
    /// Upstream color name of the value.
    pub tone: Option<&'static str>,
}

impl PreviewStat {
    fn single(key: &'static str, label: &'static str, text: String) -> Self {
        Self {
            key,
            label,
            parts: vec![PreviewStatPart {
                label: None,
                text,
                tone: None,
            }],
            title: None,
            tone: None,
        }
    }

    fn titled(mut self, title: Option<String>) -> Self {
        self.title = title;
        self
    }

    const fn toned(mut self, tone: Option<&'static str>) -> Self {
        self.tone = tone;
        self
    }
}

/// A row of the summary: Core, Defence, Offence, or Choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewStatGroup {
    /// Name of the group.
    pub label: &'static str,
    /// The stats of the group. Never empty.
    pub stats: Vec<PreviewStat>,
}

type Stats = BTreeMap<String, f64>;

fn read_finite(stats: &Stats, key: &str) -> Option<f64> {
    stats.get(key).copied().filter(|value| value.is_finite())
}

fn read_first_finite(stats: &Stats, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|key| read_finite(stats, key))
}

fn format_int(value: f64) -> String {
    grouped_number(value.round(), 0)
}

fn format_percent(value: f64) -> String {
    format!("{}%", grouped_number(value, 2))
}
