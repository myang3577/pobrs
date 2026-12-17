//! Class and ascendancy lists and display labels for `PoE` 1 and `PoE` 2.

use pob_core::Game;

/// A character class and its ascendancies.
#[derive(Debug, Clone, Copy)]
pub struct ClassMetadata {
    /// Class display name.
    pub name: &'static str,
    /// Ascendancies belonging to this class.
    pub ascendancies: &'static [&'static str],
}

const POE1_CLASSES: &[ClassMetadata] = &[
    ClassMetadata {
        name: "Scion",
        ascendancies: &["Ascendant", "Reliquarian", "Luminary"],
    },
    ClassMetadata {
        name: "Marauder",
        ascendancies: &["Juggernaut", "Berserker", "Chieftain"],
    },
    ClassMetadata {
        name: "Ranger",
        ascendancies: &["Warden", "Deadeye", "Pathfinder"],
    },
    ClassMetadata {
        name: "Witch",
        ascendancies: &["Occultist", "Elementalist", "Necromancer"],
    },
    ClassMetadata {
        name: "Duelist",
        ascendancies: &["Slayer", "Gladiator", "Champion"],
    },
    ClassMetadata {
        name: "Templar",
        ascendancies: &["Inquisitor", "Hierophant", "Guardian"],
    },
    ClassMetadata {
        name: "Shadow",
        ascendancies: &["Assassin", "Trickster", "Saboteur"],
    },
];

const POE2_CLASSES: &[ClassMetadata] = &[
    ClassMetadata {
        name: "Ranger",
        ascendancies: &["Deadeye", "Pathfinder"],
    },
    ClassMetadata {
        name: "Huntress",
        ascendancies: &["Amazon", "Spirit Walker", "Ritualist"],
    },
    ClassMetadata {
        name: "Warrior",
        ascendancies: &["Titan", "Warbringer", "Smith of Kitava"],
    },
    ClassMetadata {
        name: "Mercenary",
        ascendancies: &["Tactician", "Witchhunter", "Gemling Legionnaire"],
    },
    ClassMetadata {
        name: "Druid",
        ascendancies: &["Oracle", "Shaman"],
    },
    ClassMetadata {
        name: "Witch",
        ascendancies: &["Infernalist", "Blood Mage", "Lich", "Abyssal Lich"],
    },
    ClassMetadata {
        name: "Sorceress",
        ascendancies: &["Stormweaver", "Chronomancer", "Disciple of Varashta"],
    },
    ClassMetadata {
        name: "Monk",
        ascendancies: &["Martial Artist", "Invoker", "Acolyte of Chayula"],
    },
];

/// Display label of a game (`"PoE 1"` or `"PoE 2"`).
#[must_use]
pub const fn game_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "PoE 1",
        Game::Poe2 => "PoE 2",
    }
}

/// Supported games in switcher order.
pub const GAMES: [Game; 2] = [Game::Poe1, Game::Poe2];

/// Returns the character classes of `game`.
#[must_use]
pub const fn classes_for_game(game: Game) -> &'static [ClassMetadata] {
    match game {
        Game::Poe1 => POE1_CLASSES,
        Game::Poe2 => POE2_CLASSES,
    }
}

/// Returns the ascendancies of `class_name` in `game`.
#[must_use]
pub fn ascendancies_for_class(game: Game, class_name: &str) -> &'static [&'static str] {
    classes_for_game(game)
        .iter()
        .find(|entry| entry.name == class_name)
        .map_or(&[], |entry| entry.ascendancies)
}

/// Extracts the leaf build name from a saved build path (`"folder/My Build"` -> `"My Build"`).
#[must_use]
pub fn display_build_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
