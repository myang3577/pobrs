//! A level of a skill or of a stat set, and the level values that the game's level rows give.

use std::collections::BTreeMap;

use super::dat::Row;
use super::syntax::{Table, integer};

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

pub(super) fn write_levels(out: &mut Table, levels: &[SkillLevel]) -> Result<(), String> {
    let mut table = Table::default();
    for level in levels {
        table.set(integer(level.level)?, level.fields());
    }
    out.set("levels", table);
    Ok(())
}

impl SkillLevel {
    fn fields(&self) -> Table {
        let mut row = Table::sequence(self.values.iter().copied());
        for (key, &value) in &self.extra {
            row.set(key.as_str(), value);
        }
        if !self.interpolation.is_empty() {
            row.set(
                "statInterpolation",
                Table::sequence(self.interpolation.iter().copied()),
            );
        }
        if let Some(actor_level) = self.actor_level {
            row.set("actorLevel", actor_level);
        }
        if !self.cost.is_empty() {
            row.set(
                "cost",
                Table::fields(self.cost.iter().map(|(key, &value)| (key.as_str(), value))),
            );
        }
        row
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
