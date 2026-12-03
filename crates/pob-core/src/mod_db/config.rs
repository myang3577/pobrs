//! Query context passed to every modifier lookup (`PoB` `ModCfg`).

use std::collections::{BTreeSet, HashMap};

use super::flags::{KeywordFlags, ModFlags};

/// Context for one modifier query. `EvalConfig::default()` equals a `nil` `PoB` `cfg`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EvalConfig {
    /// Mod flags of the query. A modifier applies when this contains all its flags.
    pub flags: ModFlags,
    /// Keyword flags of the query.
    pub keyword_flags: KeywordFlags,
    /// Only modifiers whose source (text before the first `:`) equals this apply.
    pub source: Option<String>,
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
