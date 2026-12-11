//! Per-damage-type enemy damage and taken-hit outputs (`CalcDefence.lua:2258-2665`).

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::{TYPE_COUNT, TYPE_NAMES, armour_reduction, cfg, is_ele, number};
use crate::calc::breakdown::defence as breakdown;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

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
    let converted = skill.iter().sum::<f64>() + plain.iter().sum::<f64>();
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
        out.set(
            &format!("{name}TakenDotMult"),
            ((1.0 - resist / 100.0) * (1.0 - reduction / 100.0) * (1.0 + inc / 100.0) * more)
                .max(0.0),
        );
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

/// Armour, and evasion and energy shield that count as armour, against one type.
pub(super) fn applied_defence(env: &Env, out: &CalcOutput, idx: usize) -> f64 {
    let c = cfg();
    let name = TYPE_NAMES[idx];
    let mut armour_pct = 0.0;
    if !env
        .db
        .flag(&[&format!("ArmourDoesNotApplyTo{name}DamageTaken")], &c)
    {
        armour_pct = env.db.sum(
            ModType::Base,
            &[&format!("ArmourAppliesTo{name}DamageTaken")],
            &c,
        );
        if idx == 0 {
            // Upstream adds `ArmourAppliesToPhysicalDamageTaken` 100 to the database.
            armour_pct += 100.0;
        }
    }
    if is_ele(idx)
        && !env
            .db
            .flag(&["ArmourDoesNotApplyToElementalDamageTaken"], &c)
    {
        armour_pct += env
            .db
            .sum(ModType::Base, &["ArmourAppliesToElementalDamageTaken"], &c);
    }
    let mut applied =
        number(out, "Armour") * armour_pct / 100.0 * (1.0 + number(out, "ArmourDefense"));
    for source in ["Evasion", "EnergyShield"] {
        if env
            .db
            .flag(&[&format!("{source}DoesNotApplyTo{name}DamageTaken")], &c)
        {
            continue;
        }
        let pct = env.db.sum(
            ModType::Base,
            &[&format!("{source}AppliesTo{name}DamageTaken")],
            &c,
        );
        if pct > 0.0 {
            applied += (number(out, source) * pct / 100.0).max(0.0);
        }
    }
    applied
}

/// Flat damage taken of a type (`<Type>takenFlat`).
pub(super) fn taken_flat(env: &Env, name: &str) -> f64 {
    let c = cfg();
    let sum = |names: &[&str]| env.db.sum(ModType::Base, names, &c);
    let t = |suffix: &str| format!("{name}{suffix}");
    let mut flat = sum(&[
        "DamageTaken",
        &t("DamageTaken"),
        "DamageTakenWhenHit",
        &t("DamageTakenWhenHit"),
    ]);
    let attacks = sum(&["DamageTakenFromAttacks", &t("DamageTakenFromAttacks")]);
    let spells = sum(&["DamageTakenFromSpells", &t("DamageTakenFromSpells")]);
    let cat = category(env);
    flat += match cat.as_str() {
        "Melee" | "Projectile" => attacks + sum(&[&format!("{name}DamageTakenFrom{cat}Attacks")]),
        "Spell" | "SpellProjectile" => spells + sum(&[&t("DamageTakenFromSpellProjectiles")]),
        "Average" => {
            attacks / 2.0
                + sum(&[&t("DamageTakenFromProjectileAttacks")]) / 4.0
                + spells / 2.0
                + sum(&[
                    "DamageTakenFromSpellProjectiles",
                    &t("DamageTakenFromSpellProjectiles"),
                ]) / 4.0
        }
        _ => 0.0,
    };
    flat
}

/// Chance of the enemy to impale, in percent of hits (`enemyImpaleChance`).
fn impale_chance(env: &Env, out: &CalcOutput, cat: &str) -> f64 {
    let attack = matches!(cat, "Melee" | "Projectile" | "Average");
    let c = EvalConfig {
        flags: if attack {
            ModFlags::ATTACK
        } else {
            ModFlags::NONE
        },
        ..EvalConfig::default()
    };
    let half = if cat == "Average" { 0.5 } else { 1.0 };
    env.enemy_db.sum(ModType::Base, &["ImpaleChance"], &c)
        * half
        * (1.0 - out.number("ImpaleAvoidChance").unwrap_or(0.0))
}

/// Resistance multiplier of one hit: resistance, penetration, and the ignore flags.
pub(super) fn resist_multiplier(env: &Env, out: &CalcOutput, name: &str) -> f64 {
    let c = cfg();
    let ignore = env.db.flag(&[&format!("SelfIgnore{name}Resistance")], &c);
    let resist = if ignore {
        0.0
    } else {
        out.number(&format!("{name}ResistWhenHit"))
            .unwrap_or_else(|| number(out, &format!("{name}Resist")))
    };
    let cannot_pen = env
        .db
        .flag(&[&format!("EnemyCannotPen{name}Resistance")], &c);
    let pen = if ignore || cannot_pen {
        0.0
    } else {
        number(out, &format!("{name}EnemyPen"))
    };
    1.0 - if resist > 0.0 {
        (resist - pen).max(0.0)
    } else {
        resist
    } / 100.0
}

/// Taken multiplier of the configured hit category, with the suppression multiplier.
fn category_multiplier(out: &CalcOutput, name: &str, cat: &str) -> (f64, f64) {
    let attack = number(out, &format!("{name}AttackTakenHitMult"));
    let spell = number(out, &format!("{name}SpellTakenHitMult"));
    let suppressed = number(out, "EffectiveSpellSuppressionChance") >= 100.0;
    let effect = number(out, "SpellSuppressionEffect") / 100.0;
    let suppress = |divisor: f64| {
        if suppressed {
            1.0 - effect / divisor
        } else {
            1.0
        }
    };
    match cat {
        "Melee" | "Projectile" => (attack, 1.0),
        "Spell" | "SpellProjectile" => (spell, suppress(1.0)),
        "Average" => (f64::midpoint(spell, attack), suppress(2.0)),
        _ => (number(out, &format!("{name}TakenHitMult")), 1.0),
    }
}

/// Damage reduction multiplier of an incoming `raw` hit of one type.
struct Reduction {
    applied: f64,
    base: f64,
    overwhelm: f64,
    max: f64,
}

impl Reduction {
    fn armour_reduction(&self, raw: f64) -> f64 {
        if self.applied > 0.0 {
            armour_reduction(self.applied, raw).min(self.max)
        } else {
            0.0
        }
    }

    fn multiplier(&self, armour_dr: f64) -> f64 {
        let total = self.max.min(armour_dr + self.base);
        1.0 - (total - self.overwhelm).min(self.max).max(0.0) / 100.0
    }
}

/// Extra physical damage of impales (`impaleDamage`).
fn impale_damage(
    env: &Env,
    out: &CalcOutput,
    reduction: &Reduction,
    res_mult: f64,
    cat: &str,
) -> f64 {
    let chance = impale_chance(env, out, cat);
    let stored = number(out, "PhysicalTakenDamage") * env.misc.impale_stored_damage_base;
    if chance <= 0.0 {
        return 0.0;
    }
    stored * res_mult * reduction.multiplier(reduction.armour_reduction(stored)) * chance / 100.0
        * 5.0
        * number(out, "PhysicalTakenReflect")
}

/// Sets the per-type outputs of one incoming hit and returns the damage taken after mitigation.
fn hit_of_type(
    env: &Env,
    out: &mut CalcOutput,
    idx: usize,
    damage: f64,
    cat: &str,
    detail: Option<&mut StatBreakdown>,
) -> f64 {
    let c = cfg();
    let name = TYPE_NAMES[idx];
    let overwhelm = if env
        .db
        .flag(&[&format!("SelfIgnore{name}DamageReduction")], &c)
    {
        0.0
    } else {
        number(out, &format!("{name}EnemyOverwhelm"))
    };
    let reduction = Reduction {
        applied: applied_defence(env, out, idx),
        base: base_reduction(env, out, name, "WhenHit"),
        overwhelm,
        max: number(out, &format!("{name}DamageReductionMax")),
    };
    let res_mult = resist_multiplier(env, out, name);
    let armour_dr = reduction.armour_reduction(damage);
    let reduct_mult = reduction.multiplier(armour_dr);
    out.set(
        &format!("{name}DamageReduction"),
        100.0 - reduct_mult * 100.0,
    );
    let impale = if idx == 0 {
        if let Some(b) = detail.filter(|b| b.stat_key == "PhysicalDamageReduction") {
            breakdown::capture_physical_reduction(
                b,
                env,
                (
                    reduction.applied,
                    damage,
                    armour_dr,
                    reduction.base,
                    reduction.overwhelm,
                    reduction.max,
                ),
            );
        }
        impale_damage(env, out, &reduction, res_mult, cat)
    } else {
        0.0
    };
    let (taken_mult, suppress_mult) = category_multiplier(out, name, cat);
    let deflect = if number(out, "DeflectChance") >= 100.0 {
        1.0 - number(out, "DeflectEffect") / 100.0
    } else {
        1.0
    };
    let after_reduction = taken_mult * suppress_mult * deflect;
    let flat = taken_flat(env, name);
    let base_mult = res_mult * reduct_mult;
    let hit = (damage * base_mult + flat).max(0.0) * after_reduction + impale;
    out.set(&format!("{name}takenFlat"), flat);
    out.set(&format!("{name}EffectiveAppliedArmour"), reduction.applied);
    out.set(&format!("{name}ResistTakenHitMulti"), res_mult);
    out.set(
        &format!("{name}AfterReductionTakenHitMulti"),
        after_reduction,
    );
    out.set(
        &format!("{name}BaseTakenHitMult"),
        base_mult * after_reduction,
    );
    out.set(&format!("{name}TakenHit"), hit);
    let mult = if damage > 0.0 { hit / damage } else { 0.0 };
    out.set(&format!("{name}TakenHitMult"), mult);
    hit
}

/// Sets `<Type>TakenDamage`, `<Type>TakenHit`, and the related multipliers.
pub(super) fn taken_hits(
    env: &Env,
    out: &mut CalcOutput,
    taken_damage: &[f64; TYPE_COUNT],
    mut detail: Option<&mut StatBreakdown>,
) {
    let cat = category(env);
    out.set("totalTakenDamage", taken_damage.iter().sum());
    let mut total_hit = 0.0;
    for (idx, damage) in taken_damage.iter().enumerate() {
        out.set(&format!("{}TakenDamage", TYPE_NAMES[idx]), *damage);
        total_hit += hit_of_type(env, out, idx, *damage, &cat, detail.as_deref_mut());
    }
    out.set("totalTakenHit", total_hit);
}
