//! Evade chance, physical damage reduction, maximum hit taken, and Total EHP (`CalcDefence`).

use pob_core::BreakdownUnit::Percent;
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::ehp_keys::{self, HitRecord, taken_flat_for, taken_mult_for};
use super::max_hit::max_hit_for_type;
use super::pool_drain::{EhpFactors, GainWhenHit, ehp_mitigation_factors, number_of_hits_to_die};
use super::pools::{
    DAMAGE_TYPES, HitTypeInfo, PoolSpec, armour_reduction_f, build_pools, build_shift_table,
    enemy_damage_mult,
};
use super::{cfg, flag};
use crate::calc::breakdown::defence as breakdown;
use crate::calc::modlib::{hit_chance, modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Share of a hit that Impale stores, and the number of stacks that a later hit uses.
const IMPALE_STORED_BASE: f64 = 0.1;
const IMPALE_STACKS: f64 = 5.0;

fn evade_chances(env: &Env<'_>, out: &mut Poe1CalcOutput, mut detail: Option<&mut StatBreakdown>) {
    let accuracy = env
        .constants
        .monster_tables
        .accuracy
        .at_level(env.enemy_level);
    let cfg = cfg();
    let (evade, melee, projectile) = if flag(env, "CannotEvade")
        || env.enemy_db.flag(&["CannotBeEvaded"], &cfg)
    {
        if let Some(b) = detail {
            b.add_components(&[("Evasion disabled", 0.0, Percent)]);
        }
        (0.0, 0.0, 0.0)
    } else if flag(env, "AlwaysEvade") {
        if let Some(b) = detail {
            b.add_components(&[("Always evade", 100.0, Percent)]);
        }
        (100.0, 100.0, 100.0)
    } else {
        let flat = env.db.sum(ModType::Base, &["EvadeChance"], &cfg);
        let max = env.constants.misc.evade_chance_cap;
        let acc = round(
            (accuracy + env.enemy_db.sum(ModType::Base, &["Accuracy"], &cfg))
                * modifier(&env.enemy_db, &cfg, &["Accuracy"]),
        );
        let enemy_hit = modifier(&env.enemy_db, &cfg, &["HitChance"]);
        let base = |evasion| 100.0 - (hit_chance(evasion, acc) - flat) * enemy_hit;
        let mut chance = |stat: &str, extra: &str| {
            let evasion = round(out.stat("Evasion") * modifier(&env.db, &cfg, &[stat])).max(0.0);
            let factor = modifier(&env.db, &cfg, &["EvadeChance", extra]);
            if extra == "MeleeEvadeChance"
                && let Some(b) = detail.as_deref_mut()
            {
                breakdown::capture_evasion(b, env, (evasion, acc, flat, enemy_hit, factor, max));
            }
            (base(evasion) * factor).clamp(0.0, max)
        };
        (
            base(out.stat("Evasion")),
            chance("MeleeEvasion", "MeleeEvadeChance"),
            chance("ProjectileEvasion", "ProjectileEvadeChance"),
        )
    };
    out.set("MeleeEvadeChance", melee);
    out.set("ProjectileEvadeChance", projectile);
    let split = (melee - projectile).abs() >= f64::EPSILON;
    out.set_flag("noSplitEvade", !split);
    out.set("EvadeChance", if split { evade } else { melee });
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

/// How much of the damage that Impale stores a hit of `kind` adds on average.
fn impale_uses(ctx: &HitInput<'_>, kind: &str, out: &Poe1CalcOutput) -> f64 {
    if kind != "Physical" {
        return 0.0;
    }
    let (flags, share) = match ctx.cat {
        "Melee" | "Projectile" => (ModFlags::ATTACK, 1.0),
        "Average" => (ModFlags::ATTACK, 0.5),
        _ => (ModFlags::NONE, 1.0),
    };
    let cfg = EvalConfig {
        flags,
        ..EvalConfig::default()
    };
    let chance = ctx.env.enemy_db.sum(ModType::Base, &["ImpaleChance"], &cfg);
    // Upstream subtracts the percentage from 1, so any chance to avoid Impale prevents it.
    let chance = (chance * share * (1.0 - out.stat("ImpaleAvoidChance"))).max(0.0);
    IMPALE_STACKS * chance / 100.0 * out.stat("PhysicalTakenReflect")
}

struct HitInput<'a> {
    env: &'a Env<'a>,
    cfg: &'a EvalConfig,
    cat: &'a str,
    hit_less: bool,
    dr_max: f64,
    armour: f64,
    armour_def: f64,
    suppress_mult: f64,
}

/// Damage taken multiplier of `kind` for the configured type of hit.
fn category_taken_mult(ctx: &HitInput<'_>, kind: &str) -> f64 {
    let (hit_mult, atk_mult, spell_mult) = taken_mult_for(ctx.env, ctx.cfg, kind);
    match ctx.cat {
        "Melee" | "Projectile" => atk_mult,
        "Spell" | "SpellProjectile" => spell_mult,
        "Average" => f64::midpoint(spell_mult, atk_mult),
        _ => hit_mult,
    }
}

fn incoming_hit_for_type(
    ctx: &HitInput<'_>,
    kind: &str,
    taken_dmg: f64,
    out: &mut Poe1CalcOutput,
) -> (f64, HitTypeInfo) {
    let taken_mult = category_taken_mult(ctx, kind);
    let ignore_res = flag(ctx.env, &format!("SelfIgnore{kind}Resistance"));
    let resist = if ignore_res {
        0.0
    } else {
        out.stat(&format!("{kind}Resist"))
    };
    let enemy_pen = if ctx.hit_less
        || ignore_res
        || flag(ctx.env, &format!("EnemyCannotPen{kind}Resistance"))
    {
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
    let overwhelm = if ctx.hit_less || flag(ctx.env, &format!("SelfIgnore{kind}DamageReduction")) {
        0.0
    } else {
        ehp_keys::enemy_overwhelm(ctx.env, ctx.cfg, kind)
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
    let reduction_mult = |damage: f64| {
        let armour_reduct = if armour_pct > 0.0 {
            round(armour_reduction_f(eff_armour, damage)).min(ctx.dr_max)
        } else {
            0.0
        };
        let total_reduct = (armour_reduct + flat_dr).min(ctx.dr_max);
        1.0 - (total_reduct - overwhelm).clamp(0.0, ctx.dr_max) / 100.0
    };
    let reduct_mult = reduction_mult(taken_dmg * res_mult);
    let dr_pct = 100.0 - reduct_mult * 100.0;
    let taken_flat = taken_flat_for(ctx.env, ctx.cfg, kind, ctx.cat);
    let after_red_mult = taken_mult * ctx.suppress_mult;
    let stored = taken_dmg * res_mult * IMPALE_STORED_BASE;
    let impale = stored * reduction_mult(stored) * impale_uses(ctx, kind, out);
    let taken_hit =
        (taken_dmg * res_mult * reduct_mult + taken_flat).max(0.0) * after_red_mult + impale;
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
        enemy_damage_mult: enemy_damage_mult(&ctx.env.enemy_db, kind),
    };
    let record = HitRecord {
        kind,
        cfg: ctx.cfg,
        taken_damage: taken_dmg,
        taken_hit,
        reduct_mult,
        info: &info,
    };
    ehp_keys::record_hit(ctx.env, &record, out);
    (taken_hit, info)
}

fn compute_incoming_hits(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    shift_table: &[[f64; 5]; 5],
    cfg_evade: f64,
) -> (f64, [f64; 5], [HitTypeInfo; 5]) {
    let cfg = cfg();
    let (total_enemy_in, enemy_dmg) = super::derived_keys::record_enemy_damage(env, out, cfg_evade);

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
        hit_less: cat == "DamageOverTime",
        dr_max: out.stat("DamageReductionMax"),
        armour: out.stat("Armour"),
        armour_def: env.db.max_val(&["ArmourDefense"], &cfg).unwrap_or(0.0) / 100.0,
        suppress_mult: suppress_multiplier(cat, out),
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
    out.set("totalTakenDamage", taken_dmg.iter().sum());
    (total_enemy_in, taken_hits, info)
}

fn apply_ehp_avoidance(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    taken_hits: [f64; 5],
    factors: &EhpFactors,
) -> ([f64; 5], f64) {
    let (block_effect, suppression_effect, extra_avoid) = (
        factors.block_effect,
        factors.suppression_effect,
        factors.extra_avoid,
    );
    let specific_avoid = DAMAGE_TYPES
        .iter()
        .any(|k| out.stat(&format!("Avoid{k}DamageChance")) > 0.0);
    let worst = env.config.input_number("EHPUnluckyWorstOf");
    let cap = env.constants.misc.avoid_chance_cap;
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

fn record_mitigated_drain(
    drain: Option<&super::pool_drain::DrainResult>,
    track_recoup: bool,
    track_loss: bool,
    out: &mut Poe1CalcOutput,
) {
    let Some(drain) = drain else {
        return;
    };
    if track_recoup {
        for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
            out.set(&format!("{kind}RecoupableDamageTaken"), drain.recoupable[i]);
        }
    }
    if track_loss {
        out.set("LifeLossLostOverTime", drain.life_loss_over_time);
        out.set(
            "LifeBelowHalfLossLostOverTime",
            drain.life_below_half_loss_over_time,
        );
    }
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
    let track_recoup = out.stat("anyRecoup") > 0.0;
    let track_loss = spec.prevented_total > 0.0;
    let num_damaging =
        number_of_hits_to_die(taken_hits, spec, track_loss, GainWhenHit::default()).num_hits;
    let cannot_be_blocked = env.enemy_db.flag(&["CannotBeBlocked"], &cfg());
    let factors = ehp_mitigation_factors(cat, cannot_be_blocked, out);
    let gain = GainWhenHit::from_env(env, out, cat, &factors, num_damaging);
    let (mitigated, dmg_chance) = apply_ehp_avoidance(env, out, taken_hits, &factors);
    let limit_mit = track_recoup || track_loss || gain.active;
    let mit_drain = ((dmg_chance - 100.0).abs() > f64::EPSILON || limit_mit)
        .then(|| number_of_hits_to_die(mitigated, spec, limit_mit, gain));
    let num_mitigated = mit_drain.as_ref().map_or(num_damaging, |d| d.num_hits);
    record_mitigated_drain(mit_drain.as_ref(), track_recoup, track_loss, out);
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
pub(super) fn calculate(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    mut detail: Option<&mut StatBreakdown>,
) {
    ehp_keys::record_taken_multipliers(env, out);
    evade_chances(
        env,
        out,
        detail
            .as_deref_mut()
            .filter(|b| b.stat_key == "MeleeEvadeChance"),
    );
    let (cfg_not_hit, cfg_evade) = not_hit_chances(env, out);
    let shift_table = build_shift_table(env);
    let (total_enemy_in, taken_hits, mut info) =
        compute_incoming_hits(env, out, &shift_table, cfg_evade);
    if let Some(b) = detail
        .as_deref_mut()
        .filter(|b| b.stat_key == "PhysicalDamageReduction")
    {
        let i = info[0];
        let hit = out.stat("PhysicalTakenDamage") * i.resist_mult;
        let armour_reduction = if i.eff_applied_armour > 0.0 {
            round(armour_reduction_f(i.eff_applied_armour, hit)).min(out.stat("DamageReductionMax"))
        } else {
            0.0
        };
        breakdown::capture_physical_reduction(
            b,
            env,
            out,
            (
                i.eff_applied_armour,
                hit,
                armour_reduction,
                i.flat_dr_pct,
                i.overwhelm_pct,
            ),
        );
    }
    ehp_keys::record_stun(env, out);
    ehp_keys::record_allies(env, out);
    let (spec, total_pools) = build_pools(env, out);
    for (i, pool) in total_pools.into_iter().enumerate() {
        info[i].total_hit_pool = pool;
    }
    compute_ehp(env, out, &spec, taken_hits, cfg_not_hit, total_enemy_in);

    let dr_max = out.stat("DamageReductionMax");
    let mut min_hit = f64::INFINITY;
    let mut second_min = f64::INFINITY;
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let key = format!("{kind}MaximumHitTaken");
        let row = detail.as_deref_mut().filter(|b| b.stat_key == key);
        let hit = max_hit_for_type(i, &shift_table, &info, &spec, dr_max, row);
        if hit.is_finite() {
            out.set(&key, hit);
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
