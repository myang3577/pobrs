//! Game-file extraction (base items, shared table helpers, CLI runners) and data parity checks.

pub mod bases;
#[cfg(feature = "game-files")]
pub mod cli;
pub mod data_parity;
#[cfg(feature = "game-files")]
pub(crate) mod tables;
