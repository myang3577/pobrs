//! A level of a skill or of a stat set, and the level values that the game's level rows give.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::dat::Row;
use super::lua::num;

/// One entry of a skill's or a stat set's `levels`.
#[derive(Clone, Default)]
pub(super) struct SkillLevel {
    pub(super) level: f64,
    pub(super) values: Vec<f64>,
    pub(super) extra: BTreeMap<String, f64>,
    pub(super) interpolation: Vec<f64>,
    pub(super) actor_level: Option<f64>,
    pub(super) cost: BTreeMap<String, f64>,
}

/// The parts of a level line, in the order of one of the export's level writers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LevelPart {
    Values,
    Extra,
    Interpolation,
    ActorLevel,
    Cost,
}

impl SkillLevel {
    /// Writes `<indent>[<level>] = { ... },` with the parts in `order`.
    pub(super) fn write(&self, out: &mut String, indent: &str, order: &[LevelPart]) {
        let _ = write!(out, "{indent}[{}] = {{ ", num(self.level));
        for part in order {
            match part {
                LevelPart::Values => write_numbers(out, &self.values),
                LevelPart::Extra => write_fields(out, &self.extra),
                LevelPart::Interpolation => {
                    if !self.interpolation.is_empty() {
                        out.push_str("statInterpolation = { ");
                        write_numbers(out, &self.interpolation);
                        out.push_str("}, ");
                    }
                }
                LevelPart::ActorLevel => {
                    if let Some(actor_level) = self.actor_level {
                        let _ = write!(out, "actorLevel = {}, ", num(actor_level));
                    }
                }
                LevelPart::Cost => {
                    if !self.cost.is_empty() {
                        out.push_str("cost = { ");
                        write_fields(out, &self.cost);
                        out.push_str("}, ");
                    }
                }
            }
        }
        out.push_str("},\n");
    }

    /// Sets the level values of `row` that `values` lists.
    pub(super) fn read_values(
        &mut self,
        row: Row<'_>,
        values: &[LevelValue],
    ) -> Result<(), String> {
        for value in values {
            let raw = row.int(value.column)?;
            if raw != value.unset {
                let number = (f64::from(raw) - value.subtract) / value.divisor + value.add;
                self.extra.insert(value.key.to_owned(), number);
            }
        }
        Ok(())
    }

    /// Sets the Vaal values of a `GrantedEffectsPerLevel` row: the soul cost, the stored uses,
    /// and the soul gain prevention.
    pub(super) fn read_vaal_values(&mut self, row: Row<'_>) -> Result<(), String> {
        let souls = row.int("VaalSouls")?;
        if souls != 0 {
            self.cost.insert("Soul".to_owned(), f64::from(souls));
        }
        self.read_values(row, &VAAL_VALUES)
    }
}

fn write_numbers(out: &mut String, values: &[f64]) {
    for value in values {
        let _ = write!(out, "{}, ", num(*value));
    }
}

fn write_fields(out: &mut String, fields: &BTreeMap<String, f64>) {
    for (key, value) in fields {
        let _ = write!(out, "{key} = {}, ", num(*value));
    }
}

/// A level value of an `Int` column: `(raw - subtract) / divisor + add` as `key`, unless the
/// column holds `unset`.
pub(super) struct LevelValue {
    column: &'static str,
    key: &'static str,
    unset: i32,
    subtract: f64,
    divisor: f64,
    add: f64,
}

/// The column's value, unless it is zero.
pub(super) const fn plain(column: &'static str, key: &'static str) -> LevelValue {
    scaled(column, key, 1.0)
}

/// The column's value divided by `divisor`, unless it is zero.
pub(super) const fn scaled(column: &'static str, key: &'static str, divisor: f64) -> LevelValue {
    LevelValue {
        column,
        key,
        unset: 0,
        subtract: 0.0,
        divisor,
        add: 0.0,
    }
}

/// A percentage multiplier as the change from 100, unless it is 100.
pub(super) const fn relative(column: &'static str, key: &'static str) -> LevelValue {
    LevelValue {
        column,
        key,
        unset: 100,
        subtract: 100.0,
        divisor: 1.0,
        add: 0.0,
    }
}

/// A multiplier in ten-thousandths, as a factor, unless it is zero.
const fn factor(column: &'static str, key: &'static str) -> LevelValue {
    LevelValue {
        column,
        key,
        unset: 0,
        subtract: 0.0,
        divisor: 10000.0,
        add: 1.0,
    }
}

/// The values of a `GrantedEffectsPerLevel` row that both games read.
pub(super) const LEVEL_VALUES: [LevelValue; 6] = [
    relative("CostMultiplier", "manaMultiplier"),
    plain("AttackSpeedMultiplier", "attackSpeedMultiplier"),
    plain("AttackTime", "attackTime"),
    scaled("Cooldown", "cooldown", 1000.0),
    plain("PvPDamageMultiplier", "PvPDamageMultiplier"),
    plain("StoredUses", "storedUses"),
];

const VAAL_VALUES: [LevelValue; 2] = [
    plain("VaalStoredUses", "vaalStoredUses"),
    scaled(
        "SoulGainPreventionDuration",
        "soulPreventionDuration",
        1000.0,
    ),
];

/// The values of a `GrantedEffectStatSetsPerLevel` row that both games read. The off hand
/// critical strike chance replaces the attack's.
pub(super) const STAT_LEVEL_VALUES: [LevelValue; 3] = [
    scaled("AttackCritChance", "critChance", 100.0),
    scaled("OffhandCritChance", "critChance", 100.0),
    factor("BaseMultiplier", "baseMultiplier"),
];

/// The `PoE` 1 damage effectiveness of a `GrantedEffectStatSetsPerLevel` row.
pub(super) const DAMAGE_EFFECTIVENESS: [LevelValue; 1] =
    [factor("DamageEffectiveness", "damageEffectiveness")];

/// Lua `table.insert(list, position, value)` with a 1-based position.
pub(super) fn insert_at<T>(list: &mut Vec<T>, position: usize, value: T) -> Result<(), String> {
    if position == 0 || position > list.len() + 1 {
        return Err(format!(
            "table.insert at {position} of a list of {}",
            list.len()
        ));
    }
    list.insert(position - 1, value);
    Ok(())
}

/// Lua `list[position] = value` with a 1-based position. A gap would make a Lua table with a hole,
/// which the export does not write.
pub(super) fn set_at(list: &mut Vec<f64>, position: usize, value: f64) -> Result<(), String> {
    match position.checked_sub(1) {
        Some(index) if index < list.len() => list[index] = value,
        Some(index) if index == list.len() => list.push(value),
        _ => {
            return Err(format!(
                "list[{position}] = {value} leaves a hole in a list of {}",
                list.len()
            ));
        }
    }
    Ok(())
}
