//! A unique item of the game data, which has no text from the game.

use pob_core::Game;

use super::NinjaItem;
use super::item::{has_one_price, unique_file};

/// A unique item of the game data that poe.ninja can have a price for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataUnique {
    item_class: String,
    name: String,
    base_type: String,
    corrupted: bool,
}

impl DataUnique {
    /// The unique item `name` with the text `raw`. `None` when poe.ninja has no price for it.
    #[must_use]
    pub fn new(
        game: Game,
        item_type: &str,
        (name, base_type): (&str, &str),
        raw: &str,
    ) -> Option<Self> {
        let unique = Self {
            item_class: item_class(item_type),
            name: name.to_owned(),
            // The game data tells bases with the same name apart, such as
            // `Two-Toned Boots (Armour/Evasion)`.
            base_type: base_type.split(" (").next().unwrap_or(base_type).to_owned(),
            corrupted: raw.lines().any(|line| line == "Corrupted"),
        };
        (has_one_price(name) && unique.item().file(game).is_some()).then_some(unique)
    }

    /// What the price of the item depends on.
    #[must_use]
    pub fn item(&self) -> NinjaItem<'_> {
        NinjaItem::Unique {
            item_class: &self.item_class,
            name: &self.name,
            base_type: &self.base_type,
            links: 0,
            corrupted: self.corrupted,
        }
    }
}

/// The type on poe.ninja of a unique item whose base has the type `item_type` of the game data,
/// such as `Belt`.
pub(crate) fn unique_kind(game: Game, item_type: &str) -> Option<&'static str> {
    unique_file(game, &item_class(item_type)).map(|file| file.kind)
}

/// The class in the texts of the game of an item with the type `item_type` of the game data.
fn item_class(item_type: &str) -> String {
    match item_type {
        "Boots" | "Gloves" => item_type.to_owned(),
        // All flasks are in one file.
        "Flask" => "Utility Flasks".to_owned(),
        "Focus" => "Foci".to_owned(),
        "Quarterstaff" => "Quarterstaves".to_owned(),
        "Staff" => "Staves".to_owned(),
        _ => format!("{}s", item_type.replace("Handed", "Hand")),
    }
}
