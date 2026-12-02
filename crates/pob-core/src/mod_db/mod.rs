//! Modifier storage and evaluation engine, matching `PoB` `ModStore`, `ModList`, and `ModDB`.
//!
//! Known gaps against upstream, left for later tasks because they need game data or actors:
//! `data.highPrecisionMods` rounding, `ReplaceMod`/`ConvertMod`, and the actor-specific
//! `GetStat` special cases and `Condition` weapon handling.

pub mod config;
pub mod db;
mod eval;
mod eval_gate;
mod eval_scale;
pub mod flags;
pub mod list;
mod query;
mod scale;
pub mod store;
pub mod tags;
pub mod types;

pub use config::EvalConfig;
pub use db::ModDB;
pub use eval::GlobalLimits;
pub use flags::{KeywordFlags, ModFlags};
pub use list::ModList;
pub use query::Tabulated;
pub use store::{ModStore, StoreState};
pub use tags::{ModTag, MultiplierTag, PerStatTag, StatThresholdTag};
pub use types::{Mod, ModType, ModValue};
