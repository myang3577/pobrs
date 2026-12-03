//! Core offence of the main skill: speed, critical strikes, hit chance, and damage
//! (`CalcOffence`). Support gems, conversion, and enemy mitigation are not applied.

mod damage;
mod skill;

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use self::skill::MainSkill;
use super::enemy;
use super::modlib::{modifier, round};
use super::output::Poe1CalcOutput;
use super::setup::Env;

const SERVER_TICK_RATE: f64 = 1.0 / 0.033;

/// `calcs.hitChance`.
fn hit_chance(evasion: f64, accuracy: f64) -> f64 {
    if accuracy < 0.0 {
        return 5.0;
    }
    let raw = accuracy / (accuracy + (evasion / 5.0).powf(0.9)) * 125.0;
    round(raw).clamp(5.0, 100.0)
}

fn speed(env: &Env<'_>, skill: &MainSkill<'_>, cfg: &EvalConfig, action_speed: f64) -> f64 {
    let inc = env.db.sum(ModType::Inc, &["Speed"], cfg);
    let more = env.db.more(&["Speed"], cfg) * skill.speed_more();
    let rate = round((1.0 + inc / 100.0) * more * 100.0) / 100.0;
    let base_time = skill.base_time(env);
    if base_time <= 0.0 {
        return 0.0;
    }
    let total = base_time / rate
        + env
            .db
            .sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg);
    (action_speed / total).min(SERVER_TICK_RATE)
}

fn crit(env: &Env<'_>, skill: &MainSkill<'_>, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if env.db.flag(&["NeverCrit"], cfg) {
        out.set("CritChance", 0.0);
        out.set("CritMultiplier", 0.0);
        return;
    }
    let base = skill.base_crit(env);
    let added = env.db.sum(ModType::Base, &["CritChance"], cfg);
    let inc = env.db.sum(ModType::Inc, &["CritChance"], cfg);
    let more = env.db.more(&["CritChance"], cfg);
    let cap = env
        .db
        .sum(ModType::Base, &["CritChanceCap"], &EvalConfig::default())
        .max(0.0);
    let chance = (round((base + added) * (1.0 + inc / 100.0) * more * 100.0) / 100.0).min(cap);
    out.set(
        "CritChance",
        if base + added > 0.0 {
            chance.max(0.0)
        } else {
            chance
        },
    );
    let mut extra = env.db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0;
    extra *= (1.0 + env.db.sum(ModType::Inc, &["CritMultiplier"], cfg) / 100.0)
        * env.db.more(&["CritMultiplier"], cfg);
    out.set("CritMultiplier", 1.0 + extra.max(0.0));
}

/// Sets `Speed`, `CritChance`, `CritMultiplier`, `AccuracyHitChance`, `AverageDamage`, and
/// `TotalDPS` for the main skill. Builds without an active skill get no offence stats.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let Some(skill) = MainSkill::resolve(env) else {
        return;
    };
    let cfg = skill.config();
    let action_speed = out.stat("ActionSpeedMod").max(f64::EPSILON);
    let skill_speed = speed(env, &skill, &cfg, action_speed);
    out.set("Speed", skill_speed);
    crit(env, &skill, &cfg, out);
    let hit = if skill.is_attack() {
        let accuracy = round(super::modlib::value(&env.db, &cfg, "Accuracy"));
        let evasion = enemy::evasion(env.enemy_level);
        hit_chance(evasion, accuracy) * modifier(&env.db, &cfg, &["HitChance"])
    } else {
        100.0
    };
    out.set("AccuracyHitChance", hit);
    let average_hit = damage::average_hit(
        env,
        &skill,
        out.stat("CritChance"),
        out.stat("CritMultiplier"),
    );
    let average = average_hit * hit / 100.0;
    out.set("AverageHit", average_hit);
    out.set("AverageDamage", average);
    out.set("TotalDPS", average * skill_speed);
}
