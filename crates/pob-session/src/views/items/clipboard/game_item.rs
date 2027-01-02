//! An item as the game copies it: the text that the game writes to the clipboard when the user
//! presses `Ctrl+C` with the cursor on an item.

mod facts;
mod mods;

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;

pub use self::facts::{GameItemFacts, GameItemState};
pub use self::mods::{GameItemMod, GameItemModKind, GameItemModLine};
use super::normalize_item_text;
use crate::Sessions;

/// The line that the game puts between two sections of an item.
const SEPARATOR: &str = "--------";

/// The line that the game puts in the text of a captured beast.
const BEAST: &str = "Right-click to add this to your bestiary.";

/// The game puts these lines after the rarity of an item that the character cannot use.
const CANNOT_USE: &str = "You cannot use this item. Its stats will be ignored\n--------\n";

/// The first words of the base type in the text that are not a part of its name.
const BASE_WORDS: [&str; 4] = ["Superior ", "Exceptional ", "Synthesised ", "Vestigial "];

/// The tier words before the base name of a `PoE` 1 Viscera.
const VISCERA_WORDS: [&str; 2] = ["Lesser ", "Greater "];

/// The maps and the waystones, which the game data does not have. A name that is a part of another
/// name is last.
const MAPS: [&str; 8] = [
    "Blight-ravaged Map",
    "Blighted Map",
    "Nightmare Map",
    "Shaper Guardian Map",
    "Vaal Temple Map",
    "Valdo Map",
    "Waystone",
    "Map",
];

/// The rarity line of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameItemRarity {
    /// A normal item.
    Normal,
    /// A magic item.
    Magic,
    /// A rare item.
    Rare,
    /// A unique item.
    Unique,
    /// A skill gem or a support gem.
    Gem,
    /// Each other item: currency, a divination card, and a quest item.
    Other,
}

impl GameItemRarity {
    fn of(name: &str) -> Self {
        match name {
            "Normal" => Self::Normal,
            "Magic" => Self::Magic,
            "Rare" => Self::Rare,
            "Unique" => Self::Unique,
            "Gem" => Self::Gem,
            _ => Self::Other,
        }
    }
}

/// An item that the game copied to the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameItem {
    /// The class of the item, such as `Rings`.
    pub class: String,
    /// The rarity.
    pub rarity: GameItemRarity,
    /// The name of an identified rare or unique item.
    pub title: Option<String>,
    /// The base type without the affix names, or the name of a gem or another item.
    pub base_type: String,
    /// The levels, the counts, and the states.
    pub facts: GameItemFacts,
    /// The mods. A gem and currency have none.
    pub mods: Vec<GameItemMod>,
    /// The text of the item.
    pub text: String,
}

/// Whether the game copied `text`: it starts with the class of an item.
#[must_use]
pub fn is_game_item_text(text: &str) -> bool {
    text.starts_with("Item Class: ")
}

impl GameItem {
    /// Reads the text of an item. `data` has the names of the bases and the gems of the game.
    /// `None` if the game did not copy the text.
    #[must_use]
    pub fn read(text: &str, data: Option<&GameDataBundle>) -> Option<Self> {
        // The game puts zero-width spaces next to the icons of a text.
        let text = normalize_item_text(&text.replace('\u{200b}', "")).replacen(CANNOT_USE, "", 1);
        let mut lines = text.lines().map(str::trim).peekable();
        let class = lines.next()?.strip_prefix("Item Class: ")?.to_owned();
        let rarity = match lines.peek()?.strip_prefix("Rarity: ") {
            Some(rarity) => {
                lines.next();
                GameItemRarity::of(rarity)
            }
            // The game writes a Viscera without a rarity line.
            None if class == "Viscera" => GameItemRarity::Normal,
            None => return None,
        };
        let mut names = lines
            .skip_while(|line| *line == SEPARATOR)
            .take_while(|line| *line != SEPARATOR);
        let first = names.next().filter(|name| !name.is_empty())?;
        let (title, base) = match names.next() {
            Some(base) => (Some(first.to_owned()), base),
            None => (None, first),
        };
        let base = BASE_WORDS.iter().fold(base, |base, word| {
            // `Synthesised Map` is a base type of its own, not a synthesised `Map`.
            if base == "Synthesised Map" {
                base
            } else {
                base.strip_prefix(word).unwrap_or(base)
            }
        });
        let base = if class == "Viscera" {
            VISCERA_WORDS
                .iter()
                .fold(base, |base, word| base.strip_prefix(word).unwrap_or(base))
        } else {
            base
        };
        let base_type = match rarity {
            GameItemRarity::Magic => magic_base(&class, base, &text, data),
            GameItemRarity::Gem => gem_name(base, &text, data),
            _ => base,
        };
        Some(Self {
            class,
            rarity,
            title,
            facts: GameItemFacts::read(&text, base, rarity == GameItemRarity::Gem),
            mods: match rarity {
                GameItemRarity::Gem | GameItemRarity::Other => Vec::new(),
                _ => mods::read_mods(&text, rarity),
            },
            base_type: base_type.to_owned(),
            text: text.clone(),
        })
    }

    /// The unidentified unique item as the unique item `name`. Its mods stay hidden.
    #[must_use]
    pub fn with_unique_name(self, name: String) -> Self {
        let rarity = "Rarity: Unique\n";
        Self {
            text: self.text.replacen(rarity, &format!("{rarity}{name}\n"), 1),
            title: Some(name),
            ..self
        }
    }

    /// Whether the item is a captured beast (`PoE` 1). The game writes it as rare or unique
    /// currency with its species as the base type.
    #[must_use]
    pub fn is_beast(&self) -> bool {
        self.text.lines().any(|line| line.trim() == BEAST)
    }

    /// The value of the line `label: value`, such as `3075 (augmented)` for `Armour`.
    #[must_use]
    pub fn property(&self, label: &str) -> Option<&str> {
        self.text
            .lines()
            .find_map(|line| line.strip_prefix(label)?.strip_prefix(": "))
            .map(str::trim)
    }

    /// The name of the wiki page of the item: the name of a unique item, and the base type of each
    /// other item.
    #[must_use]
    pub fn wiki_page(&self) -> &str {
        match (&self.title, self.rarity) {
            (Some(title), GameItemRarity::Unique) => {
                title.strip_prefix("Foulborn ").unwrap_or(title)
            }
            // The wiki has one page for all tiers of a `PoE` 1 map.
            _ if self.class == "Maps" => match self.base_type.split_once(" (Tier ") {
                Some((map, _)) => map,
                None => &self.base_type,
            },
            // The wiki has no page for a Vaal gem of a transfigured skill, only for the normal one.
            (_, GameItemRarity::Gem) => self
                .text
                .lines()
                .map(str::trim)
                .find(|line| line.starts_with("Vaal ") && self.base_type.starts_with(line))
                .unwrap_or(&self.base_type),
            _ => &self.base_type,
        }
    }
}

/// The base type in the name of a magic item, which can also have the names of its affixes. The
/// lines above the mods give these names. The class or the game data gives the base when the text
/// has no such lines.
fn magic_base<'a>(
    class: &str,
    name: &'a str,
    text: &str,
    data: Option<&GameDataBundle>,
) -> &'a str {
    let mut base = name;
    for header in text.lines().filter(|line| line.starts_with("{ ")) {
        let mut parts = header.split('"');
        let (Some(kind), Some(affix)) = (parts.next(), parts.next()) else {
            continue;
        };
        if kind.contains("Prefix Modifier") {
            base = base.strip_prefix(affix).unwrap_or(base);
        } else if kind.contains("Suffix Modifier") {
            base = base.strip_suffix(affix).unwrap_or(base);
        }
    }
    if base == name
        && let Some(base) = base_of_class(class, name)
    {
        return base;
    }
    let base = base.trim();
    let known = data.filter(|data| data.base_by_name(base).is_none());
    known
        .and_then(|data| data.longest_base_name_in(base))
        .and_then(|found| {
            base.find(found)
                .and_then(|at| base.get(at..at + found.len()))
        })
        .unwrap_or(base)
}

/// The base type in the name of a magic item of a class that the game data does not have.
fn base_of_class<'a>(class: &str, name: &'a str) -> Option<&'a str> {
    let last_word = match class {
        "Maps" | "Waystones" => {
            let at = MAPS.iter().find_map(|map| Some((name.find(map)?, map)));
            let (start, map) = at?;
            let end = start + map.len();
            let tier = name[end..].strip_prefix(" (Tier ");
            let tier_end = tier.and_then(|_| name[end..].find(')'));
            return name.get(start..tier_end.map_or(end, |at| end + at + 1));
        }
        "Misc Map Items" => match name.find("Maven's Invitation: ") {
            Some(start) => return name[start..].split(" of ").next(),
            None => " Invitation",
        },
        "Idols" => " Idol",
        "Tablet" => " Tablet",
        _ if class.ends_with("Relics") => " Relic",
        _ => return None,
    };
    // Each base of these classes has two words, such as `Urn Relic`.
    let first_word_end = name.find(last_word)?;
    let start = name[..first_word_end].rfind(' ').map_or(0, |at| at + 1);
    name.get(start..first_word_end + last_word.len())
}

/// The name of a gem. The text of a Vaal gem starts with the name of the normal gem or of the
/// transfigured gem. A line above the Vaal skill has the Vaal name of the normal gem.
fn gem_name<'a>(name: &'a str, text: &'a str, data: Option<&'a GameDataBundle>) -> &'a str {
    let is_gem = |line: &&str| {
        line.starts_with("Vaal ")
            && (line.strip_prefix("Vaal ") == Some(name)
                || data.is_some_and(|data| data.gem_by_name(line).is_some()))
    };
    let Some(vaal) = text.lines().map(str::trim).find(is_gem) else {
        return name;
    };
    let of_name = data.and_then(|data| data.gem_by_name(&format!("Vaal {name}")));
    of_name.map_or(vaal, |gem| &gem.name)
}

impl Sessions {
    /// Reads an item that `game` copied to the clipboard. `None` if the text is not from the game.
    #[must_use]
    pub fn read_game_item(&self, game: Game, text: &str) -> Option<GameItem> {
        let data = self
            .game_data()
            .games()
            .iter()
            .find(|data| data.game == game);
        GameItem::read(text, data.map(|data| &data.data))
    }
}
