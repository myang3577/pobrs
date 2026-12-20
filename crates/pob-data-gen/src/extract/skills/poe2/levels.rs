//! The levels and quality stats of a `PoE` 2 `#skill`.

use std::fmt::Write as _;

use super::super::dat::{Dat, Row};
use super::super::gem_list::progression_levels;
use super::super::level::{
    LEVEL_VALUES, LevelPart, LevelValue, STAT_LEVEL_VALUES, SkillLevel, plain, relative, scaled,
};
use super::super::lua::num;

/// The values of a `PoE` 2 `GrantedEffectsPerLevel` row that `PoE` 1 does not have.
const SPIRIT_VALUES: [LevelValue; 3] = [
    plain("SpiritReservation", "spiritReservationFlat"),
    relative("ReservationMultiplier", "reservationMultiplier"),
    scaled("AdditionalAttackTime", "additionalAttackTime", 1000.0),
];

/// The levels of a skill, and the stat row of each level, which later stat sets add to.
pub(super) fn read_levels<'a>(
    dat: &'a Dat,
    granted: Row<'a>,
    skill_gem: Option<Row<'a>>,
    level_count: usize,
) -> Result<(Vec<SkillLevel>, Vec<Option<Row<'a>>>), String> {
    let granted_id = granted.str("Id")?;
    let level_rows = dat.row_list("GrantedEffectsPerLevel", "GrantedEffect", granted)?;
    let mut stat_rows = dat.row_list("GrantedEffectStatSetsPerLevel", "GrantedEffect", granted)?;
    // The rows of the primary stat set, when it has a row for each level.
    let primary = match dat.row_by_str("GrantedEffectStatSets", "Id", &granted_id)? {
        Some(set) => dat.row_list(
            "GrantedEffectStatSetsPerLevel",
            "GrantedEffectStatSets",
            set,
        )?,
        None => Vec::new(),
    };
    if primary.len() >= level_count {
        stat_rows = primary;
    }
    let progression = match skill_gem {
        Some(gem) => progression_levels(dat, gem)?,
        None => Vec::new(),
    };
    let costs = granted.links("CostType", "CostTypes")?;
    let mut levels = Vec::with_capacity(level_count);
    let mut requirement = 0.0_f64;
    for index in 0..level_count {
        let level_row = level_rows
            .get(index)
            .copied()
            .ok_or_else(|| format!("{granted_id} has no level {}", index + 1))?;
        let mut level = SkillLevel {
            level: f64::from(level_row.int("Level")?),
            ..SkillLevel::default()
        };
        // A level never requires a lower character level than the level before it.
        if let Some(row) = progression.get(index) {
            requirement = f64::from(row.int("PlayerLevel")?).max(requirement);
        }
        level
            .extra
            .insert("levelRequirement".to_owned(), requirement);
        let amounts = level_row.ints("CostAmounts")?;
        for (cost, amount) in costs.iter().zip(&amounts) {
            level.cost.insert(cost.str("Resource")?, *amount);
        }
        level.read_values(level_row, &SPIRIT_VALUES)?;
        level.read_values(level_row, &LEVEL_VALUES)?;
        if let Some(&stat_row) = stat_rows.get(index) {
            level.read_values(stat_row, &STAT_LEVEL_VALUES)?;
        }
        level.read_vaal_values(level_row)?;
        levels.push(level);
    }
    let base_stat_rows = (0..level_count)
        .map(|index| stat_rows.get(index).copied())
        .collect();
    Ok((levels, base_stat_rows))
}

/// Writes the levels of a skill.
pub(super) fn write_levels(out: &mut String, levels: &[SkillLevel]) {
    out.push_str("\tlevels = {\n");
    let order = [
        LevelPart::Values,
        LevelPart::Extra,
        LevelPart::ActorLevel,
        LevelPart::Cost,
    ];
    for level in levels {
        level.write(out, "\t\t", &order);
    }
    out.push_str("\t},\n");
}

/// Quality stats: the stat, the value per quality, and the stat set indexes.
type QualityStats = Vec<(String, f64, Vec<f64>)>;

/// The quality stats and the alternate quality stats of the first `GrantedEffectQualityStats`
/// row of a skill.
pub(super) struct Quality {
    stats: QualityStats,
    alternate: QualityStats,
}

impl Quality {
    pub(super) fn read(dat: &Dat, granted: Row<'_>) -> Result<Self, String> {
        let Some(row) = dat.row_by_key("GrantedEffectQualityStats", "GrantedEffect", granted)?
        else {
            return Ok(Self {
                stats: Vec::new(),
                alternate: Vec::new(),
            });
        };
        Ok(Self {
            stats: read_quality(row, "GrantedStats", "StatValues", "StatSetIndex")?,
            alternate: read_quality(row, "AltStats", "AltStatValues", "AltStatSetIndex")?,
        })
    }

    pub(super) fn write(&self, out: &mut String) {
        write_quality(out, "qualityStats", &self.stats);
        write_quality(out, "altQualityStats", &self.alternate);
    }
}

fn read_quality(
    row: Row<'_>,
    stats: &str,
    values: &str,
    sets: &str,
) -> Result<QualityStats, String> {
    let values = row.ints(values)?;
    let sets = row.ints(sets)?;
    row.links(stats, "Stats")?
        .iter()
        .enumerate()
        .map(|(index, stat)| {
            let value = values.get(index).ok_or("a quality stat has no value")?;
            Ok((stat.str("Id")?, value / 1000.0, sets.clone()))
        })
        .collect()
}

fn write_quality(out: &mut String, key: &str, stats: &QualityStats) {
    let _ = writeln!(out, "\t{key} = {{");
    for (stat, value, sets) in stats {
        let sets: Vec<String> = sets.iter().map(|set| num(*set)).collect();
        let _ = writeln!(
            out,
            "\t\t{{ \"{stat}\", {}, {{ {} }} }},",
            num(*value),
            sets.join(", ")
        );
    }
    out.push_str("\t},\n");
}
