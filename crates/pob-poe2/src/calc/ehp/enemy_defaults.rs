//! Hits of the enemy without config values.

use std::collections::BTreeMap;

use pob_data_gen::constants::Poe2Constants;

use super::{TYPE_COUNT, TYPE_NAMES, is_ele};
use crate::calc::config;
use crate::calc::setup::Env;

/// Critical hit chance in percent.
pub(super) const CRIT_CHANCE: f64 = 5.0;
/// Time of one skill use in milliseconds.
pub(super) const SKILL_TIME: f64 = 700.0;

/// Damage of each type, and the penetration of elemental resistances.
pub(super) fn damages(env: &Env, constants: &Poe2Constants) -> ([f64; TYPE_COUNT], f64) {
    let misc = &env.misc;
    let (dps_mult, chaos_divisor, penetration) = match config::boss_tier(env) {
        "None" => (misc.normal_enemy_dps_mult, 2.5, 0.0),
        "Boss" => (misc.std_boss_dps_mult, 2.5, 0.0),
        "Uber" => (misc.uber_boss_dps_mult, 4.0, misc.uber_boss_pen),
        _ => (misc.pinnacle_boss_dps_mult, 2.5, misc.pinnacle_boss_pen),
    };
    let damage = &constants.monster_tables.damage;
    let base = damage.at_level(config::enemy_defense_level(env));
    let hit = (base * 1.5 * dps_mult).round();
    let chaos = (hit / chaos_divisor).round();
    ([hit, hit, hit, hit, chaos], penetration)
}

/// The defaults of the options by input name.
pub(in crate::calc) fn options(env: &Env, constants: &Poe2Constants) -> BTreeMap<String, f64> {
    let (damages, penetration) = damages(env, constants);
    let mut defaults = BTreeMap::from(
        [
            ("enemyCritChance", CRIT_CHANCE),
            (
                "enemyCritDamage",
                env.monster_constants.base_critical_hit_damage_bonus,
            ),
            ("enemySpeed", SKILL_TIME),
            ("enemyPhysicalOverwhelm", 0.0),
        ]
        .map(|(name, value)| (name.to_owned(), value)),
    );
    for (index, (name, damage)) in TYPE_NAMES.iter().zip(damages).enumerate() {
        defaults.insert(format!("enemy{name}Damage"), damage);
        if is_ele(index) {
            defaults.insert(format!("enemy{name}Pen"), penetration);
        }
    }
    defaults
}
