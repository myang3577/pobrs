//! Problems of a build that a calculation finds.

use serde::{Deserialize, Serialize};

/// Problems of a build that a calculation finds: those of its items and gems (upstream
/// `env.itemWarnings`), and the Aspect skills. The sidebar shows them as warnings (`Build.lua`
/// `InsertItemWarnings` and `AddDisplayStatList`).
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
