//! Evade chance, physical damage reduction, maximum hit taken, and Total EHP (`CalcDefence`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::max_hit::max_hit_for_type;
use super::pool_drain::number_of_hits_to_die;
use super::pools::{
    DAMAGE_TYPES, HitTypeInfo, PoolSpec, armour_reduction_f, build_pools, build_shift_table,
    enemy_damage_mult,
};
use super::{cfg, flag};
use crate::calc::enemy;
use crate::calc::modlib::{hit_chance, modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const EVADE_CHANCE_CAP: f64 = 95.0;

fn is_elemental(kind: &str) -> bool {
    matches!(kind, "Lightning" | "Cold" | "Fire")
}

fn evade_chances(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let Some(accuracy) = enemy::table_value(env.constants, "monsterAccuracyTable", env.enemy_level)
    else {
        return;
    };
    let cfg = cfg();
    let (evade, melee, projectile) = if flag(env, "CannotEvade") {
        (0.0, 0.0, 0.0)
    } else if flag(env, "AlwaysEvade") {
        (100.0, 100.0, 100.0)
    } else {
        let flat = env.db.sum(ModType::Base, &["EvadeChance"], &cfg);
        let max = env
            .constants
            .and_then(|c| c.misc_const("EvadeChanceCap"))
            .unwrap_or(EVADE_CHANCE_CAP);
        let acc = round(accuracy);
        let plain = 100.0 - (hit_chance(out.stat("Evasion"), acc) - flat);
        let chance = |stat: &str, extra: &str| {
            let evasion = round(out.stat("Evasion") * modifier(&env.db, &cfg, &[stat])).max(0.0);
            let base = 100.0 - (hit_chance(evasion, acc) - flat);
            (base * modifier(&env.db, &cfg, &["EvadeChance", extra])).clamp(0.0, max)
        };
        (
            plain,
            chance("MeleeEvasion", "MeleeEvadeChance"),
            chance("ProjectileEvasion", "ProjectileEvadeChance"),
        )
    };
    out.set("MeleeEvadeChance", melee);
    out.set("ProjectileEvadeChance", projectile);
    out.set(
        "EvadeChance",
        if (melee - projectile).abs() < f64::EPSILON {
            melee
        } else {
            evade
        },
    );
    out.set("AverageEvadeChance", (melee + projectile) / 4.0);
}

fn unlucky_roll(val: f64, worst_of: Option<f64>) -> f64 {
    let Some(worst) = worst_of else {
        return val;
    };
    if worst <= 1.0 {
        return val;
    }
    let mut v = val / 100.0 * val;
    if (worst - 4.0).abs() < f64::EPSILON {
        v = v / 100.0 * v;
    }
    v
}

fn not_hit_chances(env: &Env<'_>, out: &mut Poe1CalcOutput) -> (f64, f64) {
    let cat = env.enemy.damage_type.as_str();
    if cat == "DamageOverTime" {
        return (0.0, 0.0);
    }
    let melee_ev = out.stat("MeleeEvadeChance") / 100.0;
    let proj_ev = out.stat("ProjectileEvadeChance") / 100.0;
    let atk_dodge = out.stat("EffectiveAttackDodgeChance") / 100.0;
    let spell_dodge = out.stat("EffectiveSpellDodgeChance") / 100.0;
    let avoid_all = out.stat("AvoidAllDamageFromHitsChance") / 100.0;
    let specific_avoid = DAMAGE_TYPES
        .iter()
        .any(|k| out.stat(&format!("Avoid{k}DamageChance")) > 0.0);
    let avoid_proj = if specific_avoid {
        0.0
    } else {
        out.stat("AvoidProjectilesChance") / 100.0
    };
    let melee = 100.0 - (1.0 - melee_ev) * (1.0 - atk_dodge) * (1.0 - avoid_all) * 100.0;
    let proj = 100.0
        - (1.0 - proj_ev) * (1.0 - atk_dodge) * (1.0 - avoid_all) * (1.0 - avoid_proj) * 100.0;
    let spell = 100.0 - (1.0 - spell_dodge) * (1.0 - avoid_all) * 100.0;
    let spell_proj = 100.0 - (1.0 - spell_dodge) * (1.0 - avoid_all) * (1.0 - avoid_proj) * 100.0;
    let untyped = 100.0 - (1.0 - avoid_all) * 100.0;
    let average = (melee + proj + spell + spell_proj) / 4.0;
    let worst = env.config.input_number("EHPUnluckyWorstOf");
    let cfg_not_hit = match cat {
        "Melee" => melee,
        "Projectile" => proj,
        "Spell" => spell,
        "SpellProjectile" => spell_proj,
        "Untyped" => untyped,
        _ => average,
    };
    let cfg_evade = match cat {
        "Melee" => out.stat("MeleeEvadeChance"),
        "Projectile" => out.stat("ProjectileEvadeChance"),
        "Average" => out.stat("AverageEvadeChance"),
        _ => 0.0,
    };
    let cfg_not_hit = unlucky_roll(cfg_not_hit, worst);
    let cfg_evade = unlucky_roll(cfg_evade, worst);
    out.set("MeleeNotHitChance", melee);
    out.set("ProjectileNotHitChance", proj);
    out.set("SpellNotHitChance", spell);
    out.set("SpellProjectileNotHitChance", spell_proj);
    out.set("UntypedNotHitChance", untyped);
    out.set("AverageNotHitChance", average);
    out.set("ConfiguredNotHitChance", cfg_not_hit);
    out.set("ConfiguredEvadeChance", cfg_evade);
    (cfg_not_hit, cfg_evade)
}

fn taken_mult_for(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> (f64, f64, f64) {
    let mut base_names = vec!["DamageTaken".to_owned(), format!("{kind}DamageTaken")];
    if is_elemental(kind) {
        base_names.push("ElementalDamageTaken".to_owned());
    }
    let mut hit_names = base_names.clone();
    hit_names.push("DamageTakenWhenHit".to_owned());
    hit_names.push(format!("{kind}DamageTakenWhenHit"));
    if is_elemental(kind) {
        hit_names.push("ElementalDamageTakenWhenHit".to_owned());
    }
    let hit_refs: Vec<&str> = hit_names.iter().map(String::as_str).collect();
    let taken_inc = env.db.sum(ModType::Inc, &hit_refs, cfg);
    let taken_more = env.db.more(&hit_refs, cfg);
    let mult = |extra: &str| {
        let inc = taken_inc + env.db.sum(ModType::Inc, &[extra], cfg);
        let more = taken_more * env.db.more(&[extra], cfg);
        ((1.0 + inc / 100.0) * more).max(0.0)
    };
    let hit_mult = ((1.0 + taken_inc / 100.0) * taken_more).max(0.0);
    (
        hit_mult,
        mult("AttackDamageTaken"),
        mult("SpellDamageTaken"),
    )
}

fn taken_flat_for(env: &Env<'_>, cfg: &EvalConfig, kind: &str, cat: &str) -> f64 {
    let base = env.db.sum(
        ModType::Base,
        &[
            "DamageTaken",
            &format!("{kind}DamageTaken"),
            "DamageTakenWhenHit",
            &format!("{kind}DamageTakenWhenHit"),
        ],
        cfg,
    );
    let atk = format!("{kind}DamageTakenFromAttacks");
    let spell = format!("{kind}DamageTakenFromSpells");
    let extra = match cat {
        "Melee" | "Projectile" => env.db.sum(
            ModType::Base,
            &[
                "DamageTakenFromAttacks",
                &atk,
                &format!("{kind}DamageTakenFrom{cat}Attacks"),
            ],
            cfg,
        ),
        "Spell" | "SpellProjectile" => env.db.sum(
            ModType::Base,
            &[
                "DamageTakenFromSpells",
                &spell,
                "DamageTakenFromSpellProjectiles",
            ],
            cfg,
        ),
        "Average" => {
            env.db
                .sum(ModType::Base, &["DamageTakenFromAttacks", &atk], cfg)
                / 2.0
                + env.db.sum(
                    ModType::Base,
                    &[&format!("{kind}DamageTakenFromProjectileAttacks")],
                    cfg,
                ) / 4.0
                + env
                    .db
                    .sum(ModType::Base, &["DamageTakenFromSpells", &spell], cfg)
                    / 2.0
                + env
                    .db
                    .sum(ModType::Base, &["DamageTakenFromSpellProjectiles"], cfg)
                    / 4.0
        }
        _ => 0.0,
    };
    base + extra
}

fn record_enemy_damage(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    cfg_evade: f64,
    enemy_dmg_mult: f64,
) -> (f64, [f64; 5]) {
    let crit_chance = (env.enemy.crit_chance * (1.0 - cfg_evade / 100.0)).clamp(0.0, 100.0);
    let crit_red = out.stat("CritExtraDamageReduction");
    let crit_effect =
        1.0 + crit_chance / 100.0 * (env.enemy.crit_damage / 100.0) * (1.0 - crit_red / 100.0);
    out.set("EnemyCritChance", crit_chance);
    out.set("EnemyCritEffect", crit_effect);

    let mut enemy_dmg = [0.0; 5];
    let mut total_enemy_in = 0.0;
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let raw = env.enemy.damage(kind).unwrap_or(0.0);
        total_enemy_in += raw;
        let scaled = raw * enemy_dmg_mult * crit_effect;
        enemy_dmg[i] = scaled;
        out.set(&format!("{kind}EnemyDamage"), scaled);
    }
    out.set("totalEnemyDamageIn", total_enemy_in);
    (total_enemy_in, enemy_dmg)
}

fn suppress_multiplier(cat: &str, out: &Poe1CalcOutput) -> f64 {
    let eff_supp = out.stat("EffectiveSpellSuppressionChance");
    if (eff_supp - 100.0).abs() >= f64::EPSILON {
        return 1.0;
    }
    let supp_eff = out.stat("SpellSuppressionEffect");
    match cat {
        "Spell" | "SpellProjectile" => 1.0 - supp_eff / 100.0,
        "Average" => 1.0 - supp_eff / 100.0 / 2.0,
        _ => 1.0,
    }
}

struct HitInput<'a> {
    env: &'a Env<'a>,
    cfg: &'a EvalConfig,
    cat: &'a str,
    dr_max: f64,
    armour: f64,
    armour_def: f64,
    suppress_mult: f64,
    enemy_dmg_mult: f64,
}

fn incoming_hit_for_type(
    ctx: &HitInput<'_>,
    kind: &str,
    taken_dmg: f64,
    out: &mut Poe1CalcOutput,
) -> (f64, HitTypeInfo) {
    let (hit_mult, atk_mult, spell_mult) = taken_mult_for(ctx.env, ctx.cfg, kind);
    let taken_mult = match ctx.cat {
        "Melee" | "Projectile" => atk_mult,
        "Spell" | "SpellProjectile" => spell_mult,
        "Average" => f64::midpoint(spell_mult, atk_mult),
        _ => hit_mult,
    };
    let ignore_res = flag(ctx.env, &format!("SelfIgnore{kind}Resistance"));
    let resist = if ignore_res {
        0.0
    } else {
        out.stat(&format!("{kind}Resist"))
    };
    let enemy_pen = if ignore_res || flag(ctx.env, &format!("EnemyCannotPen{kind}Resistance")) {
        0.0
    } else {
        ctx.env.enemy.player_pen(kind)
    };
    let res_mult = 1.0 - (resist - enemy_pen) / 100.0;
    let flat_dr = if flag(ctx.env, &format!("SelfIgnoreBase{kind}DamageReduction")) {
        0.0
    } else {
        out.stat(&format!("Base{kind}DamageReductionWhenHit"))
    };
    let overwhelm =
        if flag(ctx.env, &format!("SelfIgnore{kind}DamageReduction")) || kind != "Physical" {
            0.0
        } else {
            ctx.env.enemy.physical_overwhelm
                + ctx
                    .env
                    .db
                    .sum(ModType::Base, &["EnemyPhysicalOverwhelm"], ctx.cfg)
        };
    let armour_pct = if flag(ctx.env, &format!("ArmourDoesNotApplyTo{kind}DamageTaken")) {
        0.0
    } else {
        ctx.env
            .db
            .sum(
                ModType::Base,
                &[&format!("ArmourAppliesTo{kind}DamageTaken")],
                ctx.cfg,
            )
            .min(100.0)
    };
    let eff_armour = (ctx.armour * armour_pct / 100.0) * (1.0 + ctx.armour_def);
    let armour_reduct = if armour_pct > 0.0 {
        round(armour_reduction_f(eff_armour, taken_dmg * res_mult)).min(ctx.dr_max)
    } else {
        0.0
    };
    let total_reduct = (armour_reduct + flat_dr).min(ctx.dr_max);
    let reduct_mult = 1.0 - (total_reduct - overwhelm).clamp(0.0, ctx.dr_max) / 100.0;
    let dr_pct = 100.0 - reduct_mult * 100.0;
    let taken_flat = taken_flat_for(ctx.env, ctx.cfg, kind, ctx.cat);
    let after_red_mult = taken_mult * ctx.suppress_mult;
    let taken_hit = (taken_dmg * res_mult * reduct_mult + taken_flat).max(0.0) * after_red_mult;
    out.set(&format!("{kind}DamageReduction"), dr_pct);
    out.set(&format!("{kind}TakenDamage"), taken_dmg);
    out.set(&format!("{kind}TakenHit"), taken_hit);
    let info = HitTypeInfo {
        resist_mult: res_mult,
        eff_applied_armour: eff_armour,
        flat_dr_pct: flat_dr,
        overwhelm_pct: overwhelm,
        after_reduction_taken_mult: after_red_mult,
        taken_flat,
        damage_reduction_pct: dr_pct,
        total_hit_pool: 0.0,
        enemy_damage_mult: ctx.enemy_dmg_mult,
    };
    (taken_hit, info)
}

fn compute_incoming_hits(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    shift_table: &[[f64; 5]; 5],
    cfg_evade: f64,
) -> (f64, [f64; 5], [HitTypeInfo; 5]) {
    let cfg = cfg();
    let enemy_dmg_mult = enemy_damage_mult(&env.enemy);
    let (total_enemy_in, enemy_dmg) = record_enemy_damage(env, out, cfg_evade, enemy_dmg_mult);

    let mut taken_dmg = [0.0; 5];
    for (from_idx, dmg) in enemy_dmg.iter().enumerate() {
        for (to_idx, pct) in shift_table[from_idx].iter().enumerate() {
            taken_dmg[to_idx] += dmg * pct / 100.0;
        }
    }
    let cat = env.enemy.damage_type.as_str();
    let ctx = HitInput {
        env,
        cfg: &cfg,
        cat,
        dr_max: out.stat("DamageReductionMax"),
        armour: out.stat("Armour"),
        armour_def: env.db.max_val(&["ArmourDefense"], &cfg).unwrap_or(0.0) / 100.0,
        suppress_mult: suppress_multiplier(cat, out),
        enemy_dmg_mult,
    };

    let mut total_taken_hit = 0.0;
    let mut taken_hits = [0.0; 5];
    let mut info = [HitTypeInfo::default(); 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let (taken_hit, hit_info) = incoming_hit_for_type(&ctx, kind, taken_dmg[i], out);
        taken_hits[i] = taken_hit;
        total_taken_hit += taken_hit;
        info[i] = hit_info;
    }
    out.set("totalTakenHit", total_taken_hit);
    (total_enemy_in, taken_hits, info)
}

fn ehp_mitigation_factors(cat: &str, out: &Poe1CalcOutput) -> (f64, f64, f64) {
    let block_chance = match cat {
        "Melee" | "Untyped" => out.stat("EffectiveBlockChance") / 100.0,
        "Average" => out.stat("EffectiveAverageBlockChance") / 100.0,
        _ => out.stat(&format!("Effective{cat}BlockChance")) / 100.0,
    };
    let block_effect = 1.0 - block_chance * (out.stat("BlockEffect") / 100.0);
    let mut suppress_chance = match cat {
        "Spell" | "SpellProjectile" | "Average" => {
            out.stat("EffectiveSpellSuppressionChance") / 100.0
        }
        _ => 0.0,
    };
    let suppression_effect = if suppress_chance < 1.0 {
        if cat == "Average" {
            suppress_chance /= 2.0;
        }
        1.0 - suppress_chance * (out.stat("SpellSuppressionEffect") / 100.0)
    } else {
        1.0
    };
    let extra_avoid = match cat {
        "Projectile" | "SpellProjectile" => out.stat("AvoidProjectilesChance"),
        "Average" => out.stat("AvoidProjectilesChance") / 2.0,
        _ => 0.0,
    };
    (block_effect, suppression_effect, extra_avoid)
}

fn apply_ehp_avoidance(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    taken_hits: [f64; 5],
    factors: (f64, f64, f64),
) -> ([f64; 5], f64) {
    let (block_effect, suppression_effect, extra_avoid) = factors;
    let specific_avoid = DAMAGE_TYPES
        .iter()
        .any(|k| out.stat(&format!("Avoid{k}DamageChance")) > 0.0);
    let worst = env.config.input_number("EHPUnluckyWorstOf");
    let cap = env
        .constants
        .and_then(|c| c.misc_const("AvoidChanceCap"))
        .unwrap_or(75.0);
    let mut mitigated = [0.0; 5];
    let mut avg_avoid = 0.0;
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let avoid = if specific_avoid {
            let a = (out.stat(&format!("Avoid{kind}DamageChance")) + extra_avoid).min(cap);
            unlucky_roll(a, worst)
        } else {
            0.0
        };
        avg_avoid += avoid;
        mitigated[i] = taken_hits[i] * block_effect * suppression_effect * (1.0 - avoid / 100.0);
    }
    avg_avoid /= 5.0;
    let dmg_chance = 100.0 * (block_effect * suppression_effect * (1.0 - avg_avoid / 100.0));
    (mitigated, dmg_chance)
}

fn compute_ehp(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    spec: &PoolSpec,
    taken_hits: [f64; 5],
    cfg_not_hit: f64,
    total_enemy_in: f64,
) {
    let cat = env.enemy.damage_type.as_str();
    if cat == "DamageOverTime" || total_enemy_in <= 0.0 {
        return;
    }
    let num_damaging = number_of_hits_to_die(taken_hits, spec);
    let factors = ehp_mitigation_factors(cat, out);
    let (mitigated, dmg_chance) = apply_ehp_avoidance(env, out, taken_hits, factors);
    let num_mitigated = if (dmg_chance - 100.0).abs() > f64::EPSILON {
        number_of_hits_to_die(mitigated, spec)
    } else {
        num_damaging
    };
    let total_hits = if cfg_not_hit >= 100.0 {
        f64::INFINITY
    } else {
        num_mitigated / (1.0 - cfg_not_hit / 100.0)
    };
    out.set("ConfiguredDamageChance", dmg_chance);
    if num_damaging.is_finite() {
        out.set("NumberOfDamagingHits", num_damaging);
    }
    if num_mitigated.is_finite() {
        out.set("NumberOfMitigatedDamagingHits", num_mitigated);
    }
    if total_hits.is_finite() {
        let ehp = total_hits * total_enemy_in;
        out.set("TotalNumberOfHits", total_hits);
        if ehp.is_finite() {
            out.set("TotalEHP", ehp);
        }
    }
}

/// Sets evade chances, `PhysicalDamageReduction`, EHP, and the `*MaximumHitTaken` stats.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    evade_chances(env, out);
    if env.constants.is_none() {
        return;
    }
    let (cfg_not_hit, cfg_evade) = not_hit_chances(env, out);
    let shift_table = build_shift_table(env);
    let (total_enemy_in, taken_hits, mut info) =
        compute_incoming_hits(env, out, &shift_table, cfg_evade);
    let (spec, total_pools) = build_pools(env, out);
    for (i, pool) in total_pools.into_iter().enumerate() {
        info[i].total_hit_pool = pool;
    }
    compute_ehp(env, out, &spec, taken_hits, cfg_not_hit, total_enemy_in);

    let dr_max = out.stat("DamageReductionMax");
    let mut min_hit = f64::INFINITY;
    let mut second_min = f64::INFINITY;
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let hit = max_hit_for_type(i, &shift_table, &info, &spec, dr_max);
        if hit.is_finite() {
            out.set(&format!("{kind}MaximumHitTaken"), hit);
        }
        if hit < min_hit {
            second_min = min_hit;
            min_hit = hit;
        } else if hit < second_min {
            second_min = hit;
        }
    }
    if second_min.is_finite() {
        out.set("SecondMinimalMaximumHitTaken", second_min);
    }
}
