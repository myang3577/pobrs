//! The game rows of a `PoE` 2 stat set: copies of its `GrantedEffectStatSets` and
//! `GrantedEffectStatSetsPerLevel` rows, merged with the first stat set of the skill, and its stat
//! description scope.

use super::super::dat::{Dat, Row};
use super::super::level::SkillLevel;
use super::super::lua::differs;
use super::Stat;
use super::skill::Skill;
use super::stat_set::FirstSet;

/// The values of a `GrantedEffectStatSets` row that a stat set copies.
#[derive(Clone)]
pub(super) struct SetValues {
    pub(super) implicit: Vec<String>,
    pub(super) constant: Vec<String>,
    pub(super) constant_values: Vec<f64>,
    pub(super) base_effectiveness: f64,
    pub(super) incremental: f64,
    pub(super) damage_incremental: f64,
}

/// A copy of a `GrantedEffectStatSetsPerLevel` row, which a stat set changes.
#[derive(Clone)]
pub(super) struct StatRow {
    pub(super) gem_level: f64,
    pub(super) attack_crit: f64,
    pub(super) offhand_crit: f64,
    pub(super) base_multiplier: f64,
    pub(super) actor_level: f64,
    pub(super) resolved: Vec<f64>,
    pub(super) float_stats: Vec<Stat>,
    pub(super) float_values: Vec<f64>,
    pub(super) interpolations: Vec<f64>,
    pub(super) bases: Vec<f64>,
    pub(super) additional: Vec<Stat>,
    pub(super) additional_values: Vec<f64>,
    pub(super) booleans: Vec<Stat>,
    /// The stats of the first stat set, which a later stat set may remove. The first stat set has
    /// none: its rows have no `BaseStats` column.
    pub(super) base_stats: Option<Vec<String>>,
}

impl StatRow {
    pub(super) fn read(row: Row<'_>) -> Result<Self, String> {
        let bases = row
            .links("InterpolationBases", "EffectivenessCostConstants")?
            .iter()
            .map(|base| base.float("Value"))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            gem_level: f64::from(row.int("GemLevel")?),
            attack_crit: f64::from(row.int("AttackCritChance")?),
            offhand_crit: f64::from(row.int("OffhandCritChance")?),
            base_multiplier: f64::from(row.int("BaseMultiplier")?),
            actor_level: row.float("ActorLevel")?,
            resolved: row.ints("BaseResolvedValues")?,
            float_stats: Stat::list(row, "FloatStats")?,
            float_values: row.floats("FloatStatsValues")?,
            interpolations: row.ints("StatInterpolations")?,
            bases,
            additional: Stat::list(row, "AdditionalStats")?,
            additional_values: row.ints("AdditionalStatsValues")?,
            booleans: Stat::list(row, "AdditionalBooleanStats")?,
            base_stats: None,
        })
    }

    /// Zeroes the values of a removed float stat, which keeps its position.
    pub(super) fn zero_float(&mut self, index: usize) {
        if let Some(value) = self.resolved.get_mut(index) {
            *value = 0.0;
        }
        if let Some(value) = self.float_values.get_mut(index) {
            *value = 0.0;
        }
    }

    /// Puts the values of the first stat set's row before this row's values.
    fn merge_base(&mut self, base: &Self, base_set: &SetValues) {
        let before = |base: &[f64], own: &[f64]| [base, own].concat();
        self.resolved = before(&base.resolved, &self.resolved);
        self.float_stats = [base.float_stats.clone(), self.float_stats.clone()].concat();
        self.float_values = before(&base.float_values, &self.float_values);
        self.interpolations = before(&base.interpolations, &self.interpolations);
        self.bases = before(&base.bases, &self.bases);
        self.additional = [base.additional.clone(), self.additional.clone()].concat();
        self.additional_values = before(&base.additional_values, &self.additional_values);
        let ids = |stats: &[Stat]| stats.iter().map(|stat| stat.id.clone()).collect::<Vec<_>>();
        self.base_stats = Some(
            [
                base_set.implicit.clone(),
                base_set.constant.clone(),
                ids(&base.float_stats),
                ids(&base.additional),
            ]
            .concat(),
        );
    }
}

/// Adds the first stat set's row to a later stat set's row: the critical strike chances, the
/// attack multiplier, and the stats before the row's own.
pub(super) fn add_base_row(
    level: &mut SkillLevel,
    row: &mut StatRow,
    base_row: Row<'_>,
    first_set: FirstSet<'_>,
) -> Result<(), String> {
    if row.attack_crit != 0.0 {
        let crit = f64::from(base_row.int("AttackCritChance")?) + row.attack_crit;
        level.extra.insert("critChance".to_owned(), crit / 100.0);
    }
    if row.offhand_crit != 0.0 {
        let crit = f64::from(base_row.int("OffhandCritChance")?) + row.offhand_crit;
        level.extra.insert("critChance".to_owned(), crit / 100.0);
    }
    // With `UseSetAttackMulti`, a zero means 100% and replaces the multiplier of the first set.
    if row.base_multiplier != 0.0 || first_set.use_set_attack_multi {
        let multiplier = row.base_multiplier / 10000.0 + 1.0;
        level.extra.insert("baseMultiplier".to_owned(), multiplier);
    }
    row.merge_base(&StatRow::read(base_row)?, first_set.values);
    Ok(())
}

pub(super) fn read_values(row: Row<'_>) -> Result<SetValues, String> {
    Ok(SetValues {
        implicit: row.link_ids("ImplicitStats", "Stats")?,
        constant: row.link_ids("ConstantStats", "Stats")?,
        constant_values: row.ints("ConstantStatsValues")?,
        base_effectiveness: row.float("BaseEffectiveness")?,
        incremental: row.float("IncrementalEffectiveness")?,
        damage_incremental: row.float("DamageIncrementalEffectiveness")?,
    })
}

/// A later stat set has the implicit and constant stats of the first, and its effectiveness
/// where it has none of its own.
pub(super) fn merge_values(base: &SetValues, own: SetValues) -> SetValues {
    SetValues {
        implicit: [base.implicit.clone(), own.implicit].concat(),
        constant: [base.constant.clone(), own.constant].concat(),
        constant_values: [base.constant_values.clone(), own.constant_values].concat(),
        base_effectiveness: if differs(own.base_effectiveness, 1.0) {
            own.base_effectiveness
        } else {
            base.base_effectiveness
        },
        incremental: if own.incremental == 0.0 {
            base.incremental
        } else {
            own.incremental
        },
        damage_incremental: if own.damage_incremental == 0.0 {
            base.damage_incremental
        } else {
            own.damage_incremental
        },
    }
}

/// The stat description scope of a stat set. A support uses the gem scope, or the meta gem
/// scope when its gem has the `meta` tag. An active skill uses its `StatDescription` file, with
/// the stat set index for `statset_0`.
pub(super) fn stat_description_scope(
    dat: &Dat,
    skill: &mut Skill<'_>,
    set_id: &str,
) -> Result<String, String> {
    if skill.is_support {
        let effects = dat.row_list("GemEffects", "AdditionalGrantedEffects", skill.granted)?;
        if let Some(effect) = effects.first() {
            for tag in effect.links("Tags", "GemTags")? {
                skill.is_meta |= tag.str("Id")? == "meta";
            }
        }
        return Ok(if skill.is_meta {
            "meta_gem_stat_descriptions"
        } else {
            "gem_stat_descriptions"
        }
        .to_owned());
    }
    let active = skill
        .granted
        .link("ActiveSkill", "ActiveSkills")?
        .ok_or_else(|| format!("{} has no ActiveSkill", skill.granted_id))?;
    let path = active.str("StatDescription")?;
    let index = if set_id == skill.granted_id {
        0
    } else {
        skill
            .granted
            .link_ids("AdditionalStatSets", "GrantedEffectStatSets")?
            .iter()
            .position(|id| id == set_id)
            .map_or(skill.set_index - 1, |position| position + 1)
    };
    let path = path.strip_prefix("Data/StatDescriptions/").unwrap_or(&path);
    let path = path
        .replace("specific_skill_stat_descriptions/", "")
        .replace("statset_0", &format!("statset_{index}"));
    let path = path.strip_suffix('/').unwrap_or(&path).replace('/', "_");
    Ok(remove_csd(&path))
}

/// `gsub(".csd", "")`: removes each `csd` with the character before it.
fn remove_csd(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes.get(at + 1..at + 4) == Some(b"csd".as_slice()) {
            at += 4;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::remove_csd;

    #[test]
    fn the_csd_pattern_removes_any_character_before_csd() {
        assert_eq!(remove_csd("fireball_statset_1.csd"), "fireball_statset_1");
        assert_eq!(remove_csd("a_csd_b.csd"), "a_b");
    }
}
