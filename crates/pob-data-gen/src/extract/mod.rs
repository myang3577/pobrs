//! Game-file extraction (base items, shared table helpers, CLI runners) and data parity checks.

pub mod bases;
#[cfg(feature = "game-files")]
pub mod cli;
#[cfg(feature = "game-files")]
pub(crate) mod cluster_jewels;
#[cfg(feature = "game-files")]
pub(crate) mod crucible;
pub mod data_parity;
#[cfg(feature = "game-files")]
mod descriptions;
#[cfg(feature = "game-files")]
pub(crate) mod enchantments;
#[cfg(feature = "game-files")]
pub(crate) mod legion;
#[cfg(feature = "game-files")]
mod mods;
pub mod pins;
#[cfg(feature = "game-files")]
pub(crate) mod tables;
#[cfg(feature = "game-files")]
pub(crate) mod tattoos;
