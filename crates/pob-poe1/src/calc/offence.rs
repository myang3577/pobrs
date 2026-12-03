//! Core offence of the main skill: speed, accuracy, critical strikes, and hit damage
//! (`CalcOffence`). Linked support gems apply through the `SkillStatMap`. Damage over time,
//! ailments, minions, and dual wielding are not calculated.

mod conversion;
mod damage;
mod mitigation;
mod skill;

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use self::skill::MainSkill;
use super::modlib::{hit_chance, modifier, round};
use super::output::Poe1CalcOutput;
use super::setup::Env;

const SERVER_TICK_RATE: f64 = 1.0 / 0.033;

fn speed(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    action: f64,
) -> f64 {
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let more = db.more(&["Speed"], cfg) * skill.speed_more();
    let rate = round((1.0 + inc / 100.0) * more * 100.0) / 100.0;
    let base_time = skill.base_time(env);
    if base_time <= 0.0 {
        return 0.0;
    }
    let total =
        base_time / rate + db.sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg);
    (action / total).min(SERVER_TICK_RATE)
}

/// Critical strike chance before the hit chance applies, and the critical strike multiplier.
fn crit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
) -> Option<(f64, f64)> {
    if db.flag(&["NeverCrit"], cfg) {
        return None;
    }
    let base = skill.base_crit(env);
    let added = db.sum(ModType::Base, &["CritChance"], cfg);
    let inc = db.sum(ModType::Inc, &["CritChance"], cfg);
    let more = db.more(&["CritChance"], cfg);
    let cap = db
        .sum(ModType::Base, &["CritChanceCap"], &EvalConfig::default())
        .max(0.0);
    let chance = (round((base + added) * (1.0 + inc / 100.0) * more * 100.0) / 100.0).min(cap);
    let chance = if base + added > 0.0 {
        chance.max(0.0)
    } else {
        chance
    };
    let mut extra = db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0;
    extra *= (1.0 + db.sum(ModType::Inc, &["CritMultiplier"], cfg) / 100.0)
        * db.more(&["CritMultiplier"], cfg);
    Some((chance, 1.0 + extra.max(0.0)))
}

/// Sets `Accuracy`, `AccuracyHitChance`, and `HitChance`. Returns the accuracy hit chance.
fn hit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let accuracy = |names: &[&str]| {
        let base = db.sum(ModType::Base, names, cfg);
        let inc = db.sum(ModType::Inc, names, cfg);
        (base * (1.0 + inc / 100.0) * db.more(names, cfg))
            .floor()
            .max(0.0)
    };
    // Upstream only reports the accuracy of a wielded weapon, not of spells or unarmed attacks.
    if skill.is_attack()
        && env
            .item("Weapon 1")
            .is_some_and(|item| item.weapon.is_some())
    {
        out.set("Accuracy", accuracy(&["Accuracy"]));
    }
    let versus = accuracy(&["Accuracy", "AccuracyVsEnemy"]);
    let accuracy_chance = if !skill.is_attack() || db.flag(&["CannotBeEvaded"], cfg) {
        100.0
    } else {
        let evasion = round(env.enemy.evasion).max(0.0);
        hit_chance(evasion, versus) * modifier(db, cfg, &["HitChance"])
    };
    let enemy_block =
        (env.enemy.block.min(100.0) - db.sum(ModType::Base, &["reduceEnemyBlock"], cfg)).max(0.0);
    out.set("AccuracyHitChance", accuracy_chance);
    out.set("HitChance", accuracy_chance * (1.0 - enemy_block / 100.0));
    accuracy_chance
}

/// Sets `Speed`, `Accuracy`, `HitChance`, `CritChance`, `CritMultiplier`, `AverageHit`,
/// `AverageDamage`, and `TotalDPS` for the main skill. Builds without an active skill get no
/// offence stats.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let Some(skill) = MainSkill::resolve(env) else {
        return;
    };
    let db = skill.mod_db(env);
    let cfg = skill.config();
    let action_speed = out.stat("ActionSpeedMod").max(f64::EPSILON);
    let skill_speed = speed(&db, &skill, env, &cfg, action_speed);
    out.set("Speed", skill_speed);
    let accuracy_chance = hit(&db, &skill, env, &cfg, out);
    let (crit_chance, crit_mult) = crit(&db, &skill, env, &cfg).unwrap_or((0.0, 0.0));
    let crit_chance = crit_chance * accuracy_chance / 100.0;
    out.set("CritChance", crit_chance);
    out.set("CritMultiplier", crit_mult);
    let average_hit = damage::average_hit(env, &skill, &db, &cfg, (crit_chance, crit_mult), out);
    let average = average_hit * out.stat("HitChance") / 100.0;
    out.set("AverageHit", average_hit);
    out.set("AverageDamage", average);
    out.set("TotalDPS", average * skill_speed);
}
