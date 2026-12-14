//! Modifier storage and evaluation engine, matching `PoB` `ModStore`, `ModList`, and `ModDB`.
//!
//! Known gaps against upstream, left for later tasks because they need game data or actors:
//! `ReplaceMod`/`ConvertMod`, the actor-specific `GetStat` special cases, the `Condition` weapon
//! handling, and the `data.itemTagSpecialExclusionPattern` table of `ItemCondition`.
//!
//! The `data.highPrecisionMods` table is empty by default. Fill it with
//! [`StoreState::set_high_precision_mod`].

pub mod config;
pub mod db;
mod eval;
mod eval_gate;
mod eval_item;
mod eval_scale;
pub mod flags;
pub mod list;
mod mod_query;
mod query;
mod scale;
pub mod store;
pub mod tags;
pub mod types;

pub use config::{EvalConfig, ItemInfo, SocketInfo};
pub use db::ModDB;
pub use eval::GlobalLimits;
pub use flags::{KeywordFlags, ModFlags, keyword_flag_names, mod_flag_names};
pub use list::ModList;
pub use mod_query::{
    ModQueries, ModQuery, ModQueryContext, ModQueryResult, SKILL_CONTEXTS, SkillContext,
    SourceTotal, dot_contexts, skill_context,
};
pub use query::Tabulated;
pub use store::{Combined, ModStore, StoreState};
pub use tags::{
    ItemConditionTag, ItemScope, ModTag, MultiplierTag, MultiplierThresholdTag, PerStatTag,
    PercentStatTag, SkillNameTag, SocketSpec, SocketedInTag, StatThresholdTag,
};
pub use types::{Mod, ModType, ModValue};
