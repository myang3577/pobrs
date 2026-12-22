//! The manifest of the item art that `pob-data-gen export-item-art` reads from a game install
//! (`assets/{game}/items/manifest.json`).

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::assets::manifest::read_json;

/// The folder of the item art under `assets/{game}/`.
pub const ITEM_ART_DIR: &str = "items";

/// The item art of one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemArtManifest {
    /// Game this manifest belongs to.
    pub game: Game,
    /// The build number of the game client that the art comes from (`client_build` of
    /// `docs/upstream-pins.toml`).
    pub client_build: u32,
    /// Base item metadata path (for example `Metadata/Items/Rings/Ring1`) to the relative path of
    /// its art under `assets/{game}/`.
    pub bases: BTreeMap<String, String>,
    /// The inventory size of each base item of [`Self::bases`] (`BaseItemTypes.Width` and
    /// `Height`). A unique item has the size of its base.
    pub cells: BTreeMap<String, ItemCells>,
    /// Unique item name (for example `Bramblejack`) to the relative path of each distinct art
    /// under `assets/{game}/`, in the order of `UniqueStashLayout`. A unique with a row for each
    /// base or variant (for example Grand Spectrum) has more than one art.
    pub uniques: BTreeMap<String, Vec<String>>,
}

/// The inventory size of a base item in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemCells {
    /// Width in cells.
    pub width: u8,
    /// Height in cells.
    pub height: u8,
}

impl ItemArtManifest {
    /// Loads an item art manifest from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or is not valid manifest JSON.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        read_json(path)
    }
}
