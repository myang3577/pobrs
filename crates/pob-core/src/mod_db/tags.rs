//! Tags that gate or scale a modifier value during evaluation.

use serde::{Deserialize, Serialize};

use super::flags::{KeywordFlags, ModFlags};

/// Scales the value by a multiplier: `value * floor(multiplier / div) + base`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "The fields mirror the independent flags of the upstream `Multiplier` tag."
)]
pub struct MultiplierTag {
    /// Multiplier name. Ignored when `var_list` is not empty.
    pub var: String,
    /// Multiplier names to add up (`varList`). They replace `var`.
    pub var_list: Vec<String>,
    /// Actor whose store holds the multiplier. The modifier is rejected if it is missing.
    pub actor: Option<String>,
    /// Constant added after scaling.
    pub base: f64,
    /// Divisor of the multiplier (default 1).
    pub div: Option<f64>,
    /// Multiplier that gives the divisor (`divVar`). It takes precedence over `div`.
    pub div_var: Option<String>,
    /// Keep the fraction of the multiplier instead of rounding it down (`noFloor`).
    pub no_floor: bool,
    /// Use `1 / multiplier` when the multiplier is not 0 (`invert`).
    pub invert: bool,
    /// Fixed limit.
    pub limit: Option<f64>,
    /// Limit read from another multiplier. `limit` takes precedence.
    pub limit_var: Option<String>,
    /// Limit read from a stat (`limitStat`). `limit` and `limit_var` take precedence.
    pub limit_stat: Option<String>,
    /// Actor whose store holds `limit_var` and `limit_stat`. The modifier is rejected if it is
    /// missing.
    pub limit_actor: Option<String>,
    /// Apply the limit to the scaled value instead of the multiplier.
    pub limit_total: bool,
    /// Use the limit as a lower bound of the scaled value (`limitNegTotal`).
    pub limit_neg_total: bool,
}

/// Scales the value by a stat: `value * floor(stat / div) + base`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PerStatTag {
    /// Stat name. Ignored when `stat_list` is not empty.
    pub stat: String,
    /// Stat names to add up (`statList`). They replace `stat`.
    pub stat_list: Vec<String>,
    /// Actor whose store holds the stat. The own store is used if it is missing.
    pub actor: Option<String>,
    /// Constant added after scaling.
    pub base: f64,
    /// Divisor of the stat (default 1).
    pub div: Option<f64>,
    /// Multiplier that gives the divisor (`divVar`). It takes precedence over `div`.
    pub div_var: Option<String>,
    /// Fixed limit.
    pub limit: Option<f64>,
    /// Limit read from a multiplier. `limit` takes precedence.
    pub limit_var: Option<String>,
    /// Apply the limit to the scaled value instead of the multiplier.
    pub limit_total: bool,
}

/// Scales the value by a percentage of a stat: `ceil(value * stat * percent / 100 + base)`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PercentStatTag {
    /// Stat name. Ignored when `stat_list` is not empty.
    pub stat: String,
    /// Stat names to add up (`statList`). They replace `stat`.
    pub stat_list: Vec<String>,
    /// Actor whose store holds the stat. The own store is used if it is missing.
    pub actor: Option<String>,
    /// Percentage of the stat. Without `percent` and `percent_var` the multiplier is 0.
    pub percent: Option<f64>,
    /// Multiplier that gives the percentage. `percent` takes precedence.
    pub percent_var: Option<String>,
    /// Round the scaled stat down before it multiplies the value.
    pub floor: bool,
    /// Constant added before rounding up.
    pub base: f64,
    /// Fixed limit.
    pub limit: Option<f64>,
    /// Limit read from a multiplier. `limit` takes precedence.
    pub limit_var: Option<String>,
    /// Apply the limit to the result instead of the scaled stat.
    pub limit_total: bool,
}

/// Requires a multiplier to reach a threshold.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MultiplierThresholdTag {
    /// Multiplier name. Ignored when `var_list` is not empty.
    pub var: String,
    /// Multiplier names to add up (`varList`). They replace `var`.
    pub var_list: Vec<String>,
    /// Actor whose store holds the multiplier. The modifier is rejected if it is missing.
    pub actor: Option<String>,
    /// Fixed threshold.
    pub threshold: Option<f64>,
    /// Threshold read from a multiplier. `threshold` takes precedence.
    pub threshold_var: Option<String>,
    /// Actor whose store holds `threshold_var`. The modifier is rejected if it is missing.
    pub threshold_actor: Option<String>,
    /// With `true` the multiplier must be at most the threshold, otherwise at least.
    pub upper: bool,
    /// The multiplier must also equal the threshold (`equals`).
    pub equals: bool,
}

/// Skill name filter. The names of a single `skillName` form a list of one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillNameTag {
    /// Accepted skill names, compared ignoring case.
    pub skill_names: Vec<String>,
    /// Invert the result.
    pub neg: bool,
    /// Compare with the summoned skill name instead of the skill name (`summonSkill`).
    pub summon_skill: bool,
    /// Also accept transfigured and Vaal versions of a skill (`includeTransfigured`). It needs
    /// [`StoreState::gem_game_ids`](super::StoreState::gem_game_ids).
    pub include_transfigured: bool,
    /// Parts of skill names, compared ignoring case: a skill name that contains one also
    /// matches (`partialMatch`).
    pub name_parts: Vec<String>,
}

/// How a [`SocketedInTag`] counts sockets (`sockets`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocketSpec {
    /// All socketed gems must have the tag color (`"all"`).
    All,
    /// Fewer socketed gems of the tag color than this number.
    Fewer(u32),
    /// The socket number must be in this list.
    Numbers(Vec<u32>),
}

/// Applies a modifier to gems that are socketed in an item (`SocketedIn`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocketedInTag {
    /// Item slot name of the gem.
    pub slot_name: Option<String>,
    /// Gem keyword, for example `"golem"`.
    pub keyword: Option<String>,
    /// Socket color: `R`, `G`, or `B`.
    pub socket_color: Option<String>,
    /// Socket rule.
    pub sockets: Option<SocketSpec>,
    /// Invert the result.
    pub neg: bool,
}

/// Which items an [`ItemConditionTag`] checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemScope {
    /// The item in `item_slot`, or the item of the query (`cfg.item`).
    #[default]
    Slot,
    /// Both slots of a pair: `item_slot` plus `1` and `2` (`bothSlots`).
    BothSlots,
    /// All items (`allSlots`).
    All,
}

/// Checks the items of the actor (`ItemCondition`). Item data comes from
/// [`StoreState::items`](super::StoreState::items) and
/// [`EvalConfig::item`](super::EvalConfig::item).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemConditionTag {
    /// Slot name, for example `"Ring 1"`. Case and spacing are normalized.
    pub item_slot: String,
    /// Which items to check.
    pub scope: ItemScope,
    /// Text that a modifier line must contain. The prefix `explicit ` limits the search to
    /// explicit modifiers.
    pub search_cond: Option<String>,
    /// Required rarity.
    pub rarity_cond: Option<String>,
    /// Requires a corrupted item. `Some(false)` is skipped, as upstream `if tag.corruptedCond`.
    pub corrupted_cond: Option<bool>,
    /// Requires a Shaper item. `Some(false)` is skipped.
    pub shaper_cond: Option<bool>,
    /// Requires an Elder item. `Some(false)` is skipped.
    pub elder_cond: Option<bool>,
    /// Required item name, compared ignoring case.
    pub name_cond: Option<String>,
    /// With [`ItemScope::All`], skip the item in `item_slot` when it is not a jewel.
    pub exclude_self: bool,
    /// Invert the result.
    pub neg: bool,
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
    /// Stat whose value replaces `threshold` (`thresholdStat`).
    pub threshold_stat: Option<String>,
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
    /// Requires any listed condition on another actor (or none with `neg`).
    ActorConditionList {
        /// Actor name.
        actor: String,
        /// Condition names.
        var_list: Vec<String>,
        /// Invert the result.
        neg: bool,
    },
    /// Scales the value by a multiplier.
    Multiplier(MultiplierTag),
    /// Scales the value by a stat.
    PerStat(PerStatTag),
    /// Scales the value by a percentage of a stat.
    PercentStat(PercentStatTag),
    /// Requires a stat threshold.
    StatThreshold(StatThresholdTag),
    /// Requires the sum of stats to reach a threshold (`StatThreshold` with `statList`).
    StatSumThreshold {
        /// Stat names.
        stat_list: Vec<String>,
        /// Least sum.
        threshold: f64,
    },
    /// Requires a multiplier threshold.
    MultiplierThreshold(MultiplierThresholdTag),
    /// Caps the value at a fixed number or at a multiplier.
    Limit {
        /// Fixed limit.
        limit: Option<f64>,
        /// Multiplier that gives the limit. `limit` takes precedence.
        limit_var: Option<String>,
        /// `PoE` 2-specific: floor the value at `-limit` instead of capping it at `limit`.
        neg: bool,
    },
    /// Requires an item condition.
    ItemCondition(ItemConditionTag),
    /// Requires the gem to be socketed in a given item.
    SocketedIn(SocketedInTag),
    /// Requires the query to share any bit with `mod_flags`.
    ModFlagOr {
        /// Accepted mod flags.
        mod_flags: ModFlags,
    },
    /// Requires the query to contain all bits of `keyword_flags`.
    KeywordFlagAnd {
        /// Required keyword flags.
        keyword_flags: KeywordFlags,
    },
    /// Requires the skill name to equal any listed name, ignoring case.
    SkillName(SkillNameTag),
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
    /// Requires the skill to have any listed skill type (or none with `neg`).
    SkillTypeList {
        /// Skill type ids.
        skill_types: Vec<u32>,
        /// Invert the result.
        neg: bool,
    },
    /// Requires a skill part to match.
    SkillPart {
        /// Accepted skill parts. A single `skillPart` is a list of one.
        skill_parts: Vec<u32>,
        /// Invert the result.
        neg: bool,
    },
    /// Requires a base flag of the skill, for example `"spell"`.
    BaseFlag {
        /// Base flag name.
        base_flag: String,
        /// Invert the result.
        neg: bool,
    },
    /// Item slot number set by `ModParser`. It does not affect evaluation, as in upstream.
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
    /// Requires the item slot name to match any listed name (or none with `neg`).
    SlotNameList {
        /// Slot names.
        slot_names: Vec<String>,
        /// Invert the result.
        neg: bool,
    },
    /// Scales the value by a piecewise-linear function of the target distance.
    DistanceRamp {
        /// `(distance, factor)` points in ascending distance order.
        ramp: Vec<(f64, f64)>,
    },
    /// Scales the value by the distance to a melee target. The factor is `max_factor` up to
    /// distance 15, falls linearly to 0 at distance 40, and is 0 from 40. As upstream, distances
    /// from 15 to 16 and from 39 to 40 leave the value unchanged. Rejects without a distance.
    MeleeProximity {
        /// Factor at close range, where 1 is 100% (`ramp[1]`).
        max_factor: f64,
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

    /// Creates a [`ModTag::SkillName`] for one or more names.
    #[must_use]
    pub fn skill_name(names: &[&str]) -> Self {
        Self::SkillName(SkillNameTag {
            skill_names: names.iter().map(|n| (*n).to_owned()).collect(),
            ..SkillNameTag::default()
        })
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
