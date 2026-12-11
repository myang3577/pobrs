//! Calculation output.

use std::collections::BTreeMap;

use pob_core::skill_choices::SkillChoices;
use pob_core::{FullDpsSkillRow, MINION_STAT_PREFIX};

/// Output of one calculation, keyed like upstream `mainOutput`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Poe1CalcOutput {
    /// Numeric stats such as `Life` and `FireResist`.
    pub stats: BTreeMap<String, f64>,
    /// Boolean stats such as `ChaosInoculation`.
    pub flags: BTreeMap<String, bool>,
    /// Text stats.
    pub text: BTreeMap<String, String>,
    /// Contributions from skills included in Full DPS.
    pub full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the main skill, when a gem grants it.
    pub skill_choices: Option<SkillChoices>,
}

impl Poe1CalcOutput {
    /// Returns a numeric stat, or `0.0` when it is not set.
    #[must_use]
    pub fn stat(&self, name: &str) -> f64 {
        self.stats.get(name).copied().unwrap_or(0.0)
    }

    /// Sets a numeric stat. A non-finite value removes the stat, because `NaN` and infinity
    /// become JSON `null` at the IPC boundary.
    pub fn set(&mut self, name: &str, value: f64) {
        if value.is_finite() {
            self.stats.insert(name.to_owned(), value);
        } else {
            self.stats.remove(name);
        }
    }

    /// Adds the stats of the minion of the main skill, with the prefix of minion stats.
    pub(super) fn add_minion(&mut self, minion: &Self) {
        let key = |name: &String| format!("{MINION_STAT_PREFIX}{name}");
        let stats = minion.stats.iter();
        self.stats
            .extend(stats.map(|(name, value)| (key(name), *value)));
        let flags = minion.flags.iter();
        self.flags
            .extend(flags.map(|(name, value)| (key(name), *value)));
        let text = minion.text.iter();
        self.text
            .extend(text.map(|(name, value)| (key(name), value.clone())));
    }

    /// Sets a boolean stat.
    pub fn set_flag(&mut self, name: &str, value: bool) {
        self.flags.insert(name.to_owned(), value);
    }
}
