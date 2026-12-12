//! Small outputs of `CalcPerform.lua` and `CalcDefence.lua` that only read modifiers: warcry
//! power, loot, flask and tincture effects, reservation efficiency, passive tree increases,
//! current ailment effects, and the enemy skill time.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use super::super::breakdown::calcs::defence::ehp;
use super::super::breakdown::calcs::defence::taken::{self, EnemyDamage};
use super::super::offence::pvp_scaled_damage;
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::cfg;
use super::pools::{DAMAGE_TYPES, enemy_converted_damage_mult, enemy_damage_mult};

fn player_cfg() -> EvalConfig {
    EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    }
}

fn sum(env: &Env<'_>, kind: ModType, names: &[&str], cfg: &EvalConfig) -> f64 {
    env.db.sum(kind, names, cfg)
}

/// Power of the enemies that a warcry counts.
pub(super) fn warcry_power(env: &Env<'_>) -> f64 {
    let cfg = cfg();
    env.db
        .override_val(&["WarcryPower"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| sum(env, ModType::Base, &["WarcryPower"], &cfg))
}

/// Sets the outputs that need no earlier stage.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    out.set("WarcryPower", warcry_power(env));
    loot(env, out);
    flasks(env, out);
    out.set("TinctureEffect", env.flask_recoveries.tincture_effect());
    out.set_flag(
        "GuardSkillActive",
        env.db.state.conditions.get("AffectedByGuardSkill") == Some(&true),
    );
    for pool in ["Life", "Mana"] {
        let name = format!("{pool}ReservationEfficiency");
        out.set(
            &name,
            sum(env, ModType::Inc, &[&name, "ReservationEfficiency"], &cfg),
        );
    }
    let tree = EvalConfig {
        source: Some("Tree".to_owned()),
        ..EvalConfig::default()
    };
    for (name, mods) in [
        ("Life", &["Life"][..]),
        ("Mana", &["Mana"]),
        ("Armour", &["Armour", "ArmourAndEvasion"]),
        ("Evasion", &["Evasion", "ArmourAndEvasion"]),
        ("EnergyShield", &["EnergyShield"]),
    ] {
        out.set(
            &format!("Spec:{name}Inc"),
            sum(env, ModType::Inc, mods, &tree),
        );
    }
}

/// Loot modifiers that only apply when the specific bonus is present (`CalcPerform.lua:1549`).
fn loot(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    for (name, specific, general) in [
        (
            "LootQuantityNormalEnemies",
            "LootQuantityNormalEnemies",
            "LootQuantity",
        ),
        (
            "LootRarityMagicEnemies",
            "LootRarityMagicEnemies",
            "LootRarity",
        ),
    ] {
        let specific = sum(env, ModType::Inc, &[specific], &cfg);
        let value = if specific > 0.0 {
            specific + sum(env, ModType::Inc, &[general], &cfg)
        } else {
            0.0
        };
        out.set(name, value);
    }
}

/// Flask effect and charge generation (`CalcPerform.lua:1642`).
fn flasks(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let charge_gen = env.flask_recoveries.charge_gen;
    out.set(
        "FlaskEffect",
        sum(env, ModType::Inc, &["FlaskEffect"], &player_cfg()),
    );
    out.set("FlaskChargeGen", charge_gen.total);
    out.set("LifeFlaskChargeGen", charge_gen.life);
    out.set("ManaFlaskChargeGen", charge_gen.mana);
    out.set("UtilityFlaskChargeGen", charge_gen.utility);
    out.set("FlaskChargeOnCritChance", charge_gen.on_crit_chance);
    out.set(
        "TinctureEffect",
        sum(env, ModType::Inc, &["TinctureEffect"], &player_cfg()),
    );
    out.set("TinctureLimit", env.flask_recoveries.tincture_limit());
}

/// `enemySkillTime` and `EHPSurvivalTime` (`CalcDefence.lua:2993`). Needs `TotalNumberOfHits`.
pub(super) fn survival_time(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    if env.enemy.damage_type == "DamageOverTime" {
        return;
    }
    let cfg = cfg();
    let speed = env.enemy.skill_time_ms;
    let speed_inc = env.enemy_db.sum(ModType::Inc, &["Speed"], &cfg);
    let action_speed = action_speed_mod(env);
    let speed_scale = 1.0 + speed_inc / 100.0;
    let time = if speed_scale > 0.0 && action_speed > 0.0 {
        speed / speed_scale / 1000.0 / action_speed
    } else {
        0.0
    };
    out.set("enemySkillTime", time);
    let hits = out.stat("TotalNumberOfHits");
    out.set_unbounded("EHPSurvivalTime", hits * time);
    if let Some(b) = out.breakdown() {
        ehp::survival_time(b, hits, time);
    }
}

/// `PvPTotalTakenHit`: the hit of the enemy after the scaling of player versus player combat, when
/// the config has it (`CalcDefence.lua:3146-3160`).
pub(super) fn pvp_taken(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    if !env.config.flag("PvpScaling") {
        return;
    }
    let time = out.stats.get("enemySkillTime").copied().unwrap_or(1.0);
    let multiplier = env
        .config
        .input_number("enemyMultiplierPvpDamage")
        .unwrap_or(100.0)
        / 100.0;
    let taken = out.stat("totalTakenHit");
    let non_elemental = (out.stat("PhysicalTakenHit") + out.stat("ChaosTakenHit")) / taken;
    let misc = &env.constants.misc;
    let hit = pvp_scaled_damage(misc, taken, time, non_elemental) * multiplier;
    out.set("PvPTotalTakenHit", hit);
}

/// `calcs.actionSpeedMod` of the enemy.
pub(in crate::calc) fn action_speed_mod(env: &Env<'_>) -> f64 {
    let cfg = cfg();
    let db = &env.enemy_db;
    let minimum = db.max_val(&["MinimumActionSpeed"], &cfg).unwrap_or(0.0);
    let temporal = db
        .sum(ModType::Inc, &["TemporalChainsActionSpeed"], &cfg)
        .max(-TEMPORAL_CHAINS_CAP);
    let mut speed = (1.0 + (temporal + db.sum(ModType::Inc, &["ActionSpeed"], &cfg)) / 100.0)
        .max(minimum / 100.0);
    if let Some(reduction) = db.max_val(&["MaximumActionSpeedReduction"], &cfg) {
        speed = speed.min((100.0 - reduction) / 100.0);
    }
    speed
}

/// `data.misc.TemporalChainsEffectCap`.
const TEMPORAL_CHAINS_CAP: f64 = 75.0;

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModType};

    use super::*;
    use crate::calc::setup::test_env;

    #[test]
    fn survival_time_stays_finite_when_enemy_speed_or_action_speed_reaches_zero()
    -> Result<(), Box<dyn std::error::Error>> {
        let inputs = test_env::empty_inputs()?;
        let mut env = inputs.env()?;
        env.enemy_db
            .add_mod(Mod::number("Speed", ModType::Inc, -100.0));
        env.enemy_db
            .add_mod(Mod::number("ActionSpeed", ModType::Inc, -100.0));
        let mut out = Poe1CalcOutput::default();
        out.set("TotalNumberOfHits", 5.0);
        survival_time(&env, &mut out);
        assert!(out.stat("enemySkillTime").is_finite());
        assert!(out.stat("EHPSurvivalTime").is_finite());
        assert_eq!(out.stat("enemySkillTime"), 0.0);
        assert_eq!(out.stat("EHPSurvivalTime"), 0.0);
        Ok(())
    }
}

/// `EnemyCritChance` (`CalcDefence.lua:1763`).
fn enemy_crit_chance(env: &Env<'_>, cfg_evade: f64) -> f64 {
    let cfg = EvalConfig::default();
    if env.enemy_db.flag(&["NeverCrit"], &cfg) {
        return 0.0;
    }
    if env.enemy_db.flag(&["AlwaysCrit"], &cfg) {
        return 100.0;
    }
    let inc = env.db.sum(ModType::Inc, &["EnemyCritChance"], &cfg)
        + env.enemy_db.sum(ModType::Inc, &["CritChance"], &cfg);
    (env.enemy.crit_chance * (1.0 + inc / 100.0) * (1.0 - cfg_evade / 100.0)).clamp(0.0, 100.0)
}

fn enemy_cfg() -> EvalConfig {
    EvalConfig {
        keyword_flags: KeywordFlags::from_bits(!KeywordFlags::MATCH_ALL.bits()),
        ..EvalConfig::default()
    }
}

fn physical_conversion(db: &dyn ModStore, skill_bonus: f64) -> (f64, [f64; 5]) {
    let cfg = enemy_cfg();
    let mut skill = [0.0; 5];
    let mut other = [0.0; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        skill[i] = db
            .sum(
                ModType::Base,
                &[&format!("PhysicalDamageSkillConvertTo{kind}")],
                &cfg,
            )
            .max(0.0);
        other[i] = db
            .sum(
                ModType::Base,
                &[&format!("PhysicalDamageConvertTo{kind}")],
                &cfg,
            )
            .max(0.0);
    }
    let skill_total: f64 = skill.iter().sum();
    let other_total: f64 = other.iter().sum();
    let skill_scale = if skill_total > 100.0 {
        100.0 / skill_total
    } else {
        1.0
    };
    let other_scale = if other_total > 0.0 {
        ((100.0 - skill_total.min(100.0)) / other_total).min(1.0)
    } else {
        0.0
    };
    let total = skill_total * skill_scale + other_total * other_scale;
    let mut converted = [0.0; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let gain = db.sum(
            ModType::Base,
            &[&format!("PhysicalDamageGainAs{kind}")],
            &cfg,
        );
        let bonus = if *kind == "Chaos" { 1.0 } else { skill_bonus };
        converted[i] = (other[i] * other_scale + skill[i] * skill_scale * bonus + gain) / 100.0;
    }
    (total / 100.0, converted)
}

pub(super) fn record_enemy_damage(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    cfg_evade: f64,
) -> (f64, [f64; 5]) {
    out.set("totalEnemyDamageIn", 0.0);
    out.set("totalEnemyDamage", 0.0);
    if env.enemy.damage_type == "DamageOverTime" {
        // Damage over time is not a hit: the enemy deals no hit damage and cannot crit.
        for kind in DAMAGE_TYPES {
            out.set(&format!("{kind}EnemyDamage"), 0.0);
        }
        return (0.0, [0.0; 5]);
    }
    let crit_chance = enemy_crit_chance(env, cfg_evade);
    let crit_red = out.stat("CritExtraDamageReduction");
    let crit_damage = env.enemy.crit_damage
        + env
            .enemy_db
            .sum(ModType::Base, &["CritMultiplier"], &EvalConfig::default());
    let crit_effect =
        1.0 + crit_chance / 100.0 * (crit_damage.max(0.0) / 100.0) * (1.0 - crit_red / 100.0);
    out.set("EnemyCritChance", crit_chance);
    out.set("EnemyCritEffect", crit_effect);

    let mut enemy_dmg = [0.0; 5];
    let mut total_enemy_in = 0.0;
    let cfg = enemy_cfg();
    let phys_raw = env.enemy.damage("Physical")
        + (env
            .enemy_db
            .sum(ModType::Base, &["PhysicalMin", "PhysicalMax"], &cfg)
            / 2.0);
    let skill_bonus = 1.0
        + env
            .constants
            .monster_tables
            .phys_conversion_multi
            .at_level(env.enemy_level)
            / 100.0;
    let (converted_total, converted) = physical_conversion(&env.enemy_db, skill_bonus);
    let mut lines: [EnemyDamage; 5] = Default::default();
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let raw = env.enemy.damage(kind)
            + env.enemy_db.sum(
                ModType::Base,
                &[&format!("{kind}Min"), &format!("{kind}Max")],
                &cfg,
            ) / 2.0;
        total_enemy_in += raw;
        let remaining = if *kind == "Physical" {
            1.0 - converted_total
        } else {
            1.0
        };
        let mult = enemy_damage_mult(&env.enemy_db, kind);
        let scaled = (raw * remaining * mult
            + phys_raw
                * converted[i]
                * enemy_converted_damage_mult(&env.enemy_db, kind, "Physical"))
            * crit_effect;
        enemy_dmg[i] = scaled;
        lines[i] = EnemyDamage {
            configured: env
                .config
                .input_number(&format!("enemy{kind}Damage"))
                .is_some(),
            raw,
            mult,
            crit_effect,
            total: scaled,
        };
        out.set(&format!("{kind}EnemyDamage"), scaled);
    }
    out.set("totalEnemyDamageIn", total_enemy_in);
    out.set("totalEnemyDamage", enemy_dmg.iter().sum());
    if let Some(b) = out.breakdown() {
        taken::enemy_damage(b, &lines);
    }
    (total_enemy_in, enemy_dmg)
}

#[cfg(test)]
mod conversion_tests {
    use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};

    use super::physical_conversion;

    #[test]
    fn skill_conversion_has_priority_and_gain_is_not_capped() {
        let mut db = ModDB::new();
        db.add_mod(Mod::number(
            "PhysicalDamageSkillConvertToCold",
            ModType::Base,
            60.0,
        ));
        db.add_mod(Mod::number(
            "PhysicalDamageConvertToFire",
            ModType::Base,
            80.0,
        ));
        db.add_mod(Mod::number(
            "PhysicalDamageGainAsChaos",
            ModType::Base,
            20.0,
        ));
        let (total, converted) = physical_conversion(&db, 1.5);
        assert!((total - 1.0).abs() < 1e-9);
        assert!((converted[2] - 0.9).abs() < 1e-9);
        assert!((converted[3] - 0.4).abs() < 1e-9);
        assert!((converted[4] - 0.2).abs() < 1e-9);
    }

    #[test]
    fn physical_conversion_matches_keyword_flagged_enemy_mods() {
        let mut db = ModDB::new();
        db.add_mod(
            Mod::number("PhysicalDamageGainAsFire", ModType::Base, 25.0)
                .with_keyword_flags(super::KeywordFlags::ATTACK),
        );
        let (_, converted) = physical_conversion(&db, 1.0);
        assert!((converted[3] - 0.25).abs() < 1e-9);
    }
}
