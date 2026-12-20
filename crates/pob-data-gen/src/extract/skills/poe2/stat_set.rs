//! `#set` of the `PoE` 2 export: a stat set of a skill, merged with the first stat set of the
//! skill as upstream's `#set` does.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use super::super::dat::Dat;
use super::super::level::{SkillLevel, insert_at, set_at};
use super::super::lua::{differs, num};
use super::Stat;
use super::set_rows::{
    SetValues, StatRow, add_base_row, merge_values, read_values, stat_description_scope,
};
use super::skill::Skill;
use crate::extract::descriptions::csd_line::sanitise_text;

/// The first stat set of a skill (`baseSet`, `baseGrantedEffectStatSet`).
pub(super) struct BaseSet {
    values: SetValues,
    pub(super) stats: SetStats,
}

/// The stats and levels of a written stat set.
#[derive(Clone, Default)]
pub(super) struct SetStats {
    pub(super) stats: Vec<String>,
    pub(super) levels: Vec<SkillLevel>,
    pub(super) constant_stats: Vec<(String, f64)>,
}

/// The state of a stat set between `#set` and `#mods`.
pub(super) struct Set {
    pub(super) label_id: Option<String>,
    pub(super) is_base: bool,
    pub(super) flags: BTreeMap<String, bool>,
    pub(super) rules: BTreeMap<String, Vec<&'static str>>,
    pub(super) mods: Vec<String>,
    pub(super) stats: Vec<String>,
    pub(super) not_minion_stats: Vec<String>,
    pub(super) constant_stats: Vec<(String, f64)>,
    pub(super) levels: Vec<SkillLevel>,
    order: StatOrder,
}

/// The stat positions of a stat set (`statMap`) and the stat order of its first level
/// (`statMapOrder`).
struct StatOrder {
    positions: HashMap<String, usize>,
    order: Vec<String>,
    has_late_stats: bool,
}

impl StatOrder {
    /// Adds zeros for the stats of the first level's order that come before `id` in this level.
    fn fill_before(
        &self,
        level: &mut SkillLevel,
        id: &str,
        mut position: usize,
    ) -> Result<usize, String> {
        let count = self.order.len();
        while position < count && self.order.get(position - 1).map(String::as_str) != Some(id) {
            level.values.push(0.0);
            if level.interpolation.len() < count {
                insert_at(&mut level.interpolation, position, 0.0)?;
            }
            position += 1;
        }
        Ok(position)
    }
}

impl Set {
    fn new(label_id: Option<String>, is_base: bool) -> Self {
        Self {
            label_id,
            is_base,
            flags: BTreeMap::new(),
            rules: BTreeMap::new(),
            mods: Vec::new(),
            stats: Vec::new(),
            not_minion_stats: Vec::new(),
            constant_stats: Vec::new(),
            levels: Vec::new(),
            order: StatOrder {
                positions: HashMap::new(),
                order: Vec::new(),
                has_late_stats: false,
            },
        }
    }

    /// Runs `#set <GrantedEffectStatSetsId>` and writes the head of the stat set.
    pub(super) fn start(
        dat: &Dat,
        template: &str,
        skill: &mut Skill<'_>,
        args: &str,
        out: &mut String,
    ) -> Result<Self, String> {
        let original = dat.row_by_str("GrantedEffectStatSets", "Id", args)?.ok_or_else(|| {
            format!(
                "Skills/{template}.txt: #set {args} in skill {} is not in GrantedEffectStatSets. It \
                 was probably renamed or removed in the game data",
                skill.granted_id
            )
        })?;
        let rows = dat
            .row_list(
                "GrantedEffectStatSetsPerLevel",
                "GrantedEffectStatSets",
                original,
            )?
            .into_iter()
            .map(StatRow::read)
            .collect::<Result<Vec<_>, _>>()?;
        let label_row = original.link("LabelType", "GrantedEffectLabels")?;
        let label = match label_row {
            Some(row) => row.str("Label")?,
            None => skill.display_name.clone(),
        };
        let label = sanitise_text(&label);
        if skill.set_index == 1 {
            out.push_str("\tstatSets = {\n");
        }
        let mut values = read_values(original)?;
        let use_set_attack_multi = original.flag("UseSetAttackMulti")?;
        let mut remove_stats = original.link_ids("RemoveStats", "Stats")?;
        let base = match &skill.base_set {
            Some(base) if skill.set_index != 1 => {
                values = merge_values(&base.values, values);
                Some(base)
            }
            _ => None,
        };
        let mut set = Self::new(
            label_row.map(|row| row.str("Id")).transpose()?,
            skill.set_index == 1,
        );
        let first_set = base.map(|base| FirstSet {
            values: &base.values,
            use_set_attack_multi,
        });
        set.read_rows(rows, skill, first_set, &mut remove_stats, args)?;
        set.add_set_stats(&values, &mut remove_stats)?;
        write_head(out, skill.set_index, &label, &values);
        let scope = stat_description_scope(dat, skill)?;
        let _ = writeln!(out, "\t\t\tstatDescriptionScope = \"{scope}\",");
        if skill.set_index == 1 {
            skill.base_set = Some(BaseSet {
                values,
                stats: SetStats {
                    stats: set.stats.clone(),
                    levels: set.levels.clone(),
                    constant_stats: set.constant_stats.clone(),
                },
            });
        }
        skill.set_index += 1;
        Ok(set)
    }

    /// Reads the levels of the stat set from its rows.
    fn read_rows(
        &mut self,
        rows: Vec<StatRow>,
        skill: &Skill<'_>,
        first_set: Option<FirstSet<'_>>,
        remove_stats: &mut Vec<String>,
        args: &str,
    ) -> Result<(), String> {
        let row_count = rows.len();
        for (index, mut row) in rows.into_iter().enumerate() {
            let mut level = SkillLevel {
                level: row.gem_level,
                actor_level: Some(row.actor_level),
                ..SkillLevel::default()
            };
            if let Some(first_set) = first_set {
                let base_row = skill
                    .base_stat_rows
                    .get(index)
                    .copied()
                    .flatten()
                    .ok_or_else(|| format!("{args} has no first stat set row {}", index + 1))?;
                if row.base_multiplier != 0.0
                    && !first_set.use_set_attack_multi
                    && skill.levels.get(index).is_none()
                {
                    return Err(format!("{args} has no skill level {}", index + 1));
                }
                add_base_row(&mut level, &mut row, base_row, first_set.values)?;
            }
            level.interpolation.clone_from(&row.interpolations);
            let mut removed = kept_removed_stats(&row, remove_stats)?;
            let context = LevelContext {
                first: index == 0,
                row_count,
                set_index: skill.set_index,
            };
            self.read_level(&mut level, &mut row, &mut removed, context)?;
            self.levels.push(level);
        }
        if self.order.has_late_stats {
            let stat_count = self.order.order.len();
            for level in &mut self.levels {
                while level.values.len() < stat_count {
                    level.values.push(0.0);
                    set_at(&mut level.interpolation, level.values.len(), 1.0)?;
                }
            }
        }
        Ok(())
    }

    fn read_level(
        &mut self,
        level: &mut SkillLevel,
        row: &mut StatRow,
        removed: &mut Vec<String>,
        context: LevelContext,
    ) -> Result<(), String> {
        let mut position = 1;
        for index in 0..row.float_stats.len() {
            let stat = row.float_stats[index].clone();
            if take_removed(removed, &stat.id) {
                row.zero_float(index);
            }
            position = self.place_stat(level, &stat, context.first, position)?;
            push_float_value(level, row, index, context, position)?;
            position += 1;
        }
        for index in 0..row.additional.len() {
            let stat = row.additional[index].clone();
            if take_removed(removed, &stat.id)
                && let Some(value) = row.additional_values.get_mut(index)
            {
                *value = 0.0;
            }
            position = self.place_stat(level, &stat, context.first, position)?;
            let value = row
                .additional_values
                .get(index)
                .copied()
                .ok_or("an additional stat has no value")?;
            level.values.push(value);
            set_at(&mut level.interpolation, position, 1.0)?;
            position += 1;
        }
        for stat in &row.booleans {
            if !take_removed(removed, &stat.id) && !self.order.positions.contains_key(&stat.id) {
                self.order
                    .positions
                    .insert(stat.id.clone(), self.stats.len() + 1);
                self.stats.push(stat.id.clone());
                self.add_not_minion(stat);
            }
        }
        Ok(())
    }

    /// Places a stat with a level value and returns the position of its value. A stat of the first
    /// level joins the set's stats. A stat that a later level adds takes the next value position
    /// (`addLateStat`). A known stat that the first level has later gets zeros before it.
    fn place_stat(
        &mut self,
        level: &mut SkillLevel,
        stat: &Stat,
        first: bool,
        position: usize,
    ) -> Result<usize, String> {
        if first {
            self.order
                .positions
                .insert(stat.id.clone(), self.stats.len() + 1);
            self.stats.push(stat.id.clone());
            self.order.order.push(stat.id.clone());
            self.add_not_minion(stat);
            Ok(position)
        } else if self.order.positions.contains_key(&stat.id) {
            self.order.fill_before(level, &stat.id, position)
        } else {
            self.add_late_stat(level, &stat.id, position)
        }
    }

    /// A stat that first appears after the first level (as Shock and Awe's buff does from level
    /// 3) takes the next value position, in the set's stats and in every level, ahead of the
    /// boolean stats. The positions of this level that it comes after get a zero.
    fn add_late_stat(
        &mut self,
        level: &mut SkillLevel,
        id: &str,
        mut position: usize,
    ) -> Result<usize, String> {
        while position <= self.order.order.len() {
            level.values.push(0.0);
            insert_at(&mut level.interpolation, position, 1.0)?;
            position += 1;
        }
        self.order.order.push(id.to_owned());
        let count = self.order.order.len();
        self.order.positions.insert(id.to_owned(), count);
        insert_at(&mut self.stats, count, id.to_owned())?;
        self.order.has_late_stats = true;
        Ok(position)
    }

    fn add_not_minion(&mut self, stat: &Stat) {
        if stat.not_minion && !self.not_minion_stats.contains(&stat.id) {
            self.not_minion_stats.push(stat.id.clone());
        }
    }

    /// Adds the implicit and constant stats of the stat set, without the removed stats.
    fn add_set_stats(
        &mut self,
        values: &SetValues,
        remove_stats: &mut Vec<String>,
    ) -> Result<(), String> {
        let mut seen = HashSet::new();
        for id in &values.implicit {
            if take_removed(remove_stats, id) || !seen.insert(id.clone()) {
                continue;
            }
            match self.order.positions.get(id).copied() {
                None => self.stats.push(id.clone()),
                // An explicit level adjustment would replace the implicit +1.
                Some(position) => {
                    if self
                        .levels
                        .iter()
                        .any(|level| level.values.len() >= position)
                    {
                        self.constant_stats.push((id.clone(), 1.0));
                    }
                }
            }
        }
        for (index, id) in values.constant.iter().enumerate() {
            if !take_removed(remove_stats, id) {
                let value = values
                    .constant_values
                    .get(index)
                    .copied()
                    .ok_or_else(|| format!("constant stat {id} has no value"))?;
                self.constant_stats.push((id.clone(), value));
            }
        }
        Ok(())
    }
}

/// The first stat set of a skill, for a later stat set.
#[derive(Clone, Copy)]
struct FirstSet<'b> {
    values: &'b SetValues,
    use_set_attack_multi: bool,
}

/// Adds the level value of a float stat. A skill with more than five levels has resolved values;
/// minion skills keep unresolved values, which resolving would break.
fn push_float_value(
    level: &mut SkillLevel,
    row: &StatRow,
    index: usize,
    context: LevelContext,
    position: usize,
) -> Result<(), String> {
    if context.row_count > 5 {
        let value = row
            .resolved
            .get(index)
            .copied()
            .ok_or("a float stat has no resolved value")?;
        level.values.push(value);
        let at = if context.set_index == 1 {
            position
        } else {
            level.values.len()
        };
        return set_at(&mut level.interpolation, at, 1.0);
    }
    let value = row
        .float_values
        .get(index)
        .copied()
        .ok_or("a float stat has no value")?;
    let base = row
        .bases
        .get(index)
        .copied()
        .ok_or("a float stat has no interpolation base")?;
    level.values.push(value / base.max(0.00001));
    Ok(())
}

/// The level loop values that a level reads.
#[derive(Clone, Copy)]
struct LevelContext {
    first: bool,
    row_count: usize,
    set_index: usize,
}

/// The removed stats that a level removes: the stats of the first stat set. A removed stat that
/// the first stat set does not have stays, for every later level too.
fn kept_removed_stats(
    row: &StatRow,
    remove_stats: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let mut removed = remove_stats.clone();
    for at in (0..remove_stats.len()).rev() {
        let base_stats = row
            .base_stats
            .as_ref()
            .ok_or("Unknown key BaseStats for grantedeffectstatsetsperlevel.dat")?;
        if !base_stats.contains(&remove_stats[at]) {
            removed.remove(at);
            remove_stats.remove(at);
        }
    }
    Ok(removed)
}

/// Writes the index, label, and effectiveness of a stat set.
fn write_head(out: &mut String, set_index: usize, label: &str, values: &SetValues) {
    let _ = writeln!(out, "\t\t[{set_index}] = {{");
    let _ = writeln!(out, "\t\t\tlabel = \"{label}\",");
    if differs(values.base_effectiveness, 1.0) {
        let _ = writeln!(
            out,
            "\t\t\tbaseEffectiveness = {},",
            num(values.base_effectiveness)
        );
    }
    if values.incremental != 0.0 {
        let _ = writeln!(
            out,
            "\t\t\tincrementalEffectiveness = {},",
            num(values.incremental)
        );
    }
    if values.damage_incremental != 0.0 {
        let _ = writeln!(
            out,
            "\t\t\tdamageIncrementalEffectiveness = {},",
            num(values.damage_incremental)
        );
    }
}

/// Removes the first `id` of `removed` and returns whether it was there.
fn take_removed(removed: &mut Vec<String>, id: &str) -> bool {
    match removed.iter().position(|stat| stat == id) {
        Some(at) => {
            removed.remove(at);
            true
        }
        None => false,
    }
}
