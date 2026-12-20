//! The levels and stats of a `PoE` 1 `#skill`: the rows of `GrantedEffectsPerLevel` and
//! `GrantedEffectStatSetsPerLevel`, merged level by level as upstream's `#skill` does.

use std::collections::{HashMap, HashSet};

use super::super::dat::{Dat, Row};
use super::super::level::{
    DAMAGE_EFFECTIVENESS, LEVEL_VALUES, LevelValue, STAT_LEVEL_VALUES, SkillLevel, insert_at,
    plain, scaled,
};

/// The stats and levels of a skill.
pub(super) struct SkillStats {
    pub(super) stats: Vec<String>,
    pub(super) not_minion_stats: Vec<String>,
    pub(super) constant_stats: Vec<(String, f64)>,
    pub(super) levels: Vec<SkillLevel>,
}

/// The stats that a skill has seen (`statMap`) and their order at the first level
/// (`statMapOrder`).
#[derive(Default)]
struct StatOrder {
    seen: HashSet<String>,
    order: Vec<String>,
}

impl SkillStats {
    pub(super) fn read(
        dat: &Dat,
        granted: Row<'_>,
        stat_set: Row<'_>,
        interpolations: &mut HashMap<usize, Vec<f64>>,
    ) -> Result<Self, String> {
        let stat_rows = dat.row_list(
            "GrantedEffectStatSetsPerLevel",
            "GrantedEffectStatSets",
            stat_set,
        )?;
        let level_rows = dat.row_list("GrantedEffectsPerLevel", "GrantedEffect", granted)?;
        let (Some(&first_level), Some(&first_stats)) = (level_rows.first(), stat_rows.first())
        else {
            return Err(format!(
                "{} has no level rows or no stat rows",
                granted.str("Id")?
            ));
        };
        let mut skill = Self {
            stats: Vec::new(),
            not_minion_stats: Vec::new(),
            constant_stats: Vec::new(),
            levels: Vec::new(),
        };
        let mut order = StatOrder::default();
        for index in 0..level_rows.len().max(stat_rows.len()) {
            let level_row = level_rows.get(index).copied().unwrap_or(first_level);
            let stat_row = stat_rows.get(index).copied().unwrap_or(first_stats);
            let single_level = level_rows.len() == 1;
            let mut level = SkillLevel {
                level: if single_level {
                    f64::from(stat_row.int("GemLevel")?)
                } else {
                    f64::from(level_row.int("Level")?)
                },
                ..SkillLevel::default()
            };
            let requirement = if single_level {
                stat_row.float("PlayerLevelReq")?
            } else {
                level_row.float("PlayerLevelReq")?
            };
            level
                .extra
                .insert("levelRequirement".to_owned(), requirement);
            read_level_row(&mut level, level_row)?;
            level.read_values(stat_row, &DAMAGE_EFFECTIVENESS)?;
            level.read_values(stat_row, &STAT_LEVEL_VALUES)?;
            let interpolation = match interpolations.get(&stat_row.index()) {
                Some(list) => list.clone(),
                None => stat_row.ints("StatInterpolations")?,
            };
            level.interpolation = interpolation;
            skill.read_stats(&mut level, stat_row, index == 0, &mut order)?;
            interpolations.insert(stat_row.index(), level.interpolation.clone());
            skill.levels.push(level);
        }
        for stat in stat_set.links("ImplicitStats", "Stats")? {
            let id = stat.str("Id")?;
            if order.seen.insert(id.clone()) {
                skill.stats.push(id);
            }
        }
        let values = stat_set.ints("ConstantStatsValues")?;
        for (index, stat) in stat_set.links("ConstantStats", "Stats")?.iter().enumerate() {
            let value = values
                .get(index)
                .copied()
                .ok_or("a constant stat has no value")?;
            skill.constant_stats.push((stat.str("Id")?, value));
        }
        Ok(skill)
    }

    fn read_stats(
        &mut self,
        level: &mut SkillLevel,
        stat_row: Row<'_>,
        first: bool,
        order: &mut StatOrder,
    ) -> Result<(), String> {
        let mut position = 1;
        let float_values = stat_row.floats("FloatStatsValues")?;
        let bases = stat_row.links("InterpolationBases", "EffectivenessCostConstants")?;
        for (index, stat) in stat_row.links("FloatStats", "Stats")?.iter().enumerate() {
            let id = stat.str("Id")?;
            self.add_level_stat(
                level,
                *stat,
                &id,
                first || !order.seen.contains(&id),
                first,
                order,
                &mut position,
            )?;
            let value = float_values
                .get(index)
                .copied()
                .ok_or("a float stat has no value")?;
            let base = bases
                .get(index)
                .ok_or("a float stat has no interpolation base")?;
            level.values.push(value / base.float("Value")?.max(0.00001));
        }
        let values = stat_row.ints("AdditionalStatsValues")?;
        for (index, stat) in stat_row
            .links("AdditionalStats", "Stats")?
            .iter()
            .enumerate()
        {
            let id = stat.str("Id")?;
            self.add_level_stat(
                level,
                *stat,
                &id,
                !order.seen.contains(&id),
                first,
                order,
                &mut position,
            )?;
            level.values.push(
                values
                    .get(index)
                    .copied()
                    .ok_or("an additional stat has no value")?,
            );
        }
        for stat in stat_row.links("AdditionalBooleanStats", "Stats")? {
            let id = stat.str("Id")?;
            if order.seen.insert(id.clone()) {
                if stat.flag("CannotGrantToMinion")? {
                    self.not_minion_stats.push(id.clone());
                }
                self.stats.push(id);
            }
        }
        Ok(())
    }

    /// Adds a stat with a level value: a new stat joins the skill's stats, and a stat that the
    /// first level has at a later position gets zeros for the stats before it.
    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments are the locals of upstream's stat loop"
    )]
    fn add_level_stat(
        &mut self,
        level: &mut SkillLevel,
        stat: Row<'_>,
        id: &str,
        add: bool,
        first: bool,
        order: &mut StatOrder,
        position: &mut usize,
    ) -> Result<(), String> {
        if add {
            order.seen.insert(id.to_owned());
            self.stats.push(id.to_owned());
            // Upstream prints that a later level adds a stat, and keeps it.
            if first {
                order.order.push(id.to_owned());
                if stat.flag("CannotGrantToMinion")? {
                    self.not_minion_stats.push(id.to_owned());
                }
            }
        } else if order.order.get(*position - 1).map(String::as_str) != Some(id) {
            while *position < order.order.len()
                && order.order.get(*position - 1).map(String::as_str) != Some(id)
            {
                level.values.push(0.0);
                if level.interpolation.len() < order.order.len() {
                    insert_at(&mut level.interpolation, *position, 0.0)?;
                }
                *position += 1;
            }
        }
        *position += 1;
        Ok(())
    }
}

/// The values of a `PoE` 1 `GrantedEffectsPerLevel` row that `PoE` 2 does not have.
const RESERVATION_VALUES: [LevelValue; 4] = [
    plain("ManaReservationFlat", "manaReservationFlat"),
    scaled("ManaReservationPercent", "manaReservationPercent", 100.0),
    plain("LifeReservationFlat", "lifeReservationFlat"),
    scaled("LifeReservationPercent", "lifeReservationPercent", 100.0),
];

/// The costs and values of a `GrantedEffectsPerLevel` row.
fn read_level_row(level: &mut SkillLevel, row: Row<'_>) -> Result<(), String> {
    let amounts = row.ints("CostAmounts")?;
    for (cost, amount) in row.links("CostTypes", "CostTypes")?.iter().zip(&amounts) {
        level.cost.insert(cost.str("Resource")?, *amount);
    }
    level.read_values(row, &RESERVATION_VALUES)?;
    level.read_values(row, &LEVEL_VALUES)?;
    level.read_vaal_values(row)
}
