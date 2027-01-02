//! The art of base items and unique items from a local game install: its manifest, and with the
//! `game-files` feature, its export.

#[cfg(feature = "game-files")]
mod export;
#[cfg(feature = "game-files")]
mod files;
mod manifest;
#[cfg(feature = "game-files")]
mod map_art;
#[cfg(feature = "game-files")]
mod tables;

#[cfg(feature = "game-files")]
pub use export::{ItemArtConfig, ItemArtSummary, export_item_art};
pub use manifest::{ITEM_ART_DIR, ItemArtManifest, ItemCells};
