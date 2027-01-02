//! Minion definitions from upstream `Data/Minions.lua` and `Data/Spectres.lua`.

use std::collections::BTreeMap;

use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::constants::StatModTemplate;

/// Stats of a monster that a player tames as a companion (`PoE` 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionDef {
    /// Base fire resistance.
    pub fire_resist: f64,
    /// Base cold resistance.
    pub cold_resist: f64,
    /// Base lightning resistance.
    pub lightning_resist: f64,
    /// Base chaos resistance.
    pub chaos_resist: f64,
    /// Reserved Spirit in percent.
    pub reservation: f64,
}

/// Category of a monster that the player can raise or tame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonsterCategory {
    /// Beasts.
    Beast,
    /// Constructs.
    Construct,
    /// Demons.
    Demon,
    /// Eldritch monsters (`PoE` 1).
    Eldritch,
    /// Humanoids.
    Humanoid,
    /// Undead.
    Undead,
}

impl MonsterCategory {
    /// Every category, in the order of their names.
    pub const ALL: [Self; 6] = [
        Self::Beast,
        Self::Construct,
        Self::Demon,
        Self::Eldritch,
        Self::Humanoid,
        Self::Undead,
    ];
}

/// A monster that the player can raise as a specter or, if it is a beast, tame as a companion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonsterDef {
    /// Category of the monster.
    pub category: MonsterCategory,
    /// Areas that have the monster.
    pub spawn_locations: Vec<String>,
    /// True for a monster that upstream recommends as a specter.
    #[serde(rename = "recommended_spectre")]
    pub recommended_specter: bool,
    /// True for a monster that upstream recommends as a companion (`PoE` 2).
    pub recommended_beast: bool,
    /// True for a corpse that players trade (`PoE` 1).
    #[serde(rename = "itemised_corpse")]
    pub itemized_corpse: bool,
}

/// Base stats of one minion type. Multipliers apply to the monster tables of the minion level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MinionDef {
    /// Display name.
    pub name: String,
    /// Multiplier of the monster life table.
    pub life: f64,
    /// Share of life converted to energy shield, as a fraction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_shield: Option<f64>,
    /// Multiplier of the monster armor table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "armour")]
    pub armor: Option<f64>,
    /// Multiplier of the monster evasion table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evasion: Option<f64>,
    /// Base fire resistance.
    pub fire_resist: f64,
    /// Base cold resistance.
    pub cold_resist: f64,
    /// Base lightning resistance.
    pub lightning_resist: f64,
    /// Base chaos resistance.
    pub chaos_resist: f64,
    /// Multiplier of the monster damage table.
    pub damage: f64,
    /// Spread of the base damage around its average, as a fraction.
    pub damage_spread: f64,
    /// Base attack time in seconds.
    pub attack_time: f64,
    /// Range of the attacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_range: Option<f64>,
    /// Base movement speed in tenths of a meter per second (`baseMovementSpeed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_movement_speed: Option<f64>,
    /// Type of the main hand weapon, for example `Bow`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_type: Option<String>,
    /// True when the base damage does not scale with the attack time.
    pub base_damage_ignores_attack_speed: bool,
    /// Base critical hit chance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crit_chance: Option<f64>,
    /// True for minions that fight for the enemy.
    pub hostile: bool,
    /// Stat that limits the number of these minions, for example `ActiveSkeletonLimit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<String>,
    /// Life table of the monster, if it is not the one of its kind (`PoE` 1): `AltLife1` or
    /// `AltLife2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_scaling: Option<String>,
    /// Share of the attack damage that the monster loses, and of attack speed that it gains
    /// (`PoE` 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_fixup: Option<f64>,
    /// Tags of the monster that rules read, for example `beast` (`PoE` 1).
    pub monster_tags: Vec<String>,
    /// Flat Spirit that the minion reserves as a specter (`PoE` 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "spectre_reservation")]
    pub specter_reservation: Option<f64>,
    /// Stats of the minion as a companion. `None` in `PoE` 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion: Option<CompanionDef>,
    /// The monster that the player raises or tames. `None` for a minion that a skill names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monster: Option<MonsterDef>,
    /// Granted effect ids of the minion skills.
    pub skill_list: Vec<String>,
    /// Fixed modifiers of the minion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mod_list: Vec<StatModTemplate>,
}

/// Checks that every minion of `PoE` 2 has the stats of a specter and of a companion.
pub(super) fn check_minions(
    game: Game,
    minions: &BTreeMap<String, MinionDef>,
) -> Result<(), String> {
    if game == Game::Poe1 {
        return Ok(());
    }
    for (id, minion) in minions {
        for (stat, missing) in [
            ("spectre_reservation", minion.specter_reservation.is_none()),
            ("companion", minion.companion.is_none()),
        ] {
            if missing {
                return Err(format!("minion {id} has no {stat}"));
            }
        }
    }
    Ok(())
}
