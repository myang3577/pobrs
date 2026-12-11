//! Internal versioned schema for upstream `Data/Misc.lua` constants and `Data/SkillStatMap.lua`.
//!
//! The JSON bundle is produced by `tools/data-gen/export_constants.sh` from pinned upstream `PoB`
//! data.

mod high_precision;
mod monster_table;
mod poe1;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_core::mod_db::{ModType, StoreState};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use high_precision::{HighPrecisionMod, register_high_precision_mods};
pub use monster_table::MonsterTable;
pub use poe1::{
    Poe1Constants, Poe1MiscConstants, Poe1MonsterConstants, Poe1MonsterTables, Poe1SkillDamage,
};

/// Tag attached to a [`StatModTemplate`], such as `Condition`, `Multiplier`, or `SkillType`.
///
/// Fields other than `type` depend on the tag type. `SkillType` values are skill type names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatTag {
    /// Upstream tag type name.
    #[serde(rename = "type")]
    pub tag_type: String,
    /// All other tag fields, for example `var`, `stat`, `div`, or `skillType`.
    #[serde(flatten)]
    pub fields: BTreeMap<String, Value>,
}

/// Modifier created from a skill stat value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatModTemplate {
    /// Modifier name, such as `Damage` or `SkillData`.
    pub name: String,
    /// Modifier type, such as `BASE`, `INC`, `MORE`, `FLAG`, or `LIST`.
    pub mod_type: String,
    /// Fixed value. `null` means the scaled stat value fills it in at use time. A `LIST` value is
    /// an object, and its `value` or nested `mod` field takes the scaled stat value.
    pub value: Value,
    /// Upstream `ModFlag` bit set.
    pub flags: u32,
    /// Upstream `KeywordFlag` bit set.
    pub keyword_flags: u32,
    /// Conditions on the modifier.
    pub tags: Vec<StatTag>,
}

/// Modifiers that share their own scaling inside a [`SkillStatMapping`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatModGroup {
    /// Modifiers in the group.
    pub mods: Vec<StatModTemplate>,
    /// Divisor of the stat value.
    pub div: Option<f64>,
    /// Multiplier of the stat value.
    pub mult: Option<f64>,
    /// Fixed value that replaces the stat value.
    pub value: Option<f64>,
    /// Constant added after scaling.
    pub base: Option<f64>,
}

/// Mapping from one skill stat id to modifiers.
///
/// The value of a modifier is `value`, or else `stat * mult / div + base`. Mods use the values of
/// the mapping. Groups use their own values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillStatMapping {
    /// Modifiers scaled by the values of the mapping.
    pub mods: Vec<StatModTemplate>,
    /// Modifier groups with their own scaling.
    pub groups: Vec<StatModGroup>,
    /// Divisor of the stat value.
    pub div: Option<f64>,
    /// Multiplier of the stat value.
    pub mult: Option<f64>,
    /// Fixed value that replaces the stat value.
    pub value: Option<f64>,
    /// Constant added after scaling.
    pub base: Option<f64>,
    /// Skill flag set when the stat is present.
    pub skill_flag: Option<String>,
}

impl SkillStatMapping {
    /// Returns the value that scales the mods of the mapping for a given stat value.
    #[must_use]
    pub fn scaled_value(&self, stat_value: f64) -> f64 {
        scale(self.value, self.mult, self.div, self.base, stat_value)
    }
}

impl StatModGroup {
    /// Returns the value that scales the mods of the group for a given stat value.
    #[must_use]
    pub fn scaled_value(&self, stat_value: f64) -> f64 {
        scale(self.value, self.mult, self.div, self.base, stat_value)
    }
}

fn scale(
    value: Option<f64>,
    mult: Option<f64>,
    div: Option<f64>,
    base: Option<f64>,
    stat_value: f64,
) -> f64 {
    value.unwrap_or_else(|| {
        stat_value * mult.unwrap_or(1.0) / div.unwrap_or(1.0) + base.unwrap_or(0.0)
    })
}

/// Entry of upstream `data.highPrecisionMods`: a modifier that keeps extra decimal places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighPrecisionModEntry {
    /// Modifier name, such as `CritChance`.
    pub name: String,
    /// Modifier type name, such as `BASE`.
    pub mod_type: String,
    /// Number of decimal places kept.
    pub precision: u32,
}

/// Character, monster, and skill stat constants for one game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameConstantsBundle {
    /// Game the data belongs to.
    pub game: Game,
    /// Upstream commit the bundle was exported from.
    pub upstream_commit: String,
    /// Player character stat constants. Boolean constants are 1 or 0.
    pub character_constants: BTreeMap<String, f64>,
    /// General game constants.
    pub game_constants: BTreeMap<String, f64>,
    /// Monster stat constants.
    pub monster_constants: BTreeMap<String, f64>,
    /// Per-level tables, such as `monsterLifeTable`. Index 0 holds level 1.
    pub monster_tables: BTreeMap<String, Vec<f64>>,
    /// Skill stat id to modifier mapping.
    pub skill_stat_map: BTreeMap<String, SkillStatMapping>,
    /// Numeric entries of upstream `data.misc`, such as `ResistFloor` or `MaxEnemyLevel`.
    #[serde(default)]
    pub misc_constants: BTreeMap<String, f64>,
    /// Entries of upstream `data.highPrecisionMods`, sorted by name and type.
    #[serde(default)]
    pub high_precision_mods: Vec<HighPrecisionModEntry>,
}

/// The constants of one game.
#[derive(Debug, Clone, PartialEq)]
pub enum GameConstants {
    /// `PoE` 1.
    Poe1(Box<Poe1Constants>),
    /// `PoE` 2.
    Poe2(GameConstantsBundle),
}

impl GameConstants {
    /// Loads the constants of `game` from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns a message if the file cannot be read, lacks a constant, or belongs to another
    /// game.
    pub fn from_path(game: Game, path: &Path) -> Result<Self, String> {
        let bytes =
            fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let invalid = |err| format!("invalid constants in {}: {err}", path.display());
        let (constants, actual) = match game {
            Game::Poe1 => {
                let constants: Box<Poe1Constants> =
                    serde_json::from_slice(&bytes).map_err(invalid)?;
                let actual = constants.game;
                (Self::Poe1(constants), actual)
            }
            Game::Poe2 => {
                let constants: GameConstantsBundle =
                    serde_json::from_slice(&bytes).map_err(invalid)?;
                let actual = constants.game;
                (Self::Poe2(constants), actual)
            }
        };
        if actual != game {
            return Err(format!(
                "{} contains {actual} constants, not {game} constants",
                path.display()
            ));
        }
        Ok(constants)
    }
}

impl GameConstantsBundle {
    /// Loads and validates a constants bundle from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns a message if the file cannot be read, is not valid bundle JSON, or has an empty
    /// per-level table.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let bytes =
            fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let bundle: Self = serde_json::from_slice(&bytes)
            .map_err(|err| format!("invalid constants in {}: {err}", path.display()))?;
        if let Some((name, _)) = bundle.monster_tables.iter().find(|(_, t)| t.is_empty()) {
            return Err(format!("table {name} is empty in {}", path.display()));
        }
        Ok(bundle)
    }

    /// Returns the player character constant with the given stat id.
    #[must_use]
    pub fn character_const(&self, stat: &str) -> Option<f64> {
        self.character_constants.get(stat).copied()
    }

    /// Returns the numeric `data.misc` constant with the given name.
    #[must_use]
    pub fn misc_const(&self, name: &str) -> Option<f64> {
        self.misc_constants.get(name).copied()
    }

    /// Registers every `data.highPrecisionMods` entry in `state`.
    ///
    /// # Errors
    ///
    /// Returns a message if an entry has an unknown modifier type or a precision that is too large.
    pub fn register_high_precision_mods(&self, state: &mut StoreState<'_>) -> Result<(), String> {
        for entry in &self.high_precision_mods {
            let mod_type = ModType::from_pob_name(&entry.mod_type)
                .ok_or_else(|| format!("unknown mod type {} on {}", entry.mod_type, entry.name))?;
            let places = i32::try_from(entry.precision)
                .map_err(|_| format!("precision of {} is too large", entry.name))?;
            state.set_high_precision_mod(&entry.name, mod_type, places);
        }
        Ok(())
    }

    /// Returns the value of a per-level table at a character or monster level.
    ///
    /// Levels start at 1. Level 0 uses level 1, and levels past the end use the last entry.
    /// Returns `None` if the table does not exist.
    #[must_use]
    pub fn monster_stat_at_level(&self, table: &str, level: u32) -> Option<f64> {
        let values = self.monster_tables.get(table)?;
        let index = usize::try_from(level.saturating_sub(1)).unwrap_or(usize::MAX);
        values.get(index).or_else(|| values.last()).copied()
    }

    /// Returns the mapping for a skill stat id.
    #[must_use]
    pub fn skill_stat(&self, stat: &str) -> Option<&SkillStatMapping> {
        self.skill_stat_map.get(stat)
    }
}
