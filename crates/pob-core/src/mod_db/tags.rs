//! Tags that gate or scale a modifier value during evaluation.

use serde::{Deserialize, Serialize};

use super::flags::{KeywordFlags, ModFlags};

/// Scales the value by a multiplier: `value * floor(multiplier / div) + base`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MultiplierTag {
    /// Multiplier name.
    pub var: String,
    /// Actor whose store holds the multiplier. The modifier is rejected if it is missing.
    pub actor: Option<String>,
    /// Constant added after scaling.
    pub base: f64,
    /// Divisor of the multiplier (default 1).
    pub div: Option<f64>,
    /// Fixed limit.
    pub limit: Option<f64>,
    /// Limit read from another multiplier. `limit` takes precedence.
    pub limit_var: Option<String>,
    /// Apply the limit to the scaled value instead of the multiplier.
    pub limit_total: bool,
}

/// Scales the value by a stat: `value * floor(stat / div) + base`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PerStatTag {
    /// Stat name.
    pub stat: String,
    /// Actor whose store holds the stat. The own store is used if it is missing.
    pub actor: Option<String>,
    /// Constant added after scaling.
    pub base: f64,
    /// Divisor of the stat (default 1).
    pub div: Option<f64>,
    /// Fixed limit.
    pub limit: Option<f64>,
    /// Limit read from a multiplier. `limit` takes precedence.
    pub limit_var: Option<String>,
    /// Apply the limit to the scaled value instead of the multiplier.
    pub limit_total: bool,
}

/// Requires a stat to reach a threshold.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatThresholdTag {
    /// Stat name.
    pub stat: String,
    /// Threshold value.
    pub threshold: f64,
    /// With `true` the stat must be at most the threshold, otherwise at least.
    pub upper: bool,
}

/// A tag on a [`Mod`](super::types::Mod).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModTag {
    /// Requires a condition to be true (or false with `neg`).
    Condition {
        /// Condition name.
        var: String,
        /// Invert the result.
        neg: bool,
    },
    /// Requires any listed condition to be true (or none with `neg`).
    ConditionList {
        /// Condition names.
        var_list: Vec<String>,
        /// Invert the result.
        neg: bool,
    },
    /// Requires a condition on another actor, or that the query is for that actor.
    ActorCondition {
        /// Actor name. `None` checks the own store.
        actor: Option<String>,
        /// Condition name. Without it the tag matches when `actor` equals the query actor.
        var: Option<String>,
        /// Invert the result.
        neg: bool,
    },
    /// Scales the value by a multiplier.
    Multiplier(MultiplierTag),
    /// Scales the value by a stat.
    PerStat(PerStatTag),
    /// Requires a stat threshold.
    StatThreshold(StatThresholdTag),
    /// Requires the query to share any bit with `mod_flags`.
    ModFlagOr {
        /// Accepted mod flags.
        mod_flags: ModFlags,
    },
    /// Requires the query to share any bit with `keyword_flags`.
    KeywordFlagOr {
        /// Accepted keyword flags.
        keyword_flags: KeywordFlags,
    },
    /// Requires the skill name to equal any listed name, ignoring case.
    SkillName {
        /// Accepted skill names.
        skill_names: Vec<String>,
        /// Invert the result.
        neg: bool,
    },
    /// Requires the skill id to match.
    SkillId {
        /// Skill id.
        skill_id: String,
    },
    /// Requires the skill to have a skill type.
    SkillType {
        /// Skill type id.
        skill_type: u32,
        /// Invert the result.
        neg: bool,
    },
    /// Requires the item slot number to match.
    SlotNumber {
        /// Slot number.
        num: u32,
    },
    /// Requires the item slot name to match.
    SlotName {
        /// Slot name.
        slot_name: String,
        /// Invert the result.
        neg: bool,
    },
    /// Scales the value by a piecewise-linear function of the target distance.
    DistanceRamp {
        /// `(distance, factor)` points in ascending distance order.
        ramp: Vec<(f64, f64)>,
    },
    /// Marks a global buff or debuff. Does not affect evaluation.
    GlobalEffect {
        /// Effect type, for example `"Buff"`.
        effect_type: String,
        /// Effect name.
        effect_name: String,
    },
    /// Caps the sum of all modifiers that share `key` within one query.
    GlobalLimit {
        /// Maximum combined value.
        limit: f64,
        /// Group key.
        key: String,
    },
    /// Prevents scaling by `scale_add_list`.
    Unscalable,
}

impl ModTag {
    /// Creates a [`ModTag::Condition`] that requires `var`.
    #[must_use]
    pub fn condition(var: &str) -> Self {
        Self::Condition {
            var: var.to_owned(),
            neg: false,
        }
    }

    /// Creates a [`ModTag::Condition`] that requires `var` to be false.
    #[must_use]
    pub fn not_condition(var: &str) -> Self {
        Self::Condition {
            var: var.to_owned(),
            neg: true,
        }
    }

    /// Creates a [`ModTag::Multiplier`] with no divisor, base, or limit.
    #[must_use]
    pub fn multiplier(var: &str) -> Self {
        Self::Multiplier(MultiplierTag {
            var: var.to_owned(),
            ..MultiplierTag::default()
        })
    }
}
