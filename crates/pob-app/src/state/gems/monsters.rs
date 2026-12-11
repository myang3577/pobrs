//! The libraries of monsters that the player raises as spectres or tames as companions
//! (`Build.lua`, `OpenSpectreLibrary`).

use pob_core::Game;
use pob_core::build_xml::BuildMeta;
use pob_data_gen::game_data::{MinionDef, MonsterCategory};
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::state::AppState;

/// A list of monsters of a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonsterLibrary {
    /// Monsters that the player raises as spectres.
    Spectres,
    /// Beasts that the player tames as companions (`PoE` 2).
    Beasts,
}

impl MonsterLibrary {
    const fn list_mut(self, meta: &mut BuildMeta) -> &mut Vec<String> {
        match self {
            Self::Spectres => &mut meta.spectres,
            Self::Beasts => &mut meta.beast_companions,
        }
    }
}

/// A monster that a library offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterOption {
    /// Minion type ID.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Category of the monster.
    pub category: MonsterCategory,
    /// Areas that have the monster.
    pub spawn_locations: Vec<String>,
    /// Whether upstream recommends the monster.
    pub recommended: bool,
    /// Whether players trade the corpse (`PoE` 1).
    pub itemised_corpse: bool,
    /// Base fire resistance.
    pub fire_resist: f64,
    /// Base cold resistance.
    pub cold_resist: f64,
    /// Base lightning resistance.
    pub lightning_resist: f64,
    /// Base chaos resistance.
    pub chaos_resist: f64,
    /// Reserved Spirit (`PoE` 2): flat for a spectre, in percent for a companion.
    pub reservation: Option<f64>,
}

impl MonsterOption {
    /// The monster `minion` in `library`. `None` when the library does not offer it.
    fn new(id: &str, minion: &MinionDef, library: MonsterLibrary) -> Option<Self> {
        let monster = minion.monster.as_ref()?;
        let mut option = Self {
            id: id.to_owned(),
            name: minion.name.clone(),
            category: monster.category,
            spawn_locations: monster.spawn_locations.clone(),
            recommended: monster.recommended_spectre,
            itemised_corpse: monster.itemised_corpse,
            fire_resist: minion.fire_resist,
            cold_resist: minion.cold_resist,
            lightning_resist: minion.lightning_resist,
            chaos_resist: minion.chaos_resist,
            reservation: minion.spectre_reservation,
        };
        if library == MonsterLibrary::Beasts {
            let companion = minion
                .companion
                .filter(|_| monster.category == MonsterCategory::Beast)?;
            option.recommended = monster.recommended_beast;
            option.fire_resist = companion.fire_resist;
            option.cold_resist = companion.cold_resist;
            option.lightning_resist = companion.lightning_resist;
            option.chaos_resist = companion.chaos_resist;
            option.reservation = Some(companion.reservation);
        }
        Some(option)
    }
}

impl AppState {
    /// Lists the monsters that `library` offers, sorted by name, then id. The list is empty when
    /// no data of the game is loaded.
    #[must_use]
    pub fn list_monsters(&self, game: Game, library: MonsterLibrary) -> Vec<MonsterOption> {
        let Some(bundle) = self.bundle(game) else {
            return Vec::new();
        };
        let mut monsters: Vec<_> = bundle
            .data
            .minions
            .iter()
            .filter_map(|(id, minion)| MonsterOption::new(id, minion, library))
            .collect();
        monsters.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        monsters
    }

    /// Replaces the monsters of a library of the active build. A monster that is twice in `ids`
    /// counts once.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the library
    /// does not offer a monster that the build does not have yet.
    pub fn set_monster_library(
        &mut self,
        library: MonsterLibrary,
        ids: Vec<String>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let data = state.active_bundle()?;
            let list = library.list_mut(&mut state.active_build_mut()?.meta);
            let mut monsters: Vec<String> = Vec::with_capacity(ids.len());
            for id in ids {
                let offered = data
                    .data
                    .minions
                    .get(&id)
                    .is_some_and(|minion| MonsterOption::new(&id, minion, library).is_some());
                if !offered && !list.contains(&id) {
                    return Err(AppError::NotFound(format!("monster '{id}'")));
                }
                if !monsters.contains(&id) {
                    monsters.push(id);
                }
            }
            *list = monsters;
            Ok(())
        })
    }
}
