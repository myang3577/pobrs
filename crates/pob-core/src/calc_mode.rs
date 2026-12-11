//! Effects that a calculation includes (upstream `buffMode`).

use serde::{Deserialize, Serialize};

use crate::mod_db::StoreState;

/// Effects that a calculation includes. Each mode adds to the mode before it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CalcMode {
    /// The gear and the passive tree.
    Unbuffed,
    /// Adds the buffs of the skills.
    Buffed,
    /// Adds the effects of combat, for example charges and flasks.
    Combat,
    /// Adds the effects on the enemy and of the enemy.
    #[default]
    Effective,
}

impl CalcMode {
    /// Whether the buffs of the skills apply (`env.mode_buffs`).
    #[must_use]
    pub const fn buffs(self) -> bool {
        !matches!(self, Self::Unbuffed)
    }

    /// Whether the effects of combat apply (`env.mode_combat`).
    #[must_use]
    pub const fn combat(self) -> bool {
        matches!(self, Self::Combat | Self::Effective)
    }

    /// Whether the effects on the enemy and of the enemy apply (`env.mode_effective`).
    #[must_use]
    pub const fn effective(self) -> bool {
        matches!(self, Self::Effective)
    }

    /// Sets the conditions of the mode for an actor (`calcs.initModDB`).
    pub fn set_conditions(self, state: &mut StoreState<'_>) {
        state.set_condition("Buffed", self.buffs());
        state.set_condition("Combat", self.combat());
        state.set_condition("Effective", self.effective());
    }

    /// The skill flags of the mode (`CalcActiveSkill.lua`).
    #[must_use]
    pub const fn skill_flags(self) -> [(&'static str, bool); 3] {
        [
            ("buffs", self.buffs()),
            ("combat", self.combat()),
            ("effective", self.effective()),
        ]
    }
}
