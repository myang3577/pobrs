//! Ailment and stun thresholds, stun avoidance, and stun durations (`CalcDefence.lua`).

use pob_core::breakdown::lua_format::num;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{CalcOutput, Env, calcs, cfg, flag, number, sum};

fn threshold_pool_bonus(
    env: &Env,
    out: &CalcOutput,
    percent_mod: &str,
) -> calcs::stun::ThresholdPoolBonus {
    let use_mana = flag(env, "IndomitableWill");
    let pool = number(out, if use_mana { "Mana" } else { "EnergyShield" });
    let percent = sum(env, &[percent_mod]);
    calcs::stun::ThresholdPoolBonus {
        percent,
        pool,
        pool_name: if use_mana { "Mana" } else { "Energy Shield" },
        added: (pool * percent / 100.0).floor(),
    }
}

/// Writes `AilmentThreshold` and its breakdown (`CalcDefence.lua:2021-2046`).
pub(super) fn ailment_threshold(env: &Env, out: &mut CalcOutput) {
    let base = sum(env, &["AilmentThreshold"]);
    let inc = 1.0 + env.db.sum(ModType::Inc, &["AilmentThreshold"], &cfg()) / 100.0;
    let more = env.db.more(&["AilmentThreshold"], &cfg());
    let pool_bonus = threshold_pool_bonus(env, out, "AilmentThresholdFromEnergyShield");
    let total = (base + pool_bonus.added) * inc * more;
    out.set("AilmentThreshold", total);
    let chaos_inoculation = out.flag("ChaosInoculation") == Some(true);
    if let Some(b) = out.breakdown() {
        let base_cfg = EvalConfig {
            source: Some("Base".to_owned()),
            ..EvalConfig::default()
        };
        let from_life = env.db.sum(ModType::Base, &["AilmentThreshold"], &base_cfg);
        let values = calcs::stun::AilmentThreshold {
            from_life,
            chaos_inoculation,
            other_base: base - from_life,
            pool_bonus,
            inc,
            more,
            total,
        };
        calcs::stun::ailment_threshold(b, &values);
    }
}

/// Writes `StunThreshold` and its breakdown (`CalcDefence.lua:2805-2856`).
pub(super) fn stun_threshold(env: &Env, out: &mut CalcOutput) {
    let life = number(out, "Life");
    let es = number(out, "EnergyShield");
    let percent = |name: &str| sum(env, &[name]);
    let (base, source) = if flag(env, "StunThresholdBasedOnEnergyShieldInsteadOfLife") {
        let mult = percent("StunThresholdEnergyShieldPercent");
        (
            es * mult / 100.0,
            format!("{}% of Energy Shield", num(mult)),
        )
    } else if flag(env, "StunThresholdBasedOnManaInsteadOfLife") {
        let mult = percent("StunThresholdManaPercent");
        let base = number(out, "Mana") * mult / 100.0;
        (base, format!("{}% of Mana", num(mult)))
    } else if out.flag("ChaosInoculation") == Some(true) {
        (
            number(out, "LifeBeforeChaosInoculation"),
            "Life before Chaos Inoculation".to_owned(),
        )
    } else {
        (life, "Life".to_owned())
    };
    let pool_bonus = threshold_pool_bonus(env, out, "StunThresholdFromEnergyShield");
    let inc = 1.0 + env.db.sum(ModType::Inc, &["StunThreshold"], &cfg()) / 100.0;
    let more = env.db.more(&["StunThreshold"], &cfg());
    let total = (base + sum(env, &["StunThreshold"]) + pool_bonus.added) * inc * more;
    out.set("StunThreshold", total);
    if let Some(b) = out.breakdown() {
        let base = calcs::stun::ThresholdBase {
            value: base,
            source,
            pool_bonus,
        };
        calcs::stun::threshold(b, &env.db, &base, (inc, more, total));
    }
}

/// Writes `StunAvoidChance`: energy shield above the total hit taken halves the stun chance.
pub(in crate::calc::ehp) fn stun_avoid_chance(
    env: &Env,
    out: &mut CalcOutput,
    total_taken_hit: f64,
) {
    let mut not_avoided = if flag(env, "StunImmune") {
        0.0
    } else {
        100.0 - sum(env, &["AvoidStun"]).min(100.0)
    };
    if number(out, "EnergyShield") > total_taken_hit && !flag(env, "EnergyShieldProtectsMana") {
        not_avoided *= 0.5;
    }
    out.set("StunAvoidChance", 100.0 - not_avoided);
    out.set(
        "InterruptStunAvoidChance",
        sum(env, &["AvoidInterruptStun"]).min(100.0),
    );
    self_stun_chance(env, out, not_avoided);
    stun_durations(env, out, 100.0 - not_avoided >= 100.0);
}

fn self_stun_chance(env: &Env, out: &mut CalcOutput, not_avoided: f64) {
    let thresh = number(out, "StunThreshold");
    let cat = env.config.text("enemyDamageType").unwrap_or("Average");
    let mut eff_dmg = number(out, "totalTakenHit") + number(out, "PhysicalTakenHit") * 0.25;
    let phys_mult = env.misc.physical_stun_mult;
    let melee_mult = env.misc.melee_stun_mult;
    if cat == "Average" {
        eff_dmg *= phys_mult;
    } else {
        eff_dmg *= phys_mult * (1.0 + melee_mult * 3.0) / 4.0;
    }
    let base_mult = env.misc.stun_base_mult;
    let min_needed = env.misc.min_stun_chance_needed;
    // A threshold of zero makes every hit stun.
    let base_chance = (base_mult * eff_dmg / thresh.max(0.0)).min(100.0);
    let self_stun = if base_chance >= min_needed {
        base_chance * not_avoided / 100.0
    } else {
        0.0
    };
    out.set("SelfStunChance", self_stun);
    if let Some(b) = out.breakdown() {
        let stun = pob_core::breakdown::defense::SelfStun {
            base_mult,
            damage: eff_dmg,
            threshold: thresh,
            base_chance,
            min_chance: min_needed,
            stuns_at_min: true,
            not_avoid: not_avoided,
            chance: self_stun,
        };
        pob_core::breakdown::defense::self_stun(b, &stun);
    }
}

/// `StunDuration` and `BlockDuration` (`CalcDefence.lua:2800-2815`).
fn stun_durations(env: &Env, out: &mut CalcOutput, immune: bool) {
    let durations = (!immune).then(|| {
        let tick = env.misc.server_tick_rate;
        let base = if env.is_minion {
            let own = env.db.override_val(&["StunDuration"], &cfg());
            own.and_then(|value| value.as_number())
                .unwrap_or(env.misc.minion_base_stun_duration)
        } else {
            env.misc.stun_base_duration
        };
        let inc = |names: &[&str]| 1.0 + env.db.sum(ModType::Inc, names, &cfg()) / 100.0;
        let duration = inc(&["StunDuration"]);
        let ticks = |recovery: f64| {
            if recovery > 0.0 {
                (base * duration / recovery * tick).ceil() / tick
            } else {
                f64::INFINITY
            }
        };
        let stun_recovery = inc(&["StunRecovery"]);
        let block_recovery = inc(&["StunRecovery", "BlockRecovery"]);
        calcs::stun::Durations {
            base,
            duration,
            stun_recovery,
            block_recovery,
            stun: ticks(stun_recovery),
            block: ticks(block_recovery),
        }
    });
    out.set("StunDuration", durations.as_ref().map_or(0.0, |d| d.stun));
    out.set("BlockDuration", durations.as_ref().map_or(0.0, |d| d.block));
    if let Some(b) = out.breakdown() {
        calcs::stun::durations(b, durations.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::{CalcOutput, Env, ailment_threshold, self_stun_chance, stun_threshold};
    use pob_core::breakdown::Breakdowns;
    use pob_core::mod_db::{Mod, ModStore, ModType};

    /// A chance equal to `MinStunChanceNeeded` stuns: 200% x 100 damage / 1000 threshold = 20%.
    #[test]
    fn a_chance_at_the_minimum_stuns() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let env = Env::new(&constants, &parser);
        let mut out = CalcOutput {
            breakdowns: Some(Breakdowns::default()),
            ..CalcOutput::default()
        };
        out.set("StunThreshold", 1000.0);
        out.set("totalTakenHit", 100.0);
        self_stun_chance(&env, &mut out, 50.0);
        assert_eq!(out.number("SelfStunChance"), Some(10.0));
        out.set("StunThreshold", 1001.0);
        self_stun_chance(&env, &mut out, 50.0);
        assert_eq!(out.number("SelfStunChance"), Some(0.0));
        let lines = out
            .breakdowns
            .as_ref()
            .map(|b| b.lines_of("SelfStunChance"));
        assert_eq!(
            lines.and_then(<[String]>::last).map(String::as_str),
            Some("Stun Chance has to be at least 20% to stun.")
        );
        Ok(())
    }

    #[test]
    fn threshold_pool_bonuses_follow_indomitable_will_and_floor_before_scaling()
    -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let make_env = |indomitable: bool| {
            let mut env = Env::new(&constants, &parser);
            env.db
                .add_mod(Mod::number("AilmentThreshold", ModType::Base, 100.0).with_source("Base"));
            env.db
                .add_mod(Mod::number("AilmentThreshold", ModType::Base, 25.0).with_source("Tree"));
            env.db
                .add_mod(Mod::number("AilmentThreshold", ModType::Inc, 100.0));
            env.db.add_mod(Mod::number(
                "AilmentThresholdFromEnergyShield",
                ModType::Base,
                15.0,
            ));
            env.db.add_mod(Mod::number(
                "StunThresholdFromEnergyShield",
                ModType::Base,
                15.0,
            ));
            if indomitable {
                env.db.add_mod(Mod::flag("IndomitableWill"));
            }
            env
        };

        let mut out = CalcOutput {
            breakdowns: Some(Breakdowns::default()),
            ..CalcOutput::default()
        };
        out.set("Life", 200.0);
        out.set("EnergyShield", 333.0);
        out.set("Mana", 505.0);
        let env = make_env(false);
        ailment_threshold(&env, &mut out);
        stun_threshold(&env, &mut out);
        // floor(333 * 15 / 100) = 49
        assert_eq!(out.number("AilmentThreshold"), Some((125.0 + 49.0) * 2.0));
        assert_eq!(out.number("StunThreshold"), Some(200.0 + 49.0));
        assert_eq!(
            out.breakdowns
                .as_ref()
                .map(|b| b.lines_of("AilmentThreshold")),
            Some(
                &[
                    "100 ^8(base from Life)".to_owned(),
                    "+25 ^8(from other modifiers)".to_owned(),
                    "+ 49 ^8(15% of 333 Energy Shield, rounded down)".to_owned(),
                    "x 2.00 ^8(increased/reduced)".to_owned(),
                    "= 348.00".to_owned(),
                ][..]
            )
        );
        assert_eq!(
            out.breakdowns.as_ref().map(|b| b.lines_of("StunThreshold")),
            Some(
                &[
                    "200 ^8(base from Life)".to_owned(),
                    "+ 49 ^8(15% of 333 Energy Shield, rounded down)".to_owned(),
                ][..]
            )
        );

        let indomitable_env = make_env(true);
        ailment_threshold(&indomitable_env, &mut out);
        stun_threshold(&indomitable_env, &mut out);
        // floor(505 * 15 / 100) = 75
        assert_eq!(out.number("AilmentThreshold"), Some((125.0 + 75.0) * 2.0));
        assert_eq!(out.number("StunThreshold"), Some(200.0 + 75.0));
        assert_eq!(
            out.breakdowns.as_ref().map(|b| b.lines_of("StunThreshold")),
            Some(
                &[
                    "200 ^8(base from Life)".to_owned(),
                    "+ 75 ^8(15% of 505 Mana, rounded down)".to_owned(),
                ][..]
            )
        );
        Ok(())
    }
}
