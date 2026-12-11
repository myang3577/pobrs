//! The numbers that apply while the number options of the enemy are empty.

use std::collections::BTreeMap;

use crate::calc::Poe2GameData;
use crate::calc::ehp;
use crate::calc::setup::Env;

/// The defaults by input name. The boss tier, the enemy level, and the boss skill set them.
pub(in crate::calc) fn of_build(env: &Env, game: Poe2GameData<'_>) -> BTreeMap<String, f64> {
    let constants = game.constants;
    let boss = super::boss_tier(env);
    let (elemental, chaos) = super::default_resists(boss);
    let (armour, evasion) = super::default_defences(constants, boss, super::defence_level(env));
    let level = super::default_level(env).min(env.misc.max_enemy_level);
    let mut defaults = BTreeMap::from(
        [
            ("enemyLevel", f64::from(level)),
            ("enemyArmour", armour),
            ("enemyEvasion", evasion),
            ("enemyFireResist", elemental),
            ("enemyColdResist", elemental),
            ("enemyLightningResist", elemental),
            ("enemyChaosResist", chaos),
        ]
        .map(|(name, value)| (name.to_owned(), value)),
    );
    defaults.extend(ehp::enemy_option_defaults(env, constants));
    let skill = super::boss_skill::defaults(env, &game.data.boss_skills, constants);
    defaults.extend(
        skill
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value)),
    );
    defaults
}
