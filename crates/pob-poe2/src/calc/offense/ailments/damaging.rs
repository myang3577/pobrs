//! Magnitude, duration, and stacking of damaging ailments.

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::{
    AilmentEnv, AilmentParts, AilmentSpec, DamagingAilmentOut, ailment_crit_chance,
    ailment_source_damage, dot_cfg_for, enemy_dot_eff_mult, mod_mult, number_override,
};
use crate::calc::damage::TYPES;
use crate::calc::offense::HandResult;
use crate::calc::offense::hands::ailment_hit_rate;

/// Rate modifier, duration, base duration, and duration modifier of an ailment.
fn ailment_rate_and_duration(
    ctx: &AilmentEnv<'_>,
    cfg: &EvalConfig,
    dot_cfg: &EvalConfig,
    spec: &AilmentSpec,
    dmg_idx: usize,
) -> (f64, f64, (f64, f64)) {
    let ailment = spec.name;
    let type_mod = if dmg_idx == 0 || dmg_idx == 4 {
        TYPES[dmg_idx]
    } else {
        "Elemental"
    };
    let faster = mod_mult(ctx.db, cfg, &[&format!("{ailment}Faster")])
        + ctx
            .env
            .enemy_db
            .sum(ModType::Inc, &[&format!("Self{ailment}Faster")], cfg)
            / 100.0;
    let slower = mod_mult(ctx.db, cfg, &[&format!("{ailment}Slower")]).max(1e-6);
    let rate_mod = (faster / slower).max(0.0);
    let skill_duration = ctx.skill_duration(ailment);
    let dur_base = skill_duration.unwrap_or_else(|| {
        let base = format!("{ailment}DurationBase");
        number_override(&ctx.env.db, &base, &EvalConfig::default())
            .unwrap_or_else(|| (spec.duration)(&ctx.env.misc))
    });
    let mut dur_keys = vec![
        format!("Enemy{ailment}Duration"),
        "EnemyAilmentDuration".to_owned(),
        format!("Enemy{type_mod}AilmentDuration"),
        "DamagingAilmentDuration".to_owned(),
    ];
    if skill_duration.is_some() {
        dur_keys.push("Duration".to_owned());
    }
    let dur_strs: Vec<&str> = dur_keys.iter().map(String::as_str).collect();
    let e_dur_keys = [
        format!("Self{ailment}Duration"),
        "SelfAilmentDuration".to_owned(),
        format!("Self{type_mod}AilmentDuration"),
    ];
    let e_dur_strs: Vec<&str> = e_dur_keys.iter().map(String::as_str).collect();
    let dur_mod = (mod_mult(ctx.db, dot_cfg, &dur_strs)
        * mod_mult(&ctx.env.enemy_db, cfg, &e_dur_strs))
    .max(0.0);
    let duration = dur_base * dur_mod / rate_mod.max(1e-6) * ctx.debuff_dur_mult;
    (rate_mod, duration, (dur_base, dur_mod))
}

fn ailment_max_stacks(db: &dyn ModStore, cfg: &EvalConfig, ailment: &str) -> (bool, f64) {
    let can_stack = db.flag(&[&format!("{ailment}CanStack")], cfg);
    let stacks_key = format!("{ailment}Stacks");
    let max_stacks = if !can_stack {
        1.0
    } else if let Some(ModValue::Number(ov)) = db.override_val(&[&stacks_key], cfg) {
        ov.max(1.0)
    } else {
        ((1.0 + db.sum(ModType::Base, &[&stacks_key], cfg)) * db.more(&[&stacks_key], cfg)).max(1.0)
    };
    (can_stack, max_stacks)
}

/// Share in percent of the damage per second of an ailment that its ground deals.
fn ailment_ground_mult(ctx: &AilmentEnv<'_>, cfg: &EvalConfig, ailment: &str) -> f64 {
    let key = match ailment {
        "Ignite" => "IgniteDpsAsBurningGround",
        "Poison" => "PoisonDpsAsCausticGround",
        _ => return 0.0,
    };
    ctx.db
        .max_val(&[key], cfg)
        .unwrap_or(0.0)
        .max(ctx.env.enemy_db.max_val(&[key], cfg).unwrap_or(0.0))
}

/// The configured number of stacks of the enemy (`configStacks`). Gas Cloud and Necrotic Poison
/// ignore it.
fn config_stacks(ctx: &AilmentEnv<'_>, ailment: &str) -> f64 {
    if super::poison_kind(ctx.setup, ailment) != super::PoisonKind::Regular {
        return 0.0;
    }
    ctx.env.enemy_db.sum(
        ModType::Base,
        &[&format!("Multiplier:{ailment}Stacks")],
        &EvalConfig::default(),
    )
}

/// Number of active stacks of an ailment. The configured number of stacks replaces it.
fn ailment_stacks(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    (chance_per_hit, duration): (f64, f64),
    config_stacks: f64,
) -> f64 {
    let mut stacks = (pass.hit_chance / 100.0) * (chance_per_hit / 100.0) * pass.dps_multiplier;
    let rate = ailment_hit_rate(pass, ctx.hit_speed);
    if rate > 0.0 {
        stacks *= duration * rate;
        if let Some(totems) = ctx.summoned_totems {
            stacks *= totems;
        }
    }
    if config_stacks > 0.0 {
        stacks = config_stacks;
    }
    stacks
}

/// Average source damage of one application of an ailment, unlike the damage that favors the
/// strongest of overlapping ailments.
fn application_damage(
    (hit_min, hit_max, crit_min, crit_max): (f64, f64, f64, f64),
    (chance_on_hit, chance_on_crit): (f64, f64),
    crit_chance: f64,
) -> f64 {
    let crit = crit_chance / 100.0;
    let (from_hit, from_crit) = (chance_on_hit * (1.0 - crit), chance_on_crit * crit);
    let total = from_hit + from_crit;
    if total <= 0.0 {
        return 0.0;
    }
    (f64::midpoint(hit_min, hit_max) * from_hit + f64::midpoint(crit_min, crit_max) * from_crit)
        / total
}

/// The damage type that the enemy takes of the ailment of the damage type `dmg_idx`, which
/// modifiers can change to chaos or fire.
fn taken_type(db: &dyn ModStore, cfg: &EvalConfig, ailment: &str, dmg_idx: usize) -> usize {
    if db.flag(&[&format!("{ailment}ToChaos")], cfg) {
        4
    } else if db.flag(&[&format!("{ailment}ToFire")], cfg) {
        3
    } else {
        dmg_idx
    }
}

struct AilmentRollSource {
    source: (f64, f64, f64, f64),
    ailment_crit: f64,
    denom: f64,
    source_mult: f64,
    base_dmg: f64,
    roll_avg: f64,
}

fn ailment_roll_source(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    spec: &AilmentSpec,
    (on_hit, chance_on_crit): (f64, f64),
    (stacks, max_stacks, stack_potential): (f64, f64, f64),
) -> AilmentRollSource {
    let cfg = &pass.cfg;
    let crit_frac = pass.crit_chance / 100.0;
    let roll_avg = if stack_potential > 1.0 {
        (stacks - (max_stacks - 1.0) / 2.0) / (stacks + 1.0)
    } else {
        0.5
    };
    let ailment_crit = ailment_crit_chance(
        ctx.db,
        cfg,
        100.0 * (1.0 - (1.0 - crit_frac).powf(stack_potential.max(1.0))),
    );
    let source = ailment_source_damage(ctx.db, cfg, &pass.hits, spec.name, spec.scales_from);
    let (hit_min, hit_max, crit_min, crit_max) = source;
    let c_hit = on_hit * (1.0 - ailment_crit / 100.0);
    let c_crit = chance_on_crit * (ailment_crit / 100.0);
    let denom = c_hit + c_crit;
    let source_mult = ctx
        .db
        .more(&[&format!("{}AsThoughDealing", spec.name)], cfg);
    let hit_avg = hit_min + (hit_max - hit_min) * roll_avg;
    let crit_avg = crit_min + (crit_max - crit_min) * roll_avg;
    // Without a chance, upstream's base value is NaN: it keeps the chance, duration, and stack
    // outputs, but not the damage (`CalcOffence.lua:5706`).
    let base_dmg = if denom > 0.0 {
        (hit_avg * c_hit + crit_avg * c_crit) / denom * source_mult
    } else {
        0.0
    };
    AilmentRollSource {
        source,
        ailment_crit,
        denom,
        source_mult,
        base_dmg,
        roll_avg,
    }
}

/// `EvalConfig` of a damaging ailment, overriding `BleedAggravated` when the skill always
/// aggravates bleeding on hit.
fn ailment_dot_cfg(
    ctx: &AilmentEnv<'_>,
    cfg: &EvalConfig,
    ailment: &str,
    dmg_idx: usize,
) -> EvalConfig {
    let mut dot_cfg = dot_cfg_for(cfg, ailment, dmg_idx);
    if ailment == "Bleed"
        && ctx
            .setup
            .data
            .get("aggravateBleedingOnHitChance")
            .is_some_and(|&chance| chance >= 100.0)
    {
        dot_cfg
            .override_conditions
            .insert("BleedAggravated".to_owned(), true);
    }
    dot_cfg
}

pub(in crate::calc::offense) fn calc_damaging_ailment(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    spec: &AilmentSpec,
    dmg_idx: usize,
    chance_on_hit: f64,
    chance_on_crit: f64,
) -> Option<DamagingAilmentOut> {
    let cfg = &pass.cfg;
    let on_hit = if ctx.ailment_mode_crit {
        0.0
    } else {
        chance_on_hit
    };
    if (on_hit + chance_on_crit) <= 0.0 {
        return None;
    }
    let dot_cfg = ailment_dot_cfg(ctx, cfg, spec.name, dmg_idx);
    let ailment = spec.name;
    let poison = super::poison_kind(ctx.setup, ailment);
    let (can_stack, max_stacks) = match poison {
        super::PoisonKind::GasCloud => (false, 1.0),
        super::PoisonKind::Necrotic => (true, f64::INFINITY),
        super::PoisonKind::Regular => ailment_max_stacks(ctx.db, cfg, ailment),
    };
    let (rate_mod, duration, duration_parts) =
        ailment_rate_and_duration(ctx, cfg, &dot_cfg, spec, dmg_idx);

    let crit_frac = pass.crit_chance / 100.0;
    let chance_per_hit = on_hit * (1.0 - crit_frac) + chance_on_crit * crit_frac;
    let config_stacks = config_stacks(ctx, ailment);
    let stacks = if poison == super::PoisonKind::GasCloud {
        1.0
    } else {
        ailment_stacks(ctx, pass, (chance_per_hit, duration), config_stacks)
    };
    let stack_potential = stacks / max_stacks;
    let roll = ailment_roll_source(
        ctx,
        pass,
        spec,
        (on_hit, chance_on_crit),
        (stacks, max_stacks, stack_potential),
    );
    let mag_eff = mod_mult(ctx.db, &dot_cfg, &["AilmentMagnitude"]);
    let percent_base = (spec.percent)(&ctx.env.misc) * mag_eff;
    let base_val = roll.base_dmg * percent_base;

    let eff_dmg_idx = taken_type(ctx.db, cfg, ailment, dmg_idx);
    let eff_mult = enemy_dot_eff_mult(ctx.enemy, &dot_cfg, eff_dmg_idx);
    let effect_mod = mod_mult(ctx.db, &dot_cfg, &["AilmentEffect"]);
    let dot_cap = ctx.env.misc.dot_dps_cap;
    let unmitigated_unit_dps = base_val * effect_mod * rate_mod;
    let unit_dps = unmitigated_unit_dps * eff_mult;
    let applied_stacks = stacks.min(max_stacks);
    let dps = (unit_dps * applied_stacks).min(dot_cap);
    let ground_mult = ailment_ground_mult(ctx, cfg, ailment);
    let ground_dps = (unit_dps * ground_mult / 100.0).min(dot_cap);

    Some(DamagingAilmentOut {
        chance: roll.denom,
        chance_on_hit: on_hit,
        chance_on_crit,
        chance_per_hit,
        duration,
        stacks_max: max_stacks,
        stack_potential,
        roll_average: roll.roll_avg * 100.0,
        dps,
        damage: dps * duration,
        eff_mult,
        magnitude_effect: mag_eff,
        can_stack,
        unmitigated_dps: unmitigated_unit_dps * applied_stacks,
        unmitigated_damage: application_damage(
            roll.source,
            (on_hit, chance_on_crit),
            ailment_crit_chance(ctx.db, cfg, pass.crit_chance),
        ) * roll.source_mult
            * percent_base
            * effect_mod
            * rate_mod
            * duration,
        ground_dps,
        base_dps: base_val,
        effect_mod,
        rate_mod,
        applied_stacks,
        dot_cfg,
        parts: AilmentParts {
            source: roll.source,
            stacks,
            config_stacks,
            ailment_crit: roll.ailment_crit,
            source_mult: roll.source_mult,
            duration: duration_parts,
            damage_type: eff_dmg_idx,
            percent: (spec.percent)(&ctx.env.misc),
            ground_mult,
        },
    })
}
