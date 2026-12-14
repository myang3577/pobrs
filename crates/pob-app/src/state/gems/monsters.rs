//! The libraries of monsters that the player raises as spectres or tames as companions
//! (`Build.lua`, `OpenSpectreLibrary`).

use pob_core::Game;
use pob_core::build_xml::BuildMeta;
use pob_data_gen::constants::GameConstants;
use pob_data_gen::game_data::{GameDataBundle, MinionDef, MonsterCategory};
use serde::{Deserialize, Serialize};

use crate::state::AppState;
use crate::{AppError, GameBundle};

/// Maximum gem level shown in `PoE` 1 (`RaiseSpectre` levels 1..=40).
const POE1_MAX_GEM_LEVEL: u32 = 40;
/// Maximum gem level shown in `PoE` 2 (`min(gemLevel * 2, 100)` reaches 100 at level 50).
const POE2_MAX_GEM_LEVEL: u32 = 50;
/// Maximum level in upstream monster stat tables.
const MAX_MONSTER_LEVEL: u32 = 100;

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

/// Base monster stats for one gem level in the Monster Library stats panel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MonsterLevelBase {
    /// Base life (`monsterLifeTable` in `PoE` 1, `monsterAllyLifeTable` in `PoE` 2).
    pub life: f64,
    /// Base armour (`monsterArmourTable`).
    pub armour: f64,
    /// Base evasion (`monsterEvasionTable`).
    pub evasion: f64,
}

/// Monsters offered by a library and the per-gem-level base tables for the stats panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MonsterLibraryCatalog {
    /// Monsters offered by the library, sorted by name, then id.
    pub monsters: Vec<MonsterOption>,
    /// Base monster stats indexed by `gem_level - 1`.
    pub level_tables: Vec<MonsterLevelBase>,
    /// `EnergyShieldRatioOfLife` percentage in `PoE` 1 (`40.0`); `100.0` in `PoE` 2.
    pub es_ratio: f64,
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
    /// Display names of the monster's skills, for searching by skill.
    pub skill_names: Vec<String>,
    /// Whether upstream recommends the monster.
    pub recommended: bool,
    /// Whether players trade the corpse (`PoE` 1).
    pub itemised_corpse: bool,
    /// Base life multiplier.
    pub life: f64,
    /// Energy shield fraction (`energyShield`), if any.
    pub energy_shield: Option<f64>,
    /// Armour modifier (`armour`), if any.
    pub armour: Option<f64>,
    /// Evasion modifier (`evasion`), if any.
    pub evasion: Option<f64>,
    /// Base damage multiplier.
    pub damage: f64,
    /// Base attack time in seconds.
    pub attack_time: f64,
    /// Base movement speed in tenths of a metre per second (`baseMovementSpeed`), if exported.
    pub base_movement_speed: Option<f64>,
    /// Base attack block chance from `mod_list`.
    pub block_chance: f64,
    /// Base spell block chance from `mod_list` (`PoE` 1).
    pub spell_block_chance: f64,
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
    /// Flat Spirit reserved as a spectre (`PoE` 2).
    pub spectre_reservation: Option<f64>,
    /// Percent Spirit reserved as a companion (`PoE` 2).
    pub companion_reservation: Option<f64>,
}

fn block_chances(minion: &MinionDef) -> (f64, f64) {
    let mut block = 0.0;
    let mut spell_block = 0.0;
    for template in &minion.mod_list {
        if template.name == "BlockChance"
            && let Some(val) = template.value.as_f64()
        {
            block = val;
        } else if template.name == "SpellBlockChance"
            && let Some(val) = template.value.as_f64()
        {
            spell_block = val;
        }
    }
    (block, spell_block)
}

fn skill_names(data: &GameDataBundle, minion: &MinionDef) -> Vec<String> {
    minion
        .skill_list
        .iter()
        .filter_map(|skill_id| data.skill_by_id(skill_id).map(|skill| skill.name.clone()))
        .collect()
}

impl MonsterOption {
    /// The monster `minion` in `library`. `None` when the library does not offer it.
    fn new(
        id: &str,
        minion: &MinionDef,
        data: &GameDataBundle,
        library: MonsterLibrary,
    ) -> Option<Self> {
        let monster = minion.monster.as_ref()?;
        let (block_chance, spell_block_chance) = block_chances(minion);
        let mut option = Self {
            id: id.to_owned(),
            name: minion.name.clone(),
            category: monster.category,
            spawn_locations: monster.spawn_locations.clone(),
            skill_names: skill_names(data, minion),
            recommended: monster.recommended_spectre,
            itemised_corpse: monster.itemised_corpse,
            life: minion.life,
            energy_shield: minion.energy_shield,
            armour: minion.armour,
            evasion: minion.evasion,
            damage: minion.damage,
            attack_time: minion.attack_time,
            base_movement_speed: minion.base_movement_speed,
            block_chance,
            spell_block_chance,
            fire_resist: minion.fire_resist,
            cold_resist: minion.cold_resist,
            lightning_resist: minion.lightning_resist,
            chaos_resist: minion.chaos_resist,
            reservation: minion.spectre_reservation,
            spectre_reservation: minion.spectre_reservation,
            companion_reservation: minion.companion.map(|companion| companion.reservation),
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

fn poe1_spectre_level(bundle: &GameBundle, gem_level: u32) -> u32 {
    if let Some(skill) = bundle.data.skill_by_id("RaiseSpectre")
        && let Some(stat_set) = skill.stat_sets.first()
        && let Some(stat_idx) = stat_set
            .stat_keys
            .iter()
            .position(|key| key == "raised_spectre_level")
        && let Some(level_def) = stat_set
            .levels
            .iter()
            .find(|entry| entry.level == gem_level)
        && let Some(&value) = level_def.values.get(stat_idx)
    {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "raised_spectre_level is clamped to 1..=100"
        )]
        return value.round().clamp(1.0, f64::from(MAX_MONSTER_LEVEL)) as u32;
    }
    gem_level.clamp(1, MAX_MONSTER_LEVEL)
}

fn level_tables_and_es_ratio(bundle: &GameBundle) -> (Vec<MonsterLevelBase>, f64) {
    match &bundle.constants {
        GameConstants::Poe1(constants) => {
            let tables = &constants.monster_tables;
            let entries = (1..=POE1_MAX_GEM_LEVEL)
                .map(|gem_level| {
                    let level = poe1_spectre_level(bundle, gem_level);
                    MonsterLevelBase {
                        life: tables.life.at_level(level),
                        armour: tables.armour.at_level(level),
                        evasion: tables.evasion.at_level(level),
                    }
                })
                .collect();
            (
                entries,
                constants.game_constants.energy_shield_ratio_of_life,
            )
        }
        GameConstants::Poe2(constants) => {
            let tables = &constants.monster_tables;
            let entries = (1..=POE2_MAX_GEM_LEVEL)
                .map(|gem_level| {
                    let level = gem_level.saturating_mul(2).min(MAX_MONSTER_LEVEL);
                    MonsterLevelBase {
                        life: tables.ally_life.at_level(level),
                        armour: tables.armour.at_level(level),
                        evasion: tables.evasion.at_level(level),
                    }
                })
                .collect();
            (entries, 100.0)
        }
    }
}

impl AppState {
    /// Lists the monsters that `library` offers and the per-gem-level base stat tables.
    /// Returns an empty catalog when no data of the game is loaded.
    #[must_use]
    pub fn list_monsters(&self, game: Game, library: MonsterLibrary) -> MonsterLibraryCatalog {
        let Some(bundle) = self.bundle(game) else {
            return MonsterLibraryCatalog::default();
        };
        let mut monsters: Vec<_> = bundle
            .data
            .minions
            .iter()
            .filter_map(|(id, minion)| MonsterOption::new(id, minion, &bundle.data, library))
            .collect();
        monsters.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        let (level_tables, es_ratio) = level_tables_and_es_ratio(bundle);
        MonsterLibraryCatalog {
            monsters,
            level_tables,
            es_ratio,
        }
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
                let offered = data.data.minions.get(&id).is_some_and(|minion| {
                    MonsterOption::new(&id, minion, &data.data, library).is_some()
                });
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
