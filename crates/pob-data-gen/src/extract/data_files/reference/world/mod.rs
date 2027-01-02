//! The world of the game: its areas, quests, monsters, and shrines.

mod areas;
mod monsters;
mod quests;
mod shrines;
#[cfg(test)]
mod tests;

use pob_core::Game;

use super::super::ModText;
use super::Entries;
use crate::assets::game_files::OpenInstall;
use crate::extract::monsters::SpawnIndex;
use crate::extract::skills::dat::Dat;
use crate::extract::tables::read_table_prefix;
use crate::reference::ReferenceCategory;

/// The tables that the entries of both games need.
const TABLES: [&str; 22] = [
    "ActiveSkills",
    "BaseItemTypes",
    "BuffDefinitions",
    "BuffTemplates",
    "ClientStrings",
    "GrantedEffects",
    "Mods",
    "MonsterCategories",
    "MonsterPackEntries",
    "MonsterPacks",
    "MonsterResistances",
    "MonsterTypes",
    "MonsterVarieties",
    "Quest",
    "QuestRewardOffers",
    "QuestRewards",
    "QuestStates",
    "QuestType",
    "Shrines",
    "Stats",
    "Tags",
    "WorldAreas",
];

/// The entries of each category about the world of `install`.
pub(super) fn extract(install: &OpenInstall, mods: &ModText) -> Result<Entries, String> {
    let game = install.game;
    let mut tables = TABLES.to_vec();
    tables.extend(match game {
        Game::Poe1 => ["Maps", "Characters"],
        Game::Poe2 => ["EndGameMaps", "Characters"],
    });
    let tables = tables.into_iter().map(|name| (name, usize::MAX));
    // The layouts of `PoE` 2 have more columns than these tables. Only the first ones are needed.
    let tables = tables
        .chain([("BuffVisuals", 2), ("Rarity", 1)])
        .map(|(name, columns)| {
            let (files, schema) = (&install.files, &install.schema);
            let table = read_table_prefix(files, schema, game, name, columns)?;
            Ok((name, table))
        });
    let dat = Dat::from_tables(tables.collect::<Result<_, String>>()?);
    let monsters = monsters::Monsters::load(game, &dat, &SpawnIndex::build(game, &dat)?)?;
    Ok(Entries::from([
        (
            ReferenceCategory::Areas,
            areas::areas(game, &dat, mods, &monsters)?,
        ),
        (ReferenceCategory::Quests, quests::quests(game, &dat)?),
        (ReferenceCategory::Shrines, shrines::shrines(&dat, mods)?),
        (ReferenceCategory::Monsters, monsters.into_entries()),
    ]))
}

/// Whether the developers use `name` only for a test, or no longer.
fn is_unused(name: &str) -> bool {
    name.is_empty()
        || name.starts_with(['[', '<', '('])
        || ["DNT", "UNUSED", "Not a real"]
            .iter()
            .any(|mark| name.contains(mark))
}

/// Adds `item` to `items` when it is new.
fn add_new<T: PartialEq>(items: &mut Vec<T>, item: T) {
    if !items.contains(&item) {
        items.push(item);
    }
}
