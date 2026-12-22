//! Game-file extraction (base items, modifiers, stat descriptions, shared table helpers, CLI
//! runners) and data parity checks.

pub mod bases;
#[cfg(feature = "game-files")]
pub mod cli;
#[cfg(feature = "game-files")]
mod data_files;
#[cfg(feature = "game-files")]
pub use data_files::keywords::{KeywordEntry, KeywordsExport};
#[cfg(feature = "game-files")]
pub(crate) use data_files::{
    MapLevels, Misc, extract_boss_stats, extract_characters, extract_misc,
    extract_shapeshift_forms, lua_number,
};
pub mod data_parity;
#[cfg(feature = "game-files")]
mod descriptions;
#[cfg(feature = "game-files")]
pub(crate) use descriptions::atlas::AtlasStatText;
#[cfg(feature = "game-files")]
pub(crate) use descriptions::csd::StatDescriptorTable;
#[cfg(feature = "game-files")]
pub(crate) use descriptions::csd_format::{
    FormatterLookups, StatRange, describe_stats, format_general,
};
#[cfg(feature = "game-files")]
pub(in crate::extract) fn attack_rate_from_speed(speed_ms: f64) -> f64 {
    descriptions::csd_format::lua_round(1000.0 / speed_ms, Some(2))
}
#[cfg(feature = "game-files")]
pub(crate) use descriptions::csd_line::sanitise_text;
#[cfg(feature = "game-files")]
pub(crate) use descriptions::mod_stats::load_item_class_names;
#[cfg(feature = "game-files")]
mod flavour_text;
#[cfg(feature = "game-files")]
mod jewels;
#[cfg(feature = "game-files")]
pub(crate) use jewels::{extract_legion, fix_dat_errors};
#[cfg(feature = "game-files")]
mod mods;
#[cfg(feature = "game-files")]
mod monsters;
pub mod pins;
#[cfg(feature = "game-files")]
mod skills;
#[cfg(feature = "game-files")]
pub(crate) use skills::StatMap;
#[cfg(feature = "game-files")]
mod small;
#[cfg(feature = "game-files")]
mod stat_descriptions;
#[cfg(feature = "game-files")]
pub(crate) mod tables;
