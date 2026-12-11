//! Minion definitions from upstream `Data/Minions.lua`.

use serde::{Deserialize, Serialize};

use crate::constants::StatModTemplate;

/// Base stats of one minion type. Multipliers apply to the monster tables of the minion level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MinionDef {
    /// Display name.
    pub name: String,
    /// Multiplier of the monster life table.
    pub life: f64,
    /// Share of life converted to energy shield, as a fraction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_shield: Option<f64>,
    /// Multiplier of the monster armour table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armour: Option<f64>,
    /// Multiplier of the monster evasion table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evasion: Option<f64>,
    /// Base fire resistance.
    #[serde(default)]
    pub fire_resist: f64,
    /// Base cold resistance.
    #[serde(default)]
    pub cold_resist: f64,
    /// Base lightning resistance.
    #[serde(default)]
    pub lightning_resist: f64,
    /// Base chaos resistance.
    #[serde(default)]
    pub chaos_resist: f64,
    /// Multiplier of the monster damage table.
    pub damage: f64,
    /// Spread of the base damage around its average, as a fraction.
    #[serde(default)]
    pub damage_spread: f64,
    /// Base attack time in seconds.
    pub attack_time: f64,
    /// True when the base damage does not scale with the attack time.
    #[serde(default)]
    pub base_damage_ignores_attack_speed: bool,
    /// Base critical hit chance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crit_chance: Option<f64>,
    /// True for minions that fight for the enemy.
    #[serde(default)]
    pub hostile: bool,
    /// Stat that limits the number of these minions, for example `ActiveSkeletonLimit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<String>,
    /// Granted effect ids of the minion skills.
    #[serde(default)]
    pub skill_list: Vec<String>,
    /// Fixed modifiers of the minion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mod_list: Vec<StatModTemplate>,
}
