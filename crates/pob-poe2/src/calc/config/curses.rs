//! Curse effect and value scaling (`CalcPerform.lua:2491-2520`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use crate::calc::buffs::scale_one;
use crate::calc::setup::Env;

pub(in crate::calc) fn curse_multiplier(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    is_mark: bool,
    is_aura: bool,
) -> f64 {
    let enemy_cfg = EvalConfig::default();
    let mut inc = skill_db.sum(ModType::Inc, &["CurseEffect", "CurseEffectiveness"], cfg)
        + env
            .enemy_db
            .sum(ModType::Inc, &["CurseEffectOnSelf"], &enemy_cfg);
    if is_aura {
        inc += skill_db.sum(ModType::Inc, &["AuraEffect"], cfg);
    }
    let mut more = skill_db.more(&["CurseEffect", "CurseEffectiveness"], cfg)
        * (1.0 + skill_db.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0)
        * skill_db.more(&["Magnitude"], cfg);
    if is_mark {
        inc += skill_db.sum(ModType::Inc, &["MarkEffect"], cfg);
        more *= skill_db.more(&["MarkEffect"], cfg);
    } else {
        more *= env.enemy_db.more(&["CurseEffectOnSelf"], &enemy_cfg);
    }
    ((1.0 + inc / 100.0) * more).max(0.0)
}

/// Rounds half away from zero (`roundSymmetric`).
fn round_symmetric(value: f64) -> f64 {
    value.abs().round().copysign(value)
}

/// Scales a curse modifier. Upstream rounds whole values to the nearest integer for curses
/// (`ScaleAddList(..., true)`, `CalcPerform.lua:2519`).
pub(in crate::calc) fn scale_curse_mod(env: &Env, mut modifier: Mod, mult: f64) -> Mod {
    let precise = env
        .db
        .state
        .high_precision
        .get(&modifier.name)
        .is_some_and(|by_type| by_type.contains_key(&modifier.mod_type));
    match modifier.value {
        ModValue::Number(value)
            if value.fract() == 0.0
                && !precise
                && (mult - 1.0).abs() >= 1e-12
                && !modifier.tags.contains(&ModTag::Unscalable) =>
        {
            modifier.value = ModValue::Number(round_symmetric(value * mult));
            modifier
        }
        _ => scale_one(env, modifier, mult),
    }
}

#[cfg(test)]
mod tests {
    use super::round_symmetric;

    #[test]
    fn curse_values_round_symmetrically_to_whole_numbers() {
        assert_eq!(round_symmetric(-65.0 * 0.675), -44.0);
        assert_eq!(round_symmetric(0.5), 1.0);
        assert_eq!(round_symmetric(-0.5), -1.0);
    }
}
