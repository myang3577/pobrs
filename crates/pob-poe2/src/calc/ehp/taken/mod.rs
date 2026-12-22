//! Per-damage-type enemy damage and taken-hit outputs (`CalcDefence.lua:2258-2665`).

mod hit;
mod pvp;

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType, ModValue};

use super::{TYPE_COUNT, TYPE_NAMES, cfg, damage_over_time, enemy_defaults, is_ele, number};
use crate::calc::breakdown::calcs::defense as calcs;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

pub(super) use self::hit::{applied_defense, resist_multiplier, taken_flat, taken_hits};
pub(super) use self::pvp::record_taken as record_pvp_taken;

/// Hit sources with their own damage taken modifiers (`hitSourceList`).
const HIT_SOURCES: [&str; 2] = ["Attack", "Spell"];

/// Enemy side inputs of the damage taken calculation.
pub(super) struct EnemyInput {
    /// Configured or default damage of each type before multipliers.
    pub damages: [f64; TYPE_COUNT],
    /// Default penetration of elemental resistances.
    pub default_pen: f64,
    /// `EnemyCritEffect`.
    pub crit_effect: f64,
    /// `enemyDamageMult` of each type.
    pub damage_mult: [f64; TYPE_COUNT],
}

/// The configured category of enemy hits (`enemyDamageType`).
fn category(env: &Env) -> String {
    env.config
        .text("enemyDamageType")
        .unwrap_or("Average")
        .to_owned()
}

/// Physical overwhelm of the enemy, from the config and from modifiers.
pub(super) fn enemy_overwhelm(env: &Env, idx: usize) -> f64 {
    let c = cfg();
    env.config
        .number(&format!("enemy{}Overwhelm", TYPE_NAMES[idx]))
        .unwrap_or(0.0)
        + env.enemy_db.sum(ModType::Base, &["PhysicalOverwhelm"], &c)
        + env.db.sum(ModType::Base, &["EnemyPhysicalOverwhelm"], &c)
}

/// Enemy damage conversion and gain of physical damage: the share kept as physical and the
/// gained or converted damage of the other types.
fn physical_conversion(env: &Env, damage: f64) -> (f64, [f64; TYPE_COUNT]) {
    let c = cfg();
    let sum = |name: String| env.enemy_db.sum(ModType::Base, &[name.as_str()], &c);
    let mut skill = [0.0; TYPE_COUNT];
    let mut plain = [0.0; TYPE_COUNT];
    for (idx, to) in TYPE_NAMES.iter().enumerate() {
        skill[idx] = sum(format!("PhysicalDamageSkillConvertTo{to}"));
        plain[idx] = sum(format!("PhysicalDamageConvertTo{to}"));
    }
    let total_skill: f64 = skill.iter().sum();
    let total_plain: f64 = plain.iter().sum();
    let converted = (total_skill + total_plain).min(100.0);
    if total_skill > 100.0 {
        let mult = 100.0 / total_skill;
        for v in &mut skill {
            *v *= mult;
        }
        plain = [0.0; TYPE_COUNT];
    } else if total_plain + total_skill > 100.0 {
        let mult = (100.0 - total_skill) / total_plain;
        for v in &mut plain {
            *v *= mult;
        }
    }
    let mut gained = [0.0; TYPE_COUNT];
    for (idx, to) in TYPE_NAMES.iter().enumerate() {
        let gain = env.enemy_db.sum(
            ModType::Base,
            &[
                &format!("PhysicalDamageGainAs{to}"),
                &format!("DamageGainAs{to}"),
            ],
            &c,
        );
        let percent = (gain + skill[idx] + plain[idx]) / 100.0;
        if percent > 0.0 {
            gained[idx] = damage * percent;
        }
    }
    (converted, gained)
}

/// `calcLib.mod` of the enemy damage of `types` (plus the elemental group).
fn enemy_mult(env: &Env, types: &[usize]) -> f64 {
    let mut names = vec!["Damage".to_owned()];
    for &idx in types {
        names.push(format!("{}Damage", TYPE_NAMES[idx]));
        if is_ele(idx) {
            names.push("ElementalDamage".to_owned());
        }
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let c = cfg();
    (1.0 + env.enemy_db.sum(ModType::Inc, &refs, &c) / 100.0) * env.enemy_db.more(&refs, &c)
}

/// Penetration of the resistances of one type by the enemy.
fn enemy_pen(env: &Env, input: &EnemyInput, idx: usize) -> f64 {
    let fallback = if is_ele(idx) { input.default_pen } else { 0.0 };
    env.config
        .number(&format!("enemy{}Pen", TYPE_NAMES[idx]))
        .unwrap_or(fallback)
}

/// Sets `<Type>EnemyDamage`, `EnemyPen`, `EnemyOverwhelm`, `EnemyDamageMult`, and the totals.
/// Returns the enemy damage of each type.
pub(super) fn enemy_damage(
    env: &Env,
    input: &EnemyInput,
    out: &mut CalcOutput,
) -> [f64; TYPE_COUNT] {
    let over_time = category(env) == "DamageOverTime";
    let (converted, gained) = physical_conversion(env, input.damages[0]);
    let mut damage = [0.0; TYPE_COUNT];
    if let Some(b) = out.breakdown().filter(|_| !over_time) {
        calcs::taken::total_enemy_damage(b);
    }
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let (pen, overwhelm) = if over_time {
            (0.0, 0.0)
        } else {
            (enemy_pen(env, input, idx), enemy_overwhelm(env, idx))
        };
        out.set(&format!("{name}EnemyPen"), pen);
        out.set(&format!("{name}EnemyDamageMult"), input.damage_mult[idx]);
        out.set(&format!("{name}EnemyOverwhelm"), overwhelm);
        if over_time {
            out.set(&format!("{name}EnemyDamage"), 0.0);
            continue;
        }
        let kept = if idx == 0 {
            1.0 - converted / 100.0
        } else {
            1.0
        };
        let mut value = input.damages[idx] * kept * input.damage_mult[idx] * input.crit_effect;
        if idx != 0 && gained[idx] > 0.0 {
            value += gained[idx] * enemy_mult(env, &[idx, 0]) * input.crit_effect;
        }
        damage[idx] = value;
        out.set(&format!("{name}EnemyDamage"), value);
        enemy_damage_breakdown(env, input, idx, out);
    }
    let total_in = if over_time {
        0.0
    } else {
        input.damages.iter().sum()
    };
    out.set("totalEnemyDamageIn", total_in);
    out.set("totalEnemyDamage", damage.iter().sum());
    damage
}

/// Names of the increases and more modifiers of `suffix` that apply to the type at `idx`.
fn group(suffix: &str, idx: usize) -> Vec<String> {
    let mut names = vec![suffix.to_owned(), format!("{}{suffix}", TYPE_NAMES[idx])];
    if is_ele(idx) {
        names.push(format!("Elemental{suffix}"));
    }
    names
}

fn inc_more(env: &Env, names: &[String]) -> (f64, f64) {
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let c = cfg();
    (env.db.sum(ModType::Inc, &refs, &c), env.db.more(&refs, &c))
}

fn mult_of((inc, more): (f64, f64)) -> f64 {
    ((1.0 + inc / 100.0) * more).max(0.0)
}

/// Sets the damage taken multipliers: hits, reflected damage, and damage over time.
pub(super) fn taken_multipliers(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let mut hit = group("DamageTaken", idx);
        hit.extend(group("DamageTakenWhenHit", idx));
        out.set(&format!("{name}TakenHitMult"), mult_of(inc_more(env, &hit)));
        for source in HIT_SOURCES {
            let mut names = hit.clone();
            names.push(format!("{source}DamageTaken"));
            let value = mult_of(inc_more(env, &names));
            out.set(&format!("{source}TakenHitMult"), value);
            out.set(&format!("{name}{source}TakenHitMult"), value);
        }
        let mut reflect = hit;
        reflect.extend(group("ReflectedDamageTaken", idx));
        out.set(
            &format!("{name}TakenReflect"),
            mult_of(inc_more(env, &reflect)),
        );

        let mut dot = group("DamageTaken", idx);
        dot.extend(group("DamageTakenOverTime", idx));
        let ignore_resist = env.db.flag(&[&format!("SelfIgnore{name}Resistance")], &c);
        let resist = if ignore_resist {
            0.0
        } else {
            out.number(&format!("{name}ResistOverTime"))
                .unwrap_or_else(|| number(out, &format!("{name}Resist")))
        };
        let reduction = base_reduction(env, out, name, "");
        let (inc, more) = inc_more(env, &dot);
        let total =
            ((1.0 - resist / 100.0) * (1.0 - reduction / 100.0) * (1.0 + inc / 100.0) * more)
                .max(0.0);
        out.set(&format!("{name}TakenDotMult"), total);
        if let Some(b) = out.breakdown() {
            let dot = calcs::taken::DotTaken {
                damage_type: name,
                resist,
                reduction,
                inc,
                more,
                total,
            };
            calcs::taken::taken_dot_mult(b, &dot);
        }
    }
    out.set_flag("AnyTakenReflect", false);
}

/// Base damage reduction of a type, `0` when it is ignored.
fn base_reduction(env: &Env, out: &CalcOutput, name: &str, when_hit: &str) -> f64 {
    if env
        .db
        .flag(&[&format!("SelfIgnoreBase{name}DamageReduction")], &cfg())
    {
        return 0.0;
    }
    out.number(&format!("Base{name}DamageReduction{when_hit}"))
        .unwrap_or_else(|| number(out, &format!("Base{name}DamageReduction")))
}

/// Records the breakdown of the enemy damage of the type at `idx`.
fn enemy_damage_breakdown(env: &Env, input: &EnemyInput, idx: usize, out: &mut CalcOutput) {
    let name = TYPE_NAMES[idx];
    let total = number(out, &format!("{name}EnemyDamage"));
    let Some(b) = out.breakdown() else {
        return;
    };
    let base = input.damages[idx] * input.damage_mult[idx] * input.crit_effect;
    let enemy_damage = calcs::taken::EnemyDamage {
        damage_type: name,
        default: env.config.number(&format!("enemy{name}Damage")).is_none(),
        base: input.damages[idx],
        mult: input.damage_mult[idx],
        crit_effect: input.crit_effect,
        conversion: total - base,
        total,
    };
    calcs::taken::enemy_damage(b, &enemy_damage);
}

/// Records the breakdowns of the damage taken of each type, after the damage taken as other types.
pub(super) fn taken_damage_breakdown(
    out: &mut CalcOutput,
    enemy_damage: &[f64; TYPE_COUNT],
    percents: &[[f64; TYPE_COUNT]; TYPE_COUNT],
    taken: &[f64; TYPE_COUNT],
) {
    if let Some(b) = out.breakdown() {
        let shares: Vec<Vec<f64>> = enemy_damage
            .iter()
            .zip(percents)
            .map(|(damage, row)| row.iter().map(|percent| damage * percent / 100.0).collect())
            .collect();
        calcs::taken::taken_damage(b, &TYPE_NAMES, &shares, taken);
    }
}

/// Critical hit chance and effect of the enemy. Returns the effect.
pub(super) fn enemy_crit(env: &Env, configured_evade: f64, out: &mut CalcOutput) -> f64 {
    let c = cfg();
    let crit_extra_red = env
        .with_enemy()
        .sum(ModType::Base, &["ReduceCritExtraDamage"], &c)
        .min(100.0);
    out.set("CritExtraDamageReduction", crit_extra_red);

    let mut crit_chance = if env.enemy_db.flag(&["NeverCrit"], &c) {
        0.0
    } else if env.enemy_db.flag(&["AlwaysCrit"], &c) {
        100.0
    } else {
        let base = match env.db.override_val(&["enemyCritChance"], &c) {
            Some(ModValue::Number(n)) => n,
            _ => env
                .config
                .number("enemyCritChance")
                .unwrap_or(enemy_defaults::CRIT_CHANCE),
        };
        let inc = 1.0
            + env.db.sum(ModType::Inc, &["EnemyCritChance"], &c) / 100.0
            + env.enemy_db.sum(ModType::Inc, &["CritChance"], &c) / 100.0;
        (base * inc * (1.0 - configured_evade / 100.0)).clamp(0.0, 100.0)
    };
    if env.db.flag(&["EnemyUnluckyCrit"], &c) {
        crit_chance = crit_chance / 100.0 * crit_chance;
    }

    let hit_cfg = EvalConfig {
        flags: ModFlags::HIT,
        ..EvalConfig::default()
    };
    let crit_dmg_base = env
        .config
        .number("enemyCritDamage")
        .unwrap_or(env.monster_constants.base_critical_hit_damage_bonus)
        + env.enemy_db.sum(ModType::Base, &["CritMultiplier"], &c);
    let crit_dmg_inc = (1.0
        + env
            .enemy_db
            .sum(ModType::Inc, &["CritMultiplier"], &hit_cfg)
            / 100.0)
        .max(0.0);
    let crit_dmg_more = env.enemy_db.more(&["CritMultiplier"], &hit_cfg);
    let enemy_crit_damage = (crit_dmg_base * crit_dmg_inc * crit_dmg_more).max(0.0);
    let crit_effect =
        1.0 + crit_chance / 100.0 * (enemy_crit_damage / 100.0) * (1.0 - crit_extra_red / 100.0);
    if !damage_over_time(env) {
        out.set("EnemyCritChance", crit_chance);
        out.set("EnemyCritEffect", crit_effect);
    }
    crit_effect
}
