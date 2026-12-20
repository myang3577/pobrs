//! Game-file extraction (base items, modifiers, stat descriptions, shared table helpers, CLI
//! runners) and data parity checks.

pub mod bases;
#[cfg(feature = "game-files")]
pub mod cli;
#[cfg(feature = "game-files")]
mod costs;
#[cfg(feature = "game-files")]
mod data_files;
pub mod data_parity;
#[cfg(feature = "game-files")]
mod descriptions;
#[cfg(feature = "game-files")]
pub(crate) use descriptions::csd_line::sanitise_text;
#[cfg(feature = "game-files")]
mod essence;
#[cfg(feature = "game-files")]
mod flavour_text;
#[cfg(feature = "game-files")]
mod jewels;
#[cfg(feature = "game-files")]
mod liquid_emotions;
#[cfg(feature = "game-files")]
mod mods;
pub mod pins;
#[cfg(feature = "game-files")]
mod stat_descriptions;
#[cfg(feature = "game-files")]
pub(crate) mod tables;
