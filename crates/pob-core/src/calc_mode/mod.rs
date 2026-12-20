//! What a calculation includes, and what it gives besides the outputs.

mod actor_effects;
mod effects;
mod warnings;

pub use actor_effects::{ActorEffects, stack_total, tabulated_mods};
pub use effects::{ConditionFlags, PlayerCombat};
pub use warnings::{CalcWarnings, GemGroupCount, LineageLimit};

use crate::mod_db::{ModQuery, StoreState};

/// Effects that a calculation includes. Each mode adds to the mode before it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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
    /// Lists that the calculation makes besides the outputs.
    pub lists: CalcLists,
    /// Whether to tell how the build uses the config options, which makes the calculation slower.
    pub config_usage: bool,
    /// What the calculation is for.
    pub purpose: CalcPurpose,
    /// Zero-based index in the active skill set of the group that the calculation uses as its
    /// main group, with the choices of the Calcs tab (the `skill_number` of the Calcs tab). `None`
    /// uses the main group with the main choices.
    pub calcs_group: Option<usize>,
    /// Item-granted passive node ID to exclude from the calculation when previewing its removal.
    pub exclude_granted_node: Option<u32>,
}

/// What a calculation is for (the `mode` of upstream's `calcs.buildOutput`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CalcPurpose {
    /// The outputs, without the breakdowns.
    #[default]
    Main,
    /// The outputs and the breakdowns of the Calcs tab and the sidebar (`CALCS`, and `MAIN` of
    /// the shown build).
    Calcs,
    /// Top-level and minion summary outputs only (no per-hand tables or breakdowns), for batch
    /// sweeps such as node power and anoint ranking.
    Summary,
}

/// Lists that a calculation makes besides the outputs. Each one makes the calculation slower.
#[derive(Debug, Clone, Copy, Default)]
pub struct CalcLists {
    /// Every skill that costs more than the pool that pays it. The list needs the costs of all
    /// skills.
    pub unpayable_skills: bool,
    /// The buffs, the combat effects, and the curses of the actors: the `BuffList`, `CombatList`,
    /// and `CurseList` texts of the Calcs tab.
    pub effects: bool,
    /// What the build gives the cards of items: what the requirements compare with and the sums
    /// that the effective stats of flasks, charms, and tinctures read.
    pub item_card: bool,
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
