//! The categories of the database: their groups, names, and pictures.

use pob_core::Game;
use pob_data_gen::reference::{REFERENCE_ART_DIR, ReferenceCategory};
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
    /// The monsters, with those that the player can raise as spectres.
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
    /// The mechanics of leagues.
    Leagues,
    /// What a player collects outside the play.
    Collection,
}

impl CategoryGroup {
    /// The groups, in the order of the page.
    pub const ALL: [Self; 5] = [
        Self::Items,
        Self::Character,
        Self::World,
        Self::Leagues,
        Self::Collection,
    ];

    /// The name of the group.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Items => "Items",
            Self::Character => "Character",
            Self::World => "World",
            Self::Leagues => "Leagues",
            Self::Collection => "Collection",
        }
    }

    /// The categories of the group that `game` has, in the order of the page.
    pub fn categories(self, game: Game) -> impl Iterator<Item = DatabaseCategory> {
        let categories = DatabaseCategory::for_game(game);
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

/// The picture `name` of an entry of the reference data.
fn picture(name: &str) -> EntryArt {
    EntryArt::File(format!("{REFERENCE_ART_DIR}/{name}.webp"))
}

impl DatabaseCategory {
    /// The categories of both games, in the order of the page. The categories of a group are next
    /// to each other.
    const ALL: [Self; 28] = [
        Self::Gems,
        Self::Uniques,
        Self::Bases,
        Self::Modifiers,
        Self::Runes,
        Self::Tattoos,
        Self::Reference(ReferenceCategory::Currency),
        Self::Reference(ReferenceCategory::Fragments),
        Self::Reference(ReferenceCategory::DivinationCards),
        Self::Reference(ReferenceCategory::CraftingBench),
        Self::Reference(ReferenceCategory::BeastRecipes),
        Self::Passives,
        Self::Pantheon,
        Self::Keywords,
        Self::Atlas,
        Self::Reference(ReferenceCategory::Maps),
        Self::Reference(ReferenceCategory::Areas),
        Self::Reference(ReferenceCategory::Quests),
        Self::Monsters,
        Self::Reference(ReferenceCategory::Shrines),
        Self::Reference(ReferenceCategory::Expedition),
        Self::Reference(ReferenceCategory::Heist),
        Self::Reference(ReferenceCategory::Sanctum),
        Self::Reference(ReferenceCategory::TrialOfTheSekhemas),
        Self::Reference(ReferenceCategory::TempleRooms),
        Self::Reference(ReferenceCategory::Mercenaries),
        Self::Reference(ReferenceCategory::Hideouts),
        Self::Reference(ReferenceCategory::Achievements),
    ];

    /// The categories of `game`, in the order of the page.
    pub fn for_game(game: Game) -> impl Iterator<Item = Self> {
        let all = Self::ALL.into_iter();
        all.filter(move |category| category.only_game().is_none_or(|only| only == game))
    }

    /// The game of a category that the other game does not have.
    const fn only_game(self) -> Option<Game> {
        match self {
            Self::Tattoos
            | Self::Pantheon
            | Self::Reference(
                ReferenceCategory::DivinationCards
                | ReferenceCategory::CraftingBench
                | ReferenceCategory::BeastRecipes
                | ReferenceCategory::Heist
                | ReferenceCategory::Sanctum
                | ReferenceCategory::Mercenaries,
            ) => Some(Game::Poe1),
            Self::Runes | Self::Reference(ReferenceCategory::TrialOfTheSekhemas) => {
                Some(Game::Poe2)
            }
            _ => None,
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
            Self::Reference(ReferenceCategory::DivinationCards) => "Divination cards",
            Self::Reference(ReferenceCategory::Maps) => "Maps",
            Self::Reference(ReferenceCategory::CraftingBench) => "Crafting bench",
            Self::Reference(ReferenceCategory::BeastRecipes) => "Beast recipes",
            Self::Runes => "Runes",
            Self::Tattoos => "Tattoos",
            Self::Pantheon => "Pantheon",
            Self::Reference(ReferenceCategory::Areas) => "Areas",
            Self::Reference(ReferenceCategory::Quests) => "Quests",
            Self::Reference(ReferenceCategory::Shrines) => "Shrines",
            Self::Reference(ReferenceCategory::Expedition) => "Expedition",
            Self::Reference(ReferenceCategory::Heist) => "Heist",
            Self::Reference(ReferenceCategory::Sanctum) => "Sanctum",
            Self::Reference(ReferenceCategory::TrialOfTheSekhemas) => "Sekhema trial",
            Self::Reference(ReferenceCategory::TempleRooms) => "Temple rooms",
            Self::Reference(ReferenceCategory::Mercenaries) => "Mercenaries",
            Self::Reference(ReferenceCategory::Hideouts) => "Hideouts",
            Self::Reference(ReferenceCategory::Achievements) => "Achievements",
            Self::Monsters | Self::Reference(ReferenceCategory::Monsters) => "Monsters",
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
            | Self::Reference(
                ReferenceCategory::Currency
                | ReferenceCategory::Fragments
                | ReferenceCategory::DivinationCards
                | ReferenceCategory::CraftingBench
                | ReferenceCategory::BeastRecipes,
            ) => CategoryGroup::Items,
            Self::Passives | Self::Pantheon | Self::Keywords => CategoryGroup::Character,
            Self::Atlas
            | Self::Monsters
            | Self::Reference(
                ReferenceCategory::Maps
                | ReferenceCategory::Areas
                | ReferenceCategory::Quests
                | ReferenceCategory::Monsters
                | ReferenceCategory::Shrines,
            ) => CategoryGroup::World,
            Self::Reference(
                ReferenceCategory::Expedition
                | ReferenceCategory::Heist
                | ReferenceCategory::Sanctum
                | ReferenceCategory::TrialOfTheSekhemas
                | ReferenceCategory::TempleRooms
                | ReferenceCategory::Mercenaries,
            ) => CategoryGroup::Leagues,
            Self::Reference(ReferenceCategory::Hideouts | ReferenceCategory::Achievements) => {
                CategoryGroup::Collection
            }
        }
    }

    /// The height of the picture of an entry for a width of 1, when the card of the entry shows
    /// the picture large.
    #[must_use]
    pub const fn illustration_height(self) -> Option<f32> {
        match self {
            Self::Reference(ReferenceCategory::DivinationCards) => Some(0.72),
            Self::Reference(ReferenceCategory::Hideouts) => Some(0.544),
            _ => None,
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
            (Self::Reference(ReferenceCategory::DivinationCards), _) => {
                base("DivinationCards/DivinationCardDeck")
            }
            (Self::Reference(ReferenceCategory::Maps), _) => base("Maps/MapKeyTier16"),
            (Self::Reference(ReferenceCategory::CraftingBench), _) => section("crafting-bench"),
            (Self::Reference(ReferenceCategory::BeastRecipes), _) => {
                base("Currency/CurrencyItemisedCapturedMonster")
            }
            (Self::Runes, _) => base("SoulCores/RuneEnhanceGreater"),
            (Self::Tattoos, _) => base("Currency/AncestralTattooNgamahu1"),
            (Self::Pantheon, _) => base("MapFragments/CurrencyFragmentPantheonFlask"),
            (Self::Atlas, _) => section("atlas"),
            (Self::Reference(ReferenceCategory::Areas), _) => section("areas"),
            (Self::Reference(ReferenceCategory::Quests), _) => section("quests"),
            (Self::Reference(ReferenceCategory::Shrines), _) => section("shrines"),
            (Self::Reference(ReferenceCategory::Expedition), Game::Poe1) => {
                base("Expedition/ExpeditionLogbook")
            }
            (Self::Reference(ReferenceCategory::Expedition), Game::Poe2) => {
                base("Expedition/Expedition2Logbook")
            }
            (Self::Reference(ReferenceCategory::Heist), _) => section("heist"),
            (
                Self::Reference(ReferenceCategory::Sanctum | ReferenceCategory::TrialOfTheSekhemas),
                _,
            ) => section("sanctum"),
            (Self::Reference(ReferenceCategory::TempleRooms), Game::Poe1) => {
                picture("Incursion/Rooms/BossRoom")
            }
            (Self::Reference(ReferenceCategory::TempleRooms), Game::Poe2) => section("temple"),
            (Self::Reference(ReferenceCategory::Mercenaries), _) => {
                picture("MercenariesofTrarthus/MercClassIconDuelist")
            }
            (Self::Reference(ReferenceCategory::Hideouts), _) => section("hideouts"),
            (Self::Reference(ReferenceCategory::Achievements), _) => section("achievements"),
            (Self::Monsters | Self::Reference(ReferenceCategory::Monsters), _) => {
                section("monsters")
            }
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
            assert_eq!(
                grouped,
                DatabaseCategory::for_game(game).collect::<Vec<_>>()
            );
        }
    }
}
