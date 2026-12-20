//! Extracts base item definitions (`BaseItemTypes` and its related game tables) directly from a
//! local Path of Exile install, with upstream `src/Export/Scripts/bases.lua` rules ported.

#[cfg(feature = "game-files")]
mod csd;
#[cfg(feature = "game-files")]
mod csd_format;
#[cfg(feature = "game-files")]
mod csd_ops;
#[cfg(feature = "game-files")]
mod item_type_file;
#[cfg(feature = "game-files")]
mod poe1;
#[cfg(feature = "game-files")]
mod poe1_granted;
#[cfg(feature = "game-files")]
mod poe2;
#[cfg(feature = "game-files")]
mod poe2_stats;
#[cfg(feature = "game-files")]
mod rules;
#[cfg(feature = "game-files")]
mod shared;
#[cfg(all(test, feature = "game-files"))]
mod tests;

#[cfg(feature = "game-files")]
pub use shared::{
    BasesConfig, BasesSummary, ExtractedBases, extract_bases, extract_bases_from_files,
};
