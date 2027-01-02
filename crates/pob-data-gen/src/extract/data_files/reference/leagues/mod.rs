//! The mechanics of the leagues that stayed in the game.

mod expedition;
mod heist;
mod mercenaries;
mod sanctum;
mod temple;

use pob_core::Game;

use super::super::ModText;
use super::Entries;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::descriptions::csd::{StatDescriptorTable, csd_folder};
use crate::extract::mods::pools::DescribedMod;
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
    "Incursion2Rooms",
    "Stats",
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
    let descriptions = |file: &str| {
        let path = format!("{}{file}_stat_descriptions.csd", csd_folder(game));
        StatDescriptorTable::load_files(&install.files, game, &[&path])
    };
    let expedition = league.expedition(&descriptions("expedition_relic")?)?;
    let mut entries = Entries::from([(ReferenceCategory::Expedition, expedition)]);
    entries.extend(match game {
        Game::Poe1 => vec![
            (
                ReferenceCategory::Heist,
                league.heist(&descriptions("heist_equipment")?)?,
            ),
            (ReferenceCategory::Sanctum, league.sanctum()?),
            (ReferenceCategory::TempleRooms, league.temple_of_atzoatl()?),
            (ReferenceCategory::Mercenaries, league.mercenaries()?),
        ],
        Game::Poe2 => vec![
            (ReferenceCategory::TrialOfTheSekhemas, league.sanctum()?),
            (
                ReferenceCategory::TempleRooms,
                league.vaal_temple(&descriptions("map")?)?,
            ),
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
    /// The modifier `row`. Each league has its own file of descriptions.
    fn describe(
        &self,
        row: Row<'_>,
        descriptions: &StatDescriptorTable,
    ) -> Result<DescribedMod, String> {
        let extractor = &self.mods.extractor;
        extractor.describe_row(self.game, row.index(), descriptions)
    }
}
