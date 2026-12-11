//! Stats of a calculation, and the state of its skill that decides which stats show.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Sets a stat that can be infinite. A value that is not a number removes the stat.
pub fn set_unbounded_stat(stats: &mut BTreeMap<String, f64>, name: &str, value: f64) {
    if value.is_nan() {
        stats.remove(name);
    } else {
        stats.insert(name.to_owned(), value);
    }
}

/// Skill flags and skill data of the skill that an actor uses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillState {
    /// Skill flags that are set (upstream `skillFlags`), such as `attack` or `showAverage`.
    pub flags: BTreeSet<String>,
    /// Names of the skill data that is set (upstream `skillData`).
    pub data: BTreeSet<String>,
}

impl SkillState {
    /// Sets or clears a skill flag.
    pub fn set_flag(&mut self, name: &str, value: bool) {
        if value {
            self.flags.insert(name.to_owned());
        } else {
            self.flags.remove(name);
        }
    }

    /// Returns whether a skill flag is set.
    #[must_use]
    pub fn has_flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }
}
