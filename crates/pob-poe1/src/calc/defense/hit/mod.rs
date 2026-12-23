//! Evade chance, physical damage reduction, maximum hit taken, and Total EHP (`CalcDefence`).

mod drain_breakdown;
mod evasion;
mod max_hit;
mod stun;
mod ward;

use self::evasion::evade_chances;
use self::max_hit::max_hit_for_type;
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::ehp_keys::{self, HitRecord, taken_flat_for, taken_mult_for};
use super::pool_drain::{EhpFactors, GainWhenHit, ehp_mitigation_factors, number_of_hits_to_die};
use super::pools::{
    DAMAGE_TYPES, HitTypeInfo, PoolSpec, armor_reduction_f, build_pools, build_shift_table,
    enemy_damage_mult,
};
use super::{cfg, flag};
use crate::calc::breakdown::calcs::defense::ehp;
use crate::calc::breakdown::calcs::defense::taken::{self, HitMitigation};
use crate::calc::breakdown::defense as breakdown;
use crate::calc::modlib::round;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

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

/// `breakdown.ConfiguredNotHitChance`.
fn not_hit_breakdown(env: &Env<'_>, out: &mut Poe1CalcOutput, chance: f64) {
    let cat = env.enemy.damage_type.as_str();
    if cat == "DamageOverTime" || out.breakdowns.is_none() {
        return;
    }
    let specific = out.flags.get("specificTypeAvoidance") == Some(&true);
    let hit = ehp::NotHit {
        melee_evade: out.stat("MeleeEvadeChance"),
        projectile_evade: out.stat("ProjectileEvadeChance"),
        attack_dodge: out.stat("AttackDodgeChance"),
        spell_dodge: out.stat("SpellDodgeChance"),
        avoid_projectiles: (!specific).then(|| out.stat("AvoidProjectilesChance")),
        avoid_all: out.stat("AvoidAllDamageFromHitsChance"),
        worst_of: env.config.input_number("EHPUnluckyWorstOf").unwrap_or(1.0),
        chance,
    };
    if let Some(b) = out.breakdown() {
        ehp::not_hit_chance(b, cat, &hit);
    }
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
    let stacks = ctx
        .env
        .constants
        .monster
        .impaled_debuff_number_of_reflected_hits;
    stacks * chance / 100.0 * out.stat("PhysicalTakenReflect")
}

struct HitInput<'a> {
    env: &'a Env<'a>,
    cfg: &'a EvalConfig,
    cat: &'a str,
    hit_less: bool,
    dr_max: f64,
    armor: f64,
    armor_def: f64,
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

/// Armor that applies to hits of one type, and the percentage of armor that applies, or `None`
/// when ward replaces armor.
fn applied_armor(ctx: &HitInput<'_>, kind: &str, out: &Poe1CalcOutput) -> (f64, Option<f64>) {
    if let Some(ward) = ward::armor(ctx.env, kind, out) {
        return (ward, None);
    }
    if flag(ctx.env, &format!("ArmourDoesNotApplyTo{kind}DamageTaken")) {
        return (0.0, Some(0.0));
    }
    let name = format!("ArmourAppliesTo{kind}DamageTaken");
    let percent = ctx.env.db.sum(ModType::Base, &[&name], ctx.cfg).min(100.0);
    let armor = (ctx.armor * percent / 100.0) * (1.0 + ctx.armor_def);
    (armor, Some(percent))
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
    let (eff_armor, armor_applies) = applied_armor(ctx, kind, out);
    let reduction_mult = |damage: f64| {
        let armor_reduct = round(armor_reduction_f(eff_armor, damage)).min(ctx.dr_max);
        let total_reduct = (armor_reduct + flat_dr).min(ctx.dr_max);
        1.0 - (total_reduct - overwhelm).clamp(0.0, ctx.dr_max) / 100.0
    };
    let reduct_mult = reduction_mult(taken_dmg * res_mult);
    let dr_pct = 100.0 - reduct_mult * 100.0;
    let taken_flat = taken_flat_for(ctx.env, ctx.cfg, kind, ctx.cat);
    let after_red_mult = taken_mult * ctx.suppress_mult;
    let stored = taken_dmg * res_mult * ctx.env.constants.misc.impale_stored_damage_base;
    let impale = stored * reduction_mult(stored) * impale_uses(ctx, kind, out);
    let taken_hit =
        (taken_dmg * res_mult * reduct_mult + taken_flat).max(0.0) * after_red_mult + impale;
    out.set(&format!("{kind}DamageReduction"), dr_pct);
    out.set(&format!("{kind}TakenDamage"), taken_dmg);
    out.set(&format!("{kind}TakenHit"), taken_hit);
    if let Some(b) = out.breakdown() {
        let hit = HitMitigation {
            resist,
            enemy_pen,
            res_mult,
            reduction: flat_dr,
            overwhelm,
            damage: taken_dmg,
            armor_reduct: round(armor_reduction_f(eff_armor, taken_dmg * res_mult)).min(ctx.dr_max),
            armor_applies,
            reduct_mult,
            taken_flat,
            taken_mult,
            suppress_mult: ctx.suppress_mult,
            impale,
            total: if taken_dmg > 0.0 {
                taken_hit / taken_dmg
            } else {
                0.0
            },
        };
        taken::damage_reduction(b, kind, &hit);
        taken::taken_hit_mult(b, kind, &hit);
    }
    let info = HitTypeInfo {
        resist_mult: res_mult,
        eff_applied_armor: eff_armor,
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
        armor: out.stat("Armour"),
        armor_def: env.db.max_val(&["ArmourDefense"], &cfg).unwrap_or(0.0) / 100.0,
        suppress_mult: suppress_multiplier(cat, out),
    };

    if let Some(b) = out.breakdown() {
        taken::taken_damage(b, &enemy_dmg, shift_table, &taken_dmg);
    }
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

/// The hits after block, suppression, and avoidance, the chance to take damage, and the average
/// chance to avoid damage.
fn apply_ehp_avoidance(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    taken_hits: [f64; 5],
    factors: &EhpFactors,
) -> ([f64; 5], f64, f64) {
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
    (mitigated, dmg_chance, avg_avoid)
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
    let misc = &env.constants.misc;
    let num_damaging =
        number_of_hits_to_die(taken_hits, spec, track_loss, GainWhenHit::default(), misc).num_hits;
    let cannot_be_blocked = env.enemy_db.flag(&["CannotBeBlocked"], &cfg());
    let factors = ehp_mitigation_factors(cat, cannot_be_blocked, out);
    let gain = GainWhenHit::from_env(env, out, cat, &factors, num_damaging);
    let (mitigated, dmg_chance, avg_avoid) = apply_ehp_avoidance(env, out, taken_hits, &factors);
    let limit_mit = track_recoup || track_loss || gain.active;
    let mit_drain = ((dmg_chance - 100.0).abs() > f64::EPSILON || limit_mit)
        .then(|| number_of_hits_to_die(mitigated, spec, limit_mit, gain, misc));
    let num_mitigated = mit_drain.as_ref().map_or(num_damaging, |d| d.num_hits);
    record_mitigated_drain(mit_drain.as_ref(), track_recoup, track_loss, out);
    let total_hits = if cfg_not_hit >= 100.0 {
        f64::INFINITY
    } else {
        num_mitigated / (1.0 - cfg_not_hit / 100.0)
    };
    out.set("ConfiguredDamageChance", dmg_chance);
    let show_block_effect = out.flags.get("ShowBlockEffect") == Some(&true);
    let block_effect = show_block_effect.then(|| out.stat("BlockEffect"));
    if let Some(b) = out.breakdown() {
        let block = (factors.block_chance, block_effect);
        let rest = (factors.suppression_effect, avg_avoid, dmg_chance);
        ehp::damage_chance(b, cat, block, rest);
        let hits = (num_mitigated, cfg_not_hit, total_hits);
        ehp::effective_hit_pool(b, hits, total_enemy_in);
    }
    if num_damaging.is_finite() {
        out.set("NumberOfDamagingHits", num_damaging);
    }
    out.set_unbounded("NumberOfMitigatedDamagingHits", num_mitigated);
    out.set_unbounded("TotalNumberOfHits", total_hits);
    out.set_unbounded("TotalEHP", total_hits * total_enemy_in);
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
    not_hit_breakdown(env, out, cfg_not_hit);
    let shift_table = build_shift_table(env);
    let (total_enemy_in, taken_hits, mut info) =
        compute_incoming_hits(env, out, &shift_table, cfg_evade);
    if let Some(b) = detail
        .as_deref_mut()
        .filter(|b| b.stat_key == "PhysicalDamageReduction")
    {
        let i = info[0];
        let hit = out.stat("PhysicalTakenDamage") * i.resist_mult;
        let armor_reduction = if i.eff_applied_armor > 0.0 {
            round(armor_reduction_f(i.eff_applied_armor, hit)).min(out.stat("DamageReductionMax"))
        } else {
            0.0
        };
        breakdown::capture_physical_reduction(
            b,
            env,
            out,
            (
                i.eff_applied_armor,
                hit,
                armor_reduction,
                i.flat_dr_pct,
                i.overwhelm_pct,
            ),
        );
    }
    stun::record_stun(env, out);
    ehp_keys::record_allies(env, out);
    let (spec, total_pools) = build_pools(env, out);
    for (i, pool) in total_pools.into_iter().enumerate() {
        info[i].total_hit_pool = pool;
    }
    compute_ehp(env, out, &spec, taken_hits, cfg_not_hit, total_enemy_in);

    for hit in &mut info {
        hit.after_reduction_taken_mult *= 1.0 - spec.arctic_mitigation;
    }
    let dr_max = out.stat("DamageReductionMax");
    let passes = env.constants.misc.max_hit_smoothing_passes;
    let mut min_hit = f64::INFINITY;
    let mut second_min = f64::INFINITY;
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let key = format!("{kind}MaximumHitTaken");
        let row = detail.as_deref_mut().filter(|b| b.stat_key == key);
        let (hit, approximate) =
            max_hit_for_type(i, &shift_table, &info, (&spec, dr_max), passes, row);
        out.set_unbounded(&key, hit);
        if out.breakdowns.is_some() {
            let tables = (&shift_table, &info);
            drain_breakdown::max_hit(i, (hit, approximate), tables, &spec, out);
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
    if out.breakdowns.is_some() {
        drain_breakdown::taken_hit(taken_hits, &spec, out);
    }
}
