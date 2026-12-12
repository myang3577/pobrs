//! Mitigation of one incoming hit of each type (`CalcDefence.lua:2493-2697`).

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::{base_reduction, calcs, category};
use crate::calc::breakdown::calcs::defence::mitigation::{AppliedArmour, HitMitigation};
use crate::calc::breakdown::defence as breakdown;
use crate::calc::ehp::{TYPE_COUNT, TYPE_NAMES, armour_reduction, cfg, is_ele, number};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Armour, and evasion and energy shield that count as armour, against one type.
pub(in crate::calc::ehp) fn applied_defence(env: &Env, out: &CalcOutput, idx: usize) -> f64 {
    applied_armour(env, out, idx).total
}

/// The defences that count as armour against one type.
fn applied_armour(env: &Env, out: &CalcOutput, idx: usize) -> AppliedArmour {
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
    let from_armour =
        number(out, "Armour") * armour_pct / 100.0 * (1.0 + number(out, "ArmourDefense"));
    let mut applied = AppliedArmour {
        percent: armour_pct,
        from_armour,
        others: Vec::new(),
        total: from_armour,
    };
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
            let amount = (number(out, source) * pct / 100.0).max(0.0);
            applied.others.push((source, pct, amount));
            applied.total += amount;
        }
    }
    applied
}

/// Flat damage taken of a type (`<Type>takenFlat`).
pub(in crate::calc::ehp) fn taken_flat(env: &Env, name: &str) -> f64 {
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
pub(in crate::calc::ehp) fn resist_multiplier(env: &Env, out: &CalcOutput, name: &str) -> f64 {
    let (resist, pen) = resist_and_pen(env, out, name);
    1.0 - if resist > 0.0 {
        (resist - pen).max(0.0)
    } else {
        resist
    } / 100.0
}

/// Resistance against one hit and the penetration of the enemy.
fn resist_and_pen(env: &Env, out: &CalcOutput, name: &str) -> (f64, f64) {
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
    (resist, pen)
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
    let armour = applied_armour(env, out, idx);
    let reduction = Reduction {
        applied: armour.total,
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
    let (resist, pen) = resist_and_pen(env, out, name);
    if let Some(b) = out.breakdown() {
        let mitigation = HitMitigation {
            damage_type: name,
            damage,
            armour: &armour,
            armour_reduct: armour_dr,
            reduction: reduction.base,
            overwhelm: reduction.overwhelm,
            reduct_mult,
            resist,
            pen,
            res_mult,
            flat,
            taken_mult,
            suppress_mult,
            deflect_mult: deflect,
            impale,
            total_mult: mult,
        };
        calcs::mitigation::damage_reduction(b, &mitigation);
        calcs::mitigation::taken_hit_mult(b, &mitigation);
    }
    hit
}

/// Sets `<Type>TakenDamage`, `<Type>TakenHit`, and the related multipliers.
pub(in crate::calc::ehp) fn taken_hits(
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
