//! Damage in player versus player combat (`CalcOffence.lua:3907-3966`,
//! `CalcDefence.lua:3146-3160`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore};
use pob_data_gen::constants::Poe1MiscConstants;

use super::super::skill::MainSkill;
use super::super::timing::{dps_multiplier, hit_rate};
use super::hands::Passes;
use crate::calc::modlib::skill_data_num;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Highest time of a use that the scaling accepts, in seconds.
const MAX_TIME: f64 = 2_147_483_647.0;

/// Damage `damage` of a use that takes `time` seconds, after the scaling of player versus player
/// combat. `non_elemental` is the share of physical and chaos damage.
pub(in crate::calc) fn scaled_damage(
    misc: &Poe1MiscConstants,
    damage: f64,
    time: f64,
    non_elemental: f64,
) -> f64 {
    let portion = |exponent: f64, divisor: f64, share: f64| {
        (damage / time / divisor).powf(exponent) * time * divisor * share
    };
    portion(
        misc.pvp_non_elemental_exponent,
        misc.pvp_non_elemental_divisor,
        non_elemental,
    ) + portion(
        misc.pvp_elemental_exponent,
        misc.pvp_elemental_divisor,
        1.0 - non_elemental,
    )
}

/// Sets the player versus player damage of each hit pass of a skill when the config has its
/// scaling. The output `out` of the skill is the pass of a skill that does not hit with two
/// weapons.
pub(in crate::calc::offence) fn apply(
    env: &Env<'_>,
    primary: (&MainSkill<'_>, &ModDB<'_>, &EvalConfig),
    passes: &mut Passes<'_, '_>,
    out: &mut Poe1CalcOutput,
) {
    let scaling = env.config.flag("PvpScaling");
    let speeds = (hit_rate(out), out.stat("ActionSpeedMod"));
    match &mut passes.hands {
        Some((main, off)) => {
            if scaling {
                calculate(env, primary, speeds, main);
                calculate(env, (off.skill, &off.db, &off.cfg), speeds, &mut off.out);
            }
            for stat in ["PvpAverageDamage", "PvpTotalDPS"] {
                let total = main.stat(stat) + off.out.stat(stat);
                out.set(
                    stat,
                    if passes.double_hits {
                        total
                    } else {
                        total / 2.0
                    },
                );
            }
        }
        None if scaling => calculate(env, primary, speeds, out),
        None => {}
    }
}

/// Sets `PvpAverageHit`, `PvpAverageDamage`, and `PvpTotalDPS` of the hit pass `pass`, with the
/// hit rate and the action speed of the skill.
fn calculate(
    env: &Env<'_>,
    (skill, db, cfg): (&MainSkill<'_>, &ModDB<'_>, &EvalConfig),
    (speed, action_speed): (f64, f64),
    pass: &mut Poe1CalcOutput,
) {
    let cooldown = skill_data_num(db, cfg, "cooldown").or_else(|| skill.level?.cooldown);
    let time = if let Some(ms) = env.config.input_number("multiplierPvpTvalueOverride") {
        ms / 1000.0
    } else {
        let own = |name: &str| pass.stats.get(name).copied().unwrap_or(1.0) / action_speed;
        let time = if let Some(cooldown) = cooldown {
            cooldown
        } else if skill.has_flag("mine") {
            own("MineLayingTime")
        } else if skill.has_flag("trap") {
            own("TrapThrowingTime")
        } else {
            1.0 / (speed / action_speed) * db.more(&["PvpTvalueMultiplier"], cfg)
        };
        if time > MAX_TIME { 1.0 } else { time }
    };
    let non_elemental = (pass.stat("PhysicalHitAverage") + pass.stat("ChaosHitAverage"))
        / (pass.stat("TotalMin") + pass.stat("TotalMax"))
        * 2.0;
    let misc = &env.constants.misc;
    let hit = scaled_damage(misc, pass.stat("AverageHit"), time, non_elemental)
        * db.more(&["PvpDamageMultiplier"], cfg);
    let damage = hit * pass.stat("HitChance") / 100.0;
    let dps = damage * speed * dps_multiplier(db, cfg);
    // Upstream replaces a value that is not a number with 0.
    let finite = |value: f64| if value.is_nan() { 0.0 } else { value };
    pass.set("PvpAverageHit", finite(hit));
    pass.set("PvpAverageDamage", finite(damage));
    pass.set("PvpTotalDPS", finite(dps));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn misc() -> Result<Poe1MiscConstants, Box<dyn std::error::Error>> {
        Ok(pob_fixtures::poe1_constants()?.misc)
    }

    #[test]
    fn a_fire_hit_scales_with_the_elemental_constants() -> Result<(), Box<dyn std::error::Error>> {
        // Upstream: level 1 Fireball with `multiplierPvpTvalueOverride` 1000 hits for 11.7875 and
        // has `PvpAverageHit` 25.919167289267, after its PvP damage multiplier of -30%.
        let hit = scaled_damage(&misc()?, 11.7875, 1.0, 0.0) * 0.7;
        assert!((hit - 25.919_167_289_267).abs() < 1e-9, "{hit}");
        Ok(())
    }

    #[test]
    fn a_physical_hit_scales_with_the_other_constants() -> Result<(), Box<dyn std::error::Error>> {
        // Upstream: the default enemy hit of 7.105 physical damage every 0.7 seconds has
        // `PvPTotalTakenHit` 18.159670458159.
        let hit = scaled_damage(&misc()?, 7.105, 0.7, 1.0);
        assert!((hit - 18.159_670_458_159).abs() < 1e-9, "{hit}");
        Ok(())
    }
}
