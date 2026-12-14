//! Query context passed to every modifier lookup (`PoB` `ModCfg`).

use std::collections::{BTreeSet, HashMap};

use super::flags::{KeywordFlags, ModFlags};

/// Facts about an equipped item that `ItemCondition` tags read (`PoB` `Item`).
///
/// The caller removes disabled modifier lines and lines of other variants before it fills the
/// line lists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemInfo {
    /// Item name.
    pub name: String,
    /// Item type, for example `"Ring"` or `"Jewel"`.
    pub item_type: String,
    /// Rarity, for example `"RARE"`.
    pub rarity: String,
    /// Whether the item is corrupted.
    pub corrupted: bool,
    /// Whether the item is a Shaper item.
    pub shaper: bool,
    /// Whether the item is an Elder item.
    pub elder: bool,
    /// Explicit modifier lines.
    pub explicit_lines: Vec<String>,
    /// Enchant, scourge, implicit, and crucible modifier lines.
    pub other_lines: Vec<String>,
}

/// Socket facts for `SocketedIn` tags.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SocketInfo {
    /// Color of the socket: `R`, `G`, or `B`.
    pub color: Option<String>,
    /// Number of the socket in the item.
    pub number: Option<u32>,
    /// Number of Strength gems in the item (`strengthGems`).
    pub strength_gems: u32,
    /// Number of Dexterity gems in the item (`dexterityGems`).
    pub dexterity_gems: u32,
    /// Number of Intelligence gems in the item (`intelligenceGems`).
    pub intelligence_gems: u32,
}

/// Context for one modifier query. `EvalConfig::default()` equals a `nil` `PoB` `cfg`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EvalConfig {
    /// Mod flags of the query. A modifier applies when this contains all its flags.
    pub flags: ModFlags,
    /// Keyword flags of the query.
    pub keyword_flags: KeywordFlags,
    /// Only modifiers whose source (text before the first `:`) equals this apply.
    pub source: Option<String>,
    /// Ignores `source` when checking `FLAG` modifiers (`PoE` 2 `ignoreSourceInCheckConditions`),
    /// so condition flags from Config still apply to source-filtered breakdown queries.
    pub ignore_source_in_check_conditions: bool,
    /// Name of the skill being evaluated.
    pub skill_name: Option<String>,
    /// Id of the skill being evaluated.
    pub skill_id: Option<String>,
    /// Skill type ids of the skill being evaluated.
    pub skill_types: BTreeSet<u32>,
    /// Item slot name of the skill being evaluated.
    pub slot_name: Option<String>,
    /// Item slot number of the skill being evaluated.
    pub slot_number: Option<u32>,
    /// Name of the skill that a minion summons (`summonSkillName`).
    pub summon_skill_name: Option<String>,
    /// Skill part (`skillPart`).
    pub skill_part: Option<u32>,
    /// Base flags of the skill, for example `"spell"` (`baseFlags`).
    pub base_flags: BTreeSet<String>,
    /// Lowercase keywords for which the socketed gem matches (`calcLib.gemIsType`). It holds the
    /// gem name, its tags, and derived keywords such as `elemental`.
    pub gem_keywords: BTreeSet<String>,
    /// Socket facts.
    pub socket: SocketInfo,
    /// Item of the query (`cfg.item`), used when the slot of an `ItemCondition` has no item.
    pub item: Option<ItemInfo>,
    /// Name of the actor the query is for.
    pub actor: Option<String>,
    /// Skill-local conditions (`PoB` `skillCond`), checked after store conditions.
    pub conditions: HashMap<String, bool>,
    /// Conditions that replace every store lookup (`PoE 2` `overrideCond`).
    pub override_conditions: HashMap<String, bool>,
    /// Extra multiplier values added to the store multipliers.
    pub multipliers: HashMap<String, f64>,
    /// Skill-local stat values (`PoB` `skillStats`), used when the store has no such stat.
    pub stats: HashMap<String, f64>,
    /// Distance to the target (`PoB` `skillDist`).
    pub distance: Option<f64>,
}
