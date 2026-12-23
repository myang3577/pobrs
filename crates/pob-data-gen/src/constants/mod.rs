//! Internal versioned schema for upstream `Data/Misc.lua` constants, `Data/SkillStatMap.lua`, and
//! the character classes of the client `Characters` table.
//!
//! `pob-data-gen export-constants` writes the JSON file from the game files and `data-src`.

mod characters;
mod formatted;
mod high_precision;
mod map_levels;
mod monster_table;
mod poe1;
mod poe1_character;
mod poe2;
mod pvp;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use characters::{CharacterClass, CharacterClasses};
pub use formatted::FormattedTemplate;
pub use high_precision::{HighPrecisionMod, register_high_precision_mods};
pub use map_levels::{LevelMultipliers, MapLevelMultipliers};
pub use monster_table::MonsterTable;
pub use poe1::{
    Poe1BossStats, Poe1Constants, Poe1GameConstants, Poe1MiscConstants, Poe1MonsterConstants,
    Poe1MonsterTables,
};
pub use poe1_character::Poe1CharacterConstants;
pub use poe2::{
    BearFormStats, Poe2CharacterConstants, Poe2Constants, Poe2GameConstants,
    Poe2MinionIntrinsicStats, Poe2MiscConstants, Poe2MonsterConstants, Poe2MonsterTables,
    Poe2ShapeshiftForms, WolfFormStats, WyvernFormStats,
};
pub use pvp::PvpConstants;

/// Tag attached to a [`StatModTemplate`], such as `Condition`, `Multiplier`, or `SkillType`.
///
/// Fields other than `type` depend on the tag type. `SkillType` values are skill type names. A
/// `SkillType` tag without a skill type does not load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawStatTag")]
pub struct StatTag {
    /// Upstream tag type name.
    #[serde(rename = "type")]
    pub tag_type: String,
    /// All other tag fields, for example `var`, `stat`, `div`, or `skillType`.
    #[serde(flatten)]
    pub fields: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct RawStatTag {
    #[serde(rename = "type")]
    tag_type: String,
    #[serde(flatten)]
    fields: BTreeMap<String, Value>,
}

impl TryFrom<RawStatTag> for StatTag {
    type Error = String;

    fn try_from(RawStatTag { tag_type, fields }: RawStatTag) -> Result<Self, String> {
        if tag_type == "SkillType" && !has_skill_type(&fields) {
            let fields = Value::from_iter(fields);
            return Err(format!("a SkillType tag has no valid skill type: {fields}"));
        }
        Ok(Self { tag_type, fields })
    }
}

/// Whether the fields of a `SkillType` tag name one skill type, or a list of them.
fn has_skill_type(fields: &BTreeMap<String, Value>) -> bool {
    let is_name = |value: &Value| value.as_str().is_some_and(|name| !name.is_empty());
    match (fields.get("skillType"), fields.get("skillTypeList")) {
        (Some(name), None) => is_name(name),
        (None, Some(Value::Array(names))) => !names.is_empty() && names.iter().all(is_name),
        _ => false,
    }
}

/// Modifier created from a skill stat value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
    /// Ailment that can use the skill's simulated hit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fake_hit_ailment: Option<String>,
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

/// The constants of one game.
#[derive(Debug, Clone, PartialEq)]
pub enum GameConstants {
    /// `PoE` 1.
    Poe1(Box<Poe1Constants>),
    /// `PoE` 2.
    Poe2(Box<Poe2Constants>),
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
                let constants: Box<Poe2Constants> =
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

    /// Game of the constants.
    #[must_use]
    pub const fn game(&self) -> Game {
        match self {
            Self::Poe1(_) => Game::Poe1,
            Self::Poe2(_) => Game::Poe2,
        }
    }

    /// Gold cost of an ascendancy point refund, in passive point refunds (client
    /// `GameConstants.AscendancyRespecCost`).
    #[must_use]
    pub fn ascendancy_respec_cost(&self) -> u32 {
        match self {
            Self::Poe1(constants) => constants.game_constants.ascendancy_respec_cost,
            Self::Poe2(constants) => constants.game_constants.ascendancy_respec_cost,
        }
    }

    /// Highest ratio of a stat to its value before an item change, for the trade search
    /// (`data.misc.maxStatIncrease`).
    #[must_use]
    pub fn max_stat_increase(&self) -> f64 {
        match self {
            Self::Poe1(constants) => constants.misc.max_stat_increase,
            Self::Poe2(constants) => constants.misc.max_stat_increase,
        }
    }

    /// Gold that the refund of one passive point costs at character `level` (upstream
    /// `data.goldRespecPrices[characterLevel]`). A level outside the table uses its nearest end.
    #[must_use]
    pub fn gold_respec_price(&self, level: u32) -> u32 {
        let prices = match self {
            Self::Poe1(constants) => &constants.gold_respec_prices,
            Self::Poe2(constants) => &constants.gold_respec_prices,
        };
        let index = usize::try_from(level.saturating_sub(1)).unwrap_or(usize::MAX);
        prices
            .get(index)
            .or_else(|| prices.last())
            .copied()
            .unwrap_or(0)
    }
}
