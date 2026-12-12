//! What a calculation includes, and what it gives besides the outputs.

use serde::{Deserialize, Serialize};

use crate::mod_db::{ModQuery, StoreState};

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

/// What a calculation includes, and what it gives besides the outputs.
#[derive(Debug, Clone, Copy, Default)]
pub struct CalcRequest<'a> {
    /// Effects that the calculation includes.
    pub mode: CalcMode,
    /// Queries of the modifiers of the main skill.
    pub queries: &'a [&'a ModQuery],
    /// Whether the queries read the minion of the main skill, if it has one, in place of the
    /// player.
    pub queries_minion: bool,
    /// Whether to list every skill that costs more than the pool that pays it. The list needs the
    /// costs of all skills, which makes the calculation slower.
    pub lists_unpayable_skills: bool,
    /// Whether to tell how the build uses the config options, which makes the calculation slower.
    pub config_usage: bool,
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

/// Problems of a build that a calculation finds: those of its items and gems (upstream
/// `env.itemWarnings`), and the Aspect skills. The sidebar shows them as warnings (`Build.lua`
/// `InsertCalcWarnings` and `AddDisplayStatList`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcWarnings {
    /// The limit key of each jewel that is over its `Limited to` count, such as `Historic`
    /// (`jewelLimitWarning`).
    pub jewel_limit: Vec<String>,
    /// `PoE` 1 slots, or `PoE` 2 socket groups, that have too many gems
    /// (`socketLimitWarning`).
    pub socket_limit: Vec<String>,
    /// `PoE` 1 slots whose items can have more anoints, with the count when it is more than one
    /// (`missingAnointWarning`).
    pub missing_anoint: Vec<String>,
    /// `PoE` 2 augments that are over a limit that they share, in one line for each limit
    /// (`augmentLimitWarning`).
    pub augment_limit: Vec<String>,
    /// `PoE` 2 lineage support gems that are in more groups than the limit
    /// (`lineageSupportGemLimitWarning`).
    pub lineage_limit: Vec<LineageLimit>,
    /// `PoE` 2 gem groups that use more skill slots than the build has (`gemGroupCountWarning`).
    pub gem_groups: Option<GemGroupCount>,
    /// `PoE` 1: more than one Aspect skill is active.
    pub aspects: bool,
}

/// A lineage support gem in more groups than the limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineageLimit {
    /// Gem name.
    pub gem: String,
    /// Number of groups that can have the gem.
    pub max: u32,
    /// Labels of the groups that have the gem.
    pub groups: Vec<String>,
}

/// More gem groups than skill slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemGroupCount {
    /// Skill slots.
    pub max: u32,
    /// Groups that use a skill slot: enabled groups with a skill gem that no item or passive
    /// grants.
    pub used: u32,
}
