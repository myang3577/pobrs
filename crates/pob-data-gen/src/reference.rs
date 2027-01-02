//! The reference data of a game, `reference-<game>.json`: things of the game that no calculation
//! needs, such as currency. Only the Database page shows them.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};

/// The folder of the pictures of the entries under `assets/<game>/`.
pub const REFERENCE_ART_DIR: &str = "reference";

/// A kind of reference entry, which is a category of the Database page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceCategory {
    /// Currency and the other things that change an item.
    Currency,
    /// The items that open or change an area, such as map fragments.
    Fragments,
    /// Divination cards (`PoE` 1).
    DivinationCards,
    /// The items that open an area of the Atlas.
    Maps,
    /// The options of the crafting bench (`PoE` 1).
    CraftingBench,
    /// What the player gets for captured beasts (`PoE` 1).
    BeastRecipes,
    /// The areas of the campaign, of the Atlas, and of the leagues.
    Areas,
    /// The quests with their steps and rewards.
    Quests,
    /// The monsters.
    Monsters,
    /// The shrines.
    Shrines,
    /// Expedition: its factions, its merchants, and the remnants.
    Expedition,
    /// Heist: the rogues, their jobs and equipment, and what to steal (`PoE` 1).
    Heist,
    /// The floors and the effects of the Forbidden Sanctum (`PoE` 1).
    Sanctum,
    /// The floors and the effects of the Trial of the Sekhemas (`PoE` 2).
    TrialOfTheSekhemas,
    /// The rooms of the Vaal temple of the game.
    TempleRooms,
    /// The Mercenaries of Trarthus (`PoE` 1).
    Mercenaries,
    /// The hideouts.
    Hideouts,
    /// The achievements and the challenges of the leagues.
    Achievements,
}

/// The reference data of a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceData {
    /// The game.
    pub game: Game,
    /// The client build (`CFBundleVersion`) that the data is from.
    pub client_build: u32,
    /// The entries of each category, in the order of the page. The entries of a kind are next to
    /// each other.
    pub entries: BTreeMap<ReferenceCategory, Vec<ReferenceEntry>>,
}

/// A thing of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceEntry {
    /// The ID in the game files, which is unique in the category. The ID of an item is its base
    /// item ID, which also names its art.
    pub id: String,
    /// The name.
    pub name: String,
    /// The kind inside the category, for example `Essences`.
    pub kind: String,
    /// The paragraphs of the description, each with its lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text: Vec<Vec<String>>,
    /// What the entry has a value for, for example its stack size.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<ReferenceFact>,
    /// The tables below the description.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<ReferenceTable>,
    /// The picture. `None` for a base item, which has its art.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<ReferenceArt>,
}

/// The picture of an entry that is not a base item, or that has a better picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceArt {
    /// The art of the base item with this ID.
    Item(String),
    /// The file with this path under `assets/<game>/`.
    File(String),
}

/// A value of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceFact {
    /// What the value is, for example `Stack size`.
    pub label: String,
    /// The value. A number has no separators.
    pub value: String,
}

/// A table of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceTable {
    /// The title.
    pub title: String,
    /// The name of each column.
    pub columns: Vec<String>,
    /// The cells of each row, in the order of the columns.
    pub rows: Vec<Vec<String>>,
}

impl ReferenceCategory {
    /// Whether the entries are items.
    #[must_use]
    pub const fn has_items(self) -> bool {
        matches!(
            self,
            Self::Currency | Self::Fragments | Self::DivinationCards | Self::Maps
        )
    }
}

impl ReferenceData {
    /// Loads `reference-<game>.json` from `dir`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file is missing, invalid, or of another game.
    pub fn load_from_dir(game: Game, dir: &Path) -> Result<Self, String> {
        let path = dir.join(format!("reference-{game}.json"));
        let data = Self::from_path(&path)?;
        if data.game != game {
            return Err(format!("{} contains {} data", path.display(), data.game));
        }
        Ok(data)
    }

    /// Loads the reference data in the file `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file is missing or invalid.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|err| format!("invalid reference data in {}: {err}", path.display()))
    }
}
