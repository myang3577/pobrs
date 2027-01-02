//! The names of the pages about the entries of the database.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use pob_core::Game;
use pob_data_gen::reference::ReferenceCategory;

use super::host;
use crate::database::entries::SMALL_PASSIVE;
use crate::database::{CategoryGroup, DatabaseCategory, DatabaseEntry, EntryId};

/// The characters that the address of a page does not encode, as the wikis write their links.
const PAGE_CHARACTERS: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'_')
    .remove(b'-')
    .remove(b'.')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b',')
    .remove(b'!')
    .remove(b':')
    .remove(b'/');

/// The address of the page `name` of the wiki of `game`.
#[must_use]
pub fn wiki_url(game: Game, name: &str) -> String {
    let name = name.replace(' ', "_");
    let name = utf8_percent_encode(&name, PAGE_CHARACTERS);
    format!("https://{}/wiki/{name}", host(game))
}

/// The name of the page about a gem. The page of a `PoE` 1 support gem ends with " Support".
#[must_use]
pub fn gem_page(game: Game, name: &str, is_support: bool) -> String {
    if game == Game::Poe1 && is_support && !name.ends_with(" Support") {
        format!("{name} Support")
    } else {
        name.to_owned()
    }
}

/// The temple rooms with the name of a map or an area, which the page is about.
const MAP_NAMES: [&str; 5] = [
    "Armoury",
    "Atlas of Worlds",
    "Factory",
    "The Ebony Barracks",
    "Vault",
];

/// The names that the page about `entry` of `category` can have, the most exact one first. Empty
/// for an entry without a page.
#[must_use]
pub fn entry_pages(game: Game, category: DatabaseCategory, entry: &DatabaseEntry) -> Vec<String> {
    let name = entry.name.as_str();
    match category {
        // The name is a modifier or what a recipe does, or another page has the name of the effect,
        // the mercenary, or the achievement.
        DatabaseCategory::Modifiers
        | DatabaseCategory::Reference(
            ReferenceCategory::CraftingBench
            | ReferenceCategory::BeastRecipes
            | ReferenceCategory::Sanctum
            | ReferenceCategory::TrialOfTheSekhemas
            | ReferenceCategory::Mercenaries
            | ReferenceCategory::Achievements,
        ) => Vec::new(),
        DatabaseCategory::Reference(ReferenceCategory::TempleRooms)
            if MAP_NAMES.contains(&name) =>
        {
            Vec::new()
        }
        DatabaseCategory::Reference(ReferenceCategory::Expedition)
            if entry.kind().is_some_and(|kind| kind.starts_with("Remnant")) =>
        {
            Vec::new()
        }
        DatabaseCategory::Gems => {
            let is_support = entry.kind() == Some("Support gem");
            let page = gem_page(game, name, is_support);
            // `PoE` 2 has support gems with the name of a mechanic, such as Maim.
            let own = (is_support && game == Game::Poe2).then(|| format!("{name} (support gem)"));
            own.into_iter().chain([page]).collect()
        }
        // The forms of an item, such as the levels of an uncut gem, have one page.
        DatabaseCategory::Bases | DatabaseCategory::Reference(_) => {
            let name = name.split_once(" (").map_or(name, |(name, _)| name);
            vec![name.to_owned()]
        }
        _ => vec![name.to_owned()],
    }
}

/// The entry that the page `page` is about. Several entries can have the same name: the page is
/// about the mechanic, the passive, or the monster, not about a tattoo, a small passive, or a
/// quest.
pub fn page_entry<'a>(
    game: Game,
    page: &str,
    entries: impl Iterator<Item = (DatabaseCategory, &'a DatabaseEntry)>,
) -> Option<EntryId> {
    let rank = |category, entry: &DatabaseEntry| match category {
        DatabaseCategory::Keywords => Some(0),
        DatabaseCategory::Passives | DatabaseCategory::Atlas => {
            (entry.kind() != Some(SMALL_PASSIVE)).then_some(1)
        }
        DatabaseCategory::Tattoos => Some(3),
        // A quest or an area can have the name of its boss, and a recipe that of its item.
        DatabaseCategory::Reference(ReferenceCategory::Areas | ReferenceCategory::Quests) => {
            Some(3)
        }
        _ if category.group() == CategoryGroup::Leagues => Some(4),
        _ => Some(2),
    };
    let found = entries.filter_map(|(category, entry)| {
        let rank = rank(category, entry)?;
        let is_about = entry_pages(game, category, entry)
            .iter()
            .any(|name| name == page);
        is_about.then(|| {
            let key = entry.key.clone();
            (rank, EntryId { category, key })
        })
    });
    found.min_by_key(|(rank, _)| *rank).map(|(_, id)| id)
}
