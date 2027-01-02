//! Visual asset manifest schema, `.dds.zst` decoder, sprite atlas packer, and, with the
//! `game-files` feature, the asset exporters.

pub mod atlas;
pub mod dds;
#[cfg(feature = "game-files")]
mod dds_atlas;
#[cfg(feature = "game-files")]
pub mod export;
#[cfg(feature = "game-files")]
pub mod game_files;
pub mod manifest;
#[cfg(feature = "game-files")]
pub(crate) mod parallel;
#[cfg(feature = "game-files")]
mod png_content;
#[cfg(feature = "game-files")]
mod poe1;
#[cfg(feature = "game-files")]
pub(crate) mod poe2;
#[cfg(feature = "game-files")]
mod required;
#[cfg(feature = "game-files")]
mod shared_files;

#[cfg(feature = "game-files")]
pub use export::section_icons::section_icons;
#[cfg(feature = "game-files")]
pub use export::{ExportAssetsConfig, ExportSummary, export_assets};
pub use manifest::{ExtraTreeImage, GameAssetManifest, SpriteRect, TreeSprites, TreeVersionArt};
#[cfg(feature = "game-files")]
pub use poe1::poe1_ui_files;
#[cfg(feature = "game-files")]
pub use poe2::poe2_ui_files;
