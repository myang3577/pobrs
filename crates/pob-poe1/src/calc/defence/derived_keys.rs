//! Small outputs of `CalcPerform.lua` and `CalcDefence.lua` that only read modifiers: warcry
//! power, loot, flask and tincture effects, reservation efficiency, passive tree increases,
//! current ailment effects, and the enemy skill time.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::gear;
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::cfg;
use super::pools::{DAMAGE_TYPES, enemy_converted_damage_mult, enemy_damage_mult};
use crate::calc::enemy;

/// Default enemy attack or cast time in milliseconds (`enemySpeed`).
const DEFAULT_ENEMY_SPEED: f64 = 700.0;
fn player_cfg() -> EvalConfig {
    EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    }
}

fn sum(env: &Env<'_>, kind: ModType, names: &[&str], cfg: &EvalConfig) -> f64 {
    env.db.sum(kind, names, cfg)
}

/// Sets the outputs that need no earlier stage.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let base = |name: &str| sum(env, ModType::Base, &[name], &cfg);
    let warcry = env
        .db
        .override_val(&["WarcryPower"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| base("WarcryPower"));
    out.set("WarcryPower", warcry);
    loot(env, out);
    flasks(env, out);
    out.set(
        "TinctureEffect",
        sum(env, ModType::Inc, &["TinctureEffect"], &player_cfg()),
    );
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
    let cfg = cfg();
    let base = |name: &str| sum(env, ModType::Base, &[name], &cfg);
    let used = gear::flasks(env.doc)
        .into_iter()
        .filter(|(_, active)| *active)
        .count();
    let empty = 5_usize.saturating_sub(used);
    let per_empty =
        base("FlaskChargesGeneratedPerEmptyFlask") * f64::from(u32::try_from(empty).unwrap_or(5));
    let total = base("FlaskChargesGenerated") + per_empty;
    out.set(
        "FlaskEffect",
        sum(env, ModType::Inc, &["FlaskEffect"], &player_cfg()),
    );
    out.set("FlaskChargeGen", total);
    out.set(
        "LifeFlaskChargeGen",
        total + base("LifeFlaskChargesGenerated"),
    );
    out.set(
        "ManaFlaskChargeGen",
        total + base("ManaFlaskChargesGenerated"),
    );
    out.set(
        "UtilityFlaskChargeGen",
        total + base("UtilityFlaskChargesGenerated"),
    );
    out.set(
        "FlaskChargeOnCritChance",
        base("FlaskChargeOnCritChance").min(100.0),
    );
}

/// `enemySkillTime` and `EHPSurvivalTime` (`CalcDefence.lua:2993`). Needs `TotalNumberOfHits`.
pub(super) fn survival_time(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let speed = env
        .config
        .number("enemySpeed")
        .unwrap_or(DEFAULT_ENEMY_SPEED);
    let speed_inc = env.enemy_db.sum(ModType::Inc, &["Speed"], &cfg);
    let action_speed = action_speed_mod(env);
    let speed_scale = 1.0 + speed_inc / 100.0;
    let time = if speed_scale > 0.0 && action_speed > 0.0 {
        speed / speed_scale / 1000.0 / action_speed
    } else {
        0.0
    };
    out.set("enemySkillTime", time);
    let survival = out.stat("TotalNumberOfHits") * time;
    if survival.is_finite() {
        out.set("EHPSurvivalTime", survival);
    }
}

/// `calcs.actionSpeedMod` of the enemy.
fn action_speed_mod(env: &Env<'_>) -> f64 {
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
        let (doc, tree, data) = test_env::empty_inputs()?;
        let mut env = test_env::empty_env(&doc, &tree, &data)?;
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

fn physical_conversion(db: &dyn ModStore, skill_bonus: f64) -> (f64, [f64; 5]) {
    let cfg = EvalConfig::default();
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
    let crit_effect =
        1.0 + crit_chance / 100.0 * (env.enemy.crit_damage / 100.0) * (1.0 - crit_red / 100.0);
    out.set("EnemyCritChance", crit_chance);
    out.set("EnemyCritEffect", crit_effect);

    let mut enemy_dmg = [0.0; 5];
    let mut total_enemy_in = 0.0;
    let cfg = EvalConfig::default();
    let phys_raw = env.enemy.damage("Physical").unwrap_or(0.0)
        + (env
            .enemy_db
            .sum(ModType::Base, &["PhysicalMin", "PhysicalMax"], &cfg)
            / 2.0);
    let skill_bonus = 1.0
        + enemy::table_value(
            env.constants,
            "monsterPhysConversionMultiTable",
            env.enemy_level,
        )
        .unwrap_or(0.0)
            / 100.0;
    let (converted_total, converted) = physical_conversion(&env.enemy_db, skill_bonus);
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let raw = env.enemy.damage(kind).unwrap_or(0.0)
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
        let scaled = (raw * remaining * enemy_damage_mult(&env.enemy_db, kind)
            + phys_raw
                * converted[i]
                * enemy_converted_damage_mult(&env.enemy_db, kind, "Physical"))
            * crit_effect;
        enemy_dmg[i] = scaled;
        out.set(&format!("{kind}EnemyDamage"), scaled);
    }
    out.set("totalEnemyDamageIn", total_enemy_in);
    out.set("totalEnemyDamage", enemy_dmg.iter().sum());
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
}
