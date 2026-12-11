//! State of a calculated skill that decides which stats a display shows.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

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
