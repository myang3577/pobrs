//! Base stats of a minion before modifiers from the skill, the player, or items.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore};
use pob_data_gen::constants::{MonsterTable, Poe1Constants};
use pob_data_gen::game_data::{MinionDef, SkillDef};

use super::buffs::listed_mods;
use crate::calc::buffs::gems::{level_def, stat_map_mods};
use crate::calc::buffs::stat_map::convert_static_mods;
use crate::calc::modlib::{modifier, round, skill_data_num};

/// The life table of the minion. A hostile minion has the life of a monster
/// (`CalcActiveSkill.lua:761-765`).
pub(super) fn life_table<'c>(
    def: &MinionDef,
    is_specter: bool,
    constants: &'c Poe1Constants,
) -> &'c MonsterTable {
    let tables = &constants.monster_tables;
    if def.hostile {
        return &tables.life;
    }
    match def.life_scaling.as_deref() {
        Some("AltLife1") => &tables.life_alt_1,
        Some("AltLife2") => &tables.life_alt_2,
        _ if is_specter => &tables.life,
        _ => &tables.ally_life,
    }
}

/// The level, the life with the gem's modifiers, and the weapon damage of the minion `id`. The life
/// is `None` for a minion with a fixed life, which enemies cannot damage.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The minion level is clamped to 1..=100."
)]
pub fn gem_minion_stats(
    skill: &SkillDef,
    (gem_level, quality): (u32, u32),
    id: &str,
    def: &MinionDef,
    constants: &Poe1Constants,
) -> (u32, Option<f64>, (f64, f64)) {
    let stats = crate::calc::gem_instance_stats(skill, gem_level, quality, constants);
    let mut summon = ModDB::default();
    summon.add_list(&stat_map_mods(skill, &stats, constants, &skill.name));
    let cfg = EvalConfig::default();
    let requirement = level_def(skill, gem_level).map_or(1, |row| row.level_requirement);
    let level = skill_data_num(&summon, &cfg, "minionLevel")
        .unwrap_or_else(|| f64::from(requirement))
        .clamp(1.0, 100.0) as u32;
    let mut minion = ModDB::default();
    minion.add_list(&convert_static_mods(&def.mod_list, "Base"));
    minion.add_list(&listed_mods(&summon, &cfg, Some(id)));
    let is_fixed = minion.override_val(&["Life"], &cfg).is_some();
    let base = minion_base_life(def, level, false, constants).floor();
    let life = (!is_fixed).then(|| round(base * modifier(&minion, &cfg, &["Life"])));
    (
        level,
        life,
        minion_base_damage(def, level, false, constants),
    )
}

/// Life before modifiers, including the minion's life multiplier.
#[must_use]
pub(super) fn minion_base_life(
    def: &MinionDef,
    level: u32,
    is_specter: bool,
    constants: &Poe1Constants,
) -> f64 {
    life_table(def, is_specter, constants).at_level(level) * def.life
}

/// The physical damage range of a minion's own weapon.
#[must_use]
pub(super) fn minion_base_damage(
    def: &MinionDef,
    level: u32,
    is_specter: bool,
    constants: &Poe1Constants,
) -> (f64, f64) {
    let tables = &constants.monster_tables;
    let table = if is_specter || def.hostile {
        &tables.damage
    } else {
        &tables.ally_damage
    };
    let mut damage = table.at_level(level) * def.damage;
    if !def.base_damage_ignores_attack_speed {
        damage *= def.attack_time;
    }
    (
        round(damage * (1.0 - def.damage_spread)),
        round(damage * (1.0 + def.damage_spread)),
    )
}
