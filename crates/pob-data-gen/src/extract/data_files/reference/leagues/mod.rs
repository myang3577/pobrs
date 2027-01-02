//! The mechanics of the leagues that stayed in the game.

mod expedition;
mod heist;
mod mercenaries;
mod sanctum;
mod temple;

use pob_core::Game;

use super::super::ModText;
use super::{Entries, lines};
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::skills::dat::{Dat, Row};
use crate::reference::ReferenceCategory;

/// The tables that the entries of both games need.
const TABLES: &[&str] = &[
    "BaseItemTypes",
    "ExpeditionFactions",
    "ExpeditionNPCs",
    "ExpeditionRelicMods",
    "Mods",
    "MonsterVarieties",
    "NPCs",
    "SanctumFloors",
    "SanctumPersistentEffectCategories",
    "SanctumPersistentEffects",
    "WorldAreas",
];
const POE1_TABLES: &[&str] = &[
    "FlavourText",
    "HeistAreas",
    "HeistContracts",
    "HeistEquipment",
    "HeistJobs",
    "HeistNPCs",
    "HeistObjectives",
    "IncursionArchitect",
    "IncursionRooms",
    "ItemClasses",
    "MercenaryAttributes",
    "MercenaryBuilds",
    "MercenaryClasses",
    "MercenarySkills",
    "MercenaryWieldableTypes",
];
const POE2_TABLES: &[&str] = &[
    "Expedition2Recipes",
    "Expedition2Runes",
    "Incursion2Crafting",
    "Incursion2Medallions",
    "Incursion2RoomPerLevel",
];

/// The entries of each category about a league of `install`.
pub(super) fn extract(install: &OpenInstall, mods: &ModText) -> Result<Entries, String> {
    let game = install.game;
    let more = match game {
        Game::Poe1 => POE1_TABLES,
        Game::Poe2 => POE2_TABLES,
    };
    let tables = TABLES.iter().chain(more);
    let tables = tables.map(|&name| Ok((name, read_table(install, name)?)));
    let dat = Dat::from_tables(tables.collect::<Result<_, String>>()?);
    let league = League { game, dat, mods };
    let mut entries = Entries::from([(ReferenceCategory::Expedition, league.expedition()?)]);
    entries.extend(match game {
        Game::Poe1 => vec![
            (ReferenceCategory::Heist, league.heist()?),
            (ReferenceCategory::Sanctum, league.sanctum()?),
            (ReferenceCategory::TempleRooms, league.temple_of_atzoatl()?),
            (ReferenceCategory::Mercenaries, league.mercenaries()?),
        ],
        Game::Poe2 => vec![
            (ReferenceCategory::TrialOfTheSekhemas, league.sanctum()?),
            (ReferenceCategory::TempleRooms, league.vaal_temple()?),
        ],
    });
    Ok(entries)
}

/// The tables of a game with the leagues.
struct League<'a> {
    game: Game,
    dat: Dat,
    mods: &'a ModText,
}

impl League<'_> {
    /// The lines of the modifier `row`.
    fn mod_lines(&self, row: Row<'_>) -> Result<Vec<String>, String> {
        let described = self.mods.describe(self.game, row.index())?;
        Ok(lines(&described.lines.join("\n")))
    }
}
