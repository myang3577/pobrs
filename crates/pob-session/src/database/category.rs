//! The categories of the database: their groups, names, and pictures.

use pob_core::Game;
use pob_data_gen::reference::ReferenceCategory;
use serde::{Deserialize, Serialize};

use super::EntryArt;

/// A kind of entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatabaseCategory {
    /// Skill gems and support gems.
    Gems,
    /// Unique items.
    Uniques,
    /// Base items.
    Bases,
    /// The modifiers of each type of item.
    Modifiers,
    /// The passives of the passive tree.
    Passives,
    /// The passives of the Atlas tree.
    Atlas,
    /// The keywords that the game explains.
    Keywords,
    /// Things of the game that no calculation needs, such as currency.
    Reference(ReferenceCategory),
    /// Runes, soul cores, and the other things that go into a rune socket (`PoE` 2).
    Runes,
    /// Tattoos and runegrafts (`PoE` 1).
    Tattoos,
    /// The gods of the pantheon (`PoE` 1).
    Pantheon,
    /// The monsters that the player can raise as spectres.
    Monsters,
}

/// Categories about the same part of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoryGroup {
    /// What the player finds, trades, and crafts.
    Items,
    /// What a character learns.
    Character,
    /// Where the character goes, and what is there.
    World,
}

impl CategoryGroup {
    /// The groups, in the order of the page.
    pub const ALL: [Self; 3] = [Self::Items, Self::Character, Self::World];

    /// The name of the group.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Items => "Items",
            Self::Character => "Character",
            Self::World => "World",
        }
    }

    /// The categories of the group that `game` has, in the order of the page.
    pub fn categories(self, game: Game) -> impl Iterator<Item = DatabaseCategory> {
        let categories = DatabaseCategory::for_game(game).iter().copied();
        categories.filter(move |category| category.group() == self)
    }
}

/// The art of a base item.
fn base(id: &str) -> EntryArt {
    EntryArt::Base(format!("Metadata/Items/{id}"))
}

/// The art of the unique item `name`.
fn unique(name: &str, base_name: &str) -> EntryArt {
    EntryArt::Item {
        raw: format!("Rarity: Unique\n{name}\n{base_name}"),
        base_name: base_name.to_owned(),
        base_id: None,
    }
}

/// The icon `name` that the export has for a category.
fn section(name: &str) -> EntryArt {
    EntryArt::Kind(format!("sections/{name}"))
}

impl DatabaseCategory {
    /// The categories of `game`, in the order of the page. The categories of a group are next to
    /// each other.
    #[must_use]
    pub const fn for_game(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[
                Self::Gems,
                Self::Uniques,
                Self::Bases,
                Self::Modifiers,
                Self::Tattoos,
                Self::Reference(ReferenceCategory::Currency),
                Self::Reference(ReferenceCategory::Fragments),
                Self::Passives,
                Self::Pantheon,
                Self::Keywords,
                Self::Atlas,
                Self::Monsters,
            ],
            Game::Poe2 => &[
                Self::Gems,
                Self::Uniques,
                Self::Bases,
                Self::Modifiers,
                Self::Runes,
                Self::Reference(ReferenceCategory::Currency),
                Self::Reference(ReferenceCategory::Fragments),
                Self::Passives,
                Self::Keywords,
                Self::Atlas,
                Self::Monsters,
            ],
        }
    }

    /// The label of the category.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Gems => "Gems",
            Self::Uniques => "Uniques",
            Self::Bases => "Base items",
            Self::Modifiers => "Modifiers",
            Self::Passives => "Passives",
            Self::Atlas => "Atlas",
            Self::Keywords => "Keywords",
            Self::Reference(ReferenceCategory::Currency) => "Currency",
            Self::Reference(ReferenceCategory::Fragments) => "Fragments",
            Self::Runes => "Runes",
            Self::Tattoos => "Tattoos",
            Self::Pantheon => "Pantheon",
            Self::Monsters => "Monsters",
        }
    }

    /// The group of the category.
    #[must_use]
    pub const fn group(self) -> CategoryGroup {
        match self {
            Self::Gems
            | Self::Uniques
            | Self::Bases
            | Self::Modifiers
            | Self::Runes
            | Self::Tattoos
            | Self::Reference(ReferenceCategory::Currency | ReferenceCategory::Fragments) => {
                CategoryGroup::Items
            }
            Self::Passives | Self::Pantheon | Self::Keywords => CategoryGroup::Character,
            Self::Atlas | Self::Monsters => CategoryGroup::World,
        }
    }

    /// The picture of the category in `game`: a thing that players know it by.
    #[must_use]
    pub fn art(self, game: Game) -> EntryArt {
        match (self, game) {
            (Self::Gems, Game::Poe1) => base("Gems/SupportGemAdditionalXP"),
            (Self::Gems, Game::Poe2) => base("Gems/SkillGemSpark"),
            (Self::Uniques, Game::Poe1) => unique("Headhunter", "Leather Belt"),
            (Self::Uniques, Game::Poe2) => unique("Headhunter", "Heavy Belt"),
            (Self::Bases, Game::Poe1) => base("Armours/BodyArmours/BodyStr15"),
            (Self::Bases, Game::Poe2) => base("Armours/BodyArmours/FourBodyStr8Endgame"),
            (Self::Modifiers, _) => base("Currency/CurrencyAddModToRare"),
            (Self::Passives, _) => base("QuestItems/SkillBooks/Book-a1q6"),
            (Self::Keywords, _) => base("Currency/CurrencyIdentification"),
            (Self::Reference(ReferenceCategory::Currency), _) => {
                base("Currency/CurrencyRerollRare")
            }
            (Self::Reference(ReferenceCategory::Fragments), Game::Poe1) => {
                base("MapFragments/CurrencyUberBossKeyShaper")
            }
            (Self::Reference(ReferenceCategory::Fragments), Game::Poe2) => {
                base("Pinnacle/PinnacleKey1")
            }
            (Self::Runes, _) => base("SoulCores/RuneEnhanceGreater"),
            (Self::Tattoos, _) => base("Currency/AncestralTattooNgamahu1"),
            (Self::Pantheon, _) => base("MapFragments/CurrencyFragmentPantheonFlask"),
            (Self::Atlas, _) => section("atlas"),
            (Self::Monsters, _) => section("monsters"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_groups_have_every_category_in_the_order_of_the_page() {
        for game in [Game::Poe1, Game::Poe2] {
            let grouped: Vec<_> = CategoryGroup::ALL
                .into_iter()
                .flat_map(|group| group.categories(game))
                .collect();
            assert_eq!(grouped, DatabaseCategory::for_game(game));
        }
    }
}
