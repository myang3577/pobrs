//! `PoE` 2 damaging and non-damaging ailments (`CalcOffence.lua` upstream).

pub(in crate::calc) mod non_damaging;
pub(super) mod record;
pub(super) mod threshold;

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2MiscConstants;

use super::HandResult;
use super::hands::ailment_hit_rate;
use crate::calc::damage::{Enemy, HitPass, TYPES, is_elemental};
use crate::calc::setup::Env;

#[derive(Debug, Clone, Copy)]
pub(super) struct AilmentSpec {
    pub name: &'static str,
    pub default_dmg_type: usize,
    pub scales_from: [bool; 5],
    /// Damage per second as a share of the hit damage.
    pub percent: fn(&Poe2MiscConstants) -> f64,
    /// Duration in seconds.
    pub duration: fn(&Poe2MiscConstants) -> f64,
}

pub(super) const BLEED_SPEC: AilmentSpec = AilmentSpec {
    name: "Bleed",
    default_dmg_type: 0,
    scales_from: [true, false, false, false, false],
    percent: |misc| misc.bleed_percent_base,
    duration: |misc| misc.bleed_duration_base,
};

pub(super) const POISON_SPEC: AilmentSpec = AilmentSpec {
    name: "Poison",
    default_dmg_type: 4,
    scales_from: [true, false, false, false, true],
    percent: |misc| misc.poison_percent_base,
    duration: |misc| misc.poison_duration_base,
};

pub(super) const IGNITE_SPEC: AilmentSpec = AilmentSpec {
    name: "Ignite",
    default_dmg_type: 3,
    scales_from: [false, false, false, true, false],
    percent: |misc| misc.ignite_percent_base,
    duration: |misc| misc.ignite_duration_base,
};

#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct DamagingAilmentOut {
    pub chance: f64,
    pub chance_on_hit: f64,
    pub chance_on_crit: f64,
    pub chance_per_hit: f64,
    pub duration: f64,
    pub stacks_max: f64,
    pub stack_potential: f64,
    pub roll_average: f64,
    pub dps: f64,
    pub damage: f64,
    pub eff_mult: f64,
    pub magnitude_effect: f64,
    pub can_stack: bool,
    /// Damage before mitigation of one application (`<Ailment>UnmitigatedDamage`).
    pub unmitigated_damage: f64,
    pub ground_dps: f64,
    pub base_dps: f64,
    pub effect_mod: f64,
    pub rate_mod: f64,
    pub applied_stacks: f64,
    pub dot_cfg: EvalConfig,
    /// The values that the breakdowns show.
    pub parts: AilmentParts,
}

/// The values of a damaging ailment that its breakdowns show.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct AilmentParts {
    /// Minimum and maximum source damage of a hit, then of a critical hit.
    pub source: (f64, f64, f64, f64),
    /// Average number of ailments on the enemy.
    pub stacks: f64,
    /// Chance that a critical hit made one of the ailments on the enemy.
    pub ailment_crit: f64,
    /// More multiplier of `<Ailment>AsThoughDealing`.
    pub source_mult: f64,
    /// Base duration and duration modifier.
    pub duration: (f64, f64),
    /// Index of the damage type of the resistance that mitigates the ailment.
    pub damage_type: usize,
    /// Share of the damage per second.
    pub percent: f64,
    /// Share in percent of the damage per second that the ground of the ailment deals.
    pub ground_mult: f64,
}

#[derive(Clone, Copy)]
pub(super) struct AilmentEnv<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a dyn ModStore,
    pub enemy: &'a Enemy<'a>,
    pub enemy_threshold: f64,
    pub debuff_dur_mult: f64,
    pub is_hit: bool,
    pub ailment_mode_crit: bool,
    /// Hits per second of the skill before the hit chance (`globalOutput.HitSpeed` or `Speed`).
    pub hit_speed: f64,
    /// Number of summoned totems when the skill is a totem skill; each totem applies the ailment.
    pub summoned_totems: Option<f64>,
    /// `SkillData` of the skill.
    pub skill_data: &'a BTreeMap<String, f64>,
}

impl AilmentEnv<'_> {
    /// Duration of the skill, when it is also the duration of `ailment`.
    fn skill_duration(&self, ailment: &str) -> Option<f64> {
        let key = format!("{}DurationIsSkillDuration", ailment.to_lowercase());
        let applies = self.skill_data.get(&key).is_some_and(|value| *value != 0.0);
        let duration = self.skill_data.get("duration").copied();
        duration.filter(|_| applies)
    }
}

pub(super) fn mod_mult(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    ((1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)).max(0.0)
}

fn ailment_keyword(name: &str) -> KeywordFlags {
    match name {
        "Bleed" => KeywordFlags::BLEED,
        "Poison" => KeywordFlags::POISON,
        "Ignite" => KeywordFlags::IGNITE,
        _ => KeywordFlags::NONE,
    }
}

pub(super) fn dmg_dot_keyword(index: usize) -> KeywordFlags {
    match index {
        0 => KeywordFlags::PHYSICAL_DOT,
        1 => KeywordFlags::LIGHTNING_DOT,
        2 => KeywordFlags::COLD_DOT,
        3 => KeywordFlags::FIRE_DOT,
        4 => KeywordFlags::CHAOS_DOT,
        _ => KeywordFlags::NONE,
    }
}

pub(super) fn can_do_ailment(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    can_deal: [bool; 5],
    ailment: &str,
    index: usize,
    default_scales: [bool; 5],
) -> bool {
    if !can_deal[index] {
        return false;
    }
    let dmg_type = TYPES[index];
    if default_scales[index] {
        return !db.flag(
            &[
                &format!("{dmg_type}Cannot{ailment}"),
                &format!("Cannot{ailment}"),
            ],
            cfg,
        );
    }
    db.flag(
        &[&format!("{dmg_type}Can{ailment}"), &format!("Can{ailment}")],
        cfg,
    )
}

pub(super) fn flat_ailment_chances(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &str,
    is_hit: bool,
) -> (f64, f64) {
    if !is_hit || db.flag(&[&format!("Cannot{ailment}")], cfg) {
        return (0.0, 0.0);
    }
    let eval = |crit: bool| {
        let mut crit_cfg = cfg.clone();
        crit_cfg
            .conditions
            .insert("CriticalStrike".to_owned(), crit);
        let c_name = format!("{ailment}Chance");
        let e_name = format!("Self{ailment}Chance");
        let base = db.sum(ModType::Base, &[&c_name, "AilmentChance"], &crit_cfg)
            + env.enemy_db.sum(ModType::Base, &[&e_name], cfg);
        if let Some(ModValue::Number(ov)) = db.override_val(&[&c_name], &crit_cfg) {
            return ov.clamp(0.0, 100.0);
        }
        let inc = db.sum(ModType::Inc, &[&c_name, "AilmentChance"], &crit_cfg);
        let more = db.more(&[&c_name, "AilmentChance"], &crit_cfg);
        (base * (1.0 + inc / 100.0) * more).clamp(0.0, 100.0)
    };
    (eval(false), eval(true))
}

/// Numeric override of the stat `name`, if any.
pub(super) fn number_override(db: &dyn ModStore, name: &str, cfg: &EvalConfig) -> Option<f64> {
    match db.override_val(&[name], cfg) {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    }
}

/// More multiplier of the buildup of `ailment` from `kind` damage, and the hit damage override.
pub(super) fn buildup_more_and_hit_override(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &str,
    kind: &str,
) -> (f64, Option<f64>) {
    (
        db.more(&[&format!("{kind}{ailment}Buildup")], cfg),
        number_override(db, &format!("{ailment}{kind}HitDamage"), cfg),
    )
}

/// Minimum and maximum hit and crit damage that an ailment scales from, before enemy mitigation.
pub(super) fn ailment_source_damage(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    hits: &HitPass,
    ailment: &str,
    scales_from: [bool; 5],
) -> (f64, f64, f64, f64) {
    let no_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    let (mut hit_min, mut hit_max, mut crit_min, mut crit_max) = (0.0, 0.0, 0.0, 0.0);
    for (idx, kind) in TYPES.iter().enumerate() {
        if !can_do_ailment(db, cfg, hits.can_deal, ailment, idx, scales_from) {
            continue;
        }
        let (more, ov_hit) = buildup_more_and_hit_override(db, cfg, ailment, kind);
        hit_min += ov_hit.unwrap_or(hits.stored_hit_min[idx]) * more;
        hit_max += ov_hit.unwrap_or(hits.stored_hit_max[idx]) * more;
        if !no_crit {
            let ov_crit = number_override(db, &format!("{ailment}{kind}CritDamage"), cfg);
            crit_min += ov_crit.unwrap_or(hits.stored_crit_min[idx]) * more;
            crit_max += ov_crit.unwrap_or(hits.stored_crit_max[idx]) * more;
        }
    }
    (hit_min, hit_max, crit_min, crit_max)
}

pub(super) fn dot_cfg_for(cfg: &EvalConfig, ailment: &str, dmg_idx: usize) -> EvalConfig {
    let mut dot_cfg = cfg.clone();
    let melee_bit = if cfg.flags.contains(ModFlags::MELEE) {
        ModFlags::MELEE_HIT
    } else {
        ModFlags::NONE
    };
    let weap_1h = cfg.flags & ModFlags::POE2_WEAPON_1H;
    dot_cfg.flags = ModFlags::DOT
        | ModFlags::AILMENT
        | (cfg.flags & ModFlags::POE2_WEAPON_MASK)
        | melee_bit
        | weap_1h;
    dot_cfg.keyword_flags =
        KeywordFlags::from_bits(cfg.keyword_flags.bits() & !KeywordFlags::HIT.bits())
            | ailment_keyword(ailment)
            | KeywordFlags::AILMENT
            | dmg_dot_keyword(dmg_idx);
    dot_cfg.conditions.insert("CriticalStrike".to_owned(), true);
    dot_cfg
}

pub(super) fn enemy_dot_eff_mult(enemy: &Enemy<'_>, cfg: &EvalConfig, dmg_idx: usize) -> f64 {
    if !enemy.mitigates {
        return 1.0;
    }
    let (resist, inc, more) = enemy_dot_parts(enemy, cfg, dmg_idx);
    (1.0 - resist / 100.0) * ((1.0 + inc / 100.0) * more).max(0.0)
}

/// Resistance, increased damage taken, and more damage taken of the enemy from damage over time
/// of a type.
pub(in crate::calc) fn enemy_dot_parts(
    enemy: &Enemy<'_>,
    cfg: &EvalConfig,
    dmg_idx: usize,
) -> (f64, f64, f64) {
    let kind = TYPES[dmg_idx];
    let resist = if dmg_idx == 0 {
        enemy
            .db
            .sum(ModType::Base, &["PhysicalDamageReduction"], cfg)
            .clamp(0.0, enemy.physical_cap)
    } else {
        enemy.calc_resist(cfg, dmg_idx)
    };
    let mut names = vec![
        "DamageTaken".to_owned(),
        "DamageTakenOverTime".to_owned(),
        format!("{kind}DamageTaken"),
        format!("{kind}DamageTakenOverTime"),
    ];
    if is_elemental(dmg_idx) {
        names.push("ElementalDamageTaken".to_owned());
    }
    let strs: Vec<&str> = names.iter().map(String::as_str).collect();
    (
        resist,
        enemy.db.sum(ModType::Inc, &strs, cfg),
        enemy.db.more(&strs, cfg),
    )
}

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

/// Number of active stacks of an ailment. The configured number of stacks replaces it.
fn ailment_stacks(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    ailment: &str,
    chance_per_hit: f64,
    duration: f64,
) -> f64 {
    let mut stacks = (pass.hit_chance / 100.0) * (chance_per_hit / 100.0) * pass.dps_multiplier;
    let rate = ailment_hit_rate(pass, ctx.hit_speed);
    if rate > 0.0 {
        stacks *= duration * rate;
        if let Some(totems) = ctx.summoned_totems {
            stacks *= totems;
        }
    }
    let cfg_stacks = ctx.env.enemy_db.sum(
        ModType::Base,
        &[&format!("Multiplier:{ailment}Stacks")],
        &EvalConfig::default(),
    );
    if cfg_stacks > 0.0 {
        stacks = cfg_stacks;
    }
    stacks
}

/// Average source damage of one application of an ailment, unlike the damage that favours the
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

pub(super) fn calc_damaging_ailment(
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
    let dot_cfg = dot_cfg_for(cfg, spec.name, dmg_idx);
    let ailment = spec.name;
    let (can_stack, max_stacks) = ailment_max_stacks(ctx.db, cfg, ailment);
    let (rate_mod, duration, duration_parts) =
        ailment_rate_and_duration(ctx, cfg, &dot_cfg, spec, dmg_idx);

    let crit_frac = pass.crit_chance / 100.0;
    let chance_per_hit = on_hit * (1.0 - crit_frac) + chance_on_crit * crit_frac;
    let stacks = ailment_stacks(ctx, pass, ailment, chance_per_hit, duration);
    let stack_potential = stacks / max_stacks;
    let roll_avg = if stack_potential > 1.0 {
        (stacks - (max_stacks - 1.0) / 2.0) / (stacks + 1.0)
    } else {
        0.5
    };
    let ailment_crit = 100.0 * (1.0 - (1.0 - crit_frac).powf(stack_potential.max(1.0)));
    let source = ailment_source_damage(ctx.db, cfg, &pass.hits, ailment, spec.scales_from);
    let (hit_min, hit_max, crit_min, crit_max) = source;
    let c_hit = on_hit * (1.0 - ailment_crit / 100.0);
    let c_crit = chance_on_crit * (ailment_crit / 100.0);
    let denom = c_hit + c_crit;
    let source_mult = ctx.db.more(&[&format!("{ailment}AsThoughDealing")], cfg);
    let hit_avg = hit_min + (hit_max - hit_min) * roll_avg;
    let crit_avg = crit_min + (crit_max - crit_min) * roll_avg;
    // Without a chance, upstream's base value is NaN: it keeps the chance, duration, and stack
    // outputs, but not the damage (`CalcOffence.lua:5706`).
    let base_dmg = if denom > 0.0 {
        (hit_avg * c_hit + crit_avg * c_crit) / denom * source_mult
    } else {
        0.0
    };
    let mag_eff = mod_mult(ctx.db, &dot_cfg, &["AilmentMagnitude"]);
    let percent_base = (spec.percent)(&ctx.env.misc) * mag_eff;
    let base_val = base_dmg * percent_base;

    let eff_dmg_idx = taken_type(ctx.db, cfg, ailment, dmg_idx);
    let eff_mult = enemy_dot_eff_mult(ctx.enemy, &dot_cfg, eff_dmg_idx);
    let effect_mod = mod_mult(ctx.db, &dot_cfg, &["AilmentEffect"]);
    let dot_cap = ctx.env.misc.dot_dps_cap;
    let unit_dps = base_val * effect_mod * rate_mod * eff_mult;
    let applied_stacks = stacks.min(max_stacks);
    let dps = (unit_dps * applied_stacks).min(dot_cap);
    let ground_mult = ailment_ground_mult(ctx, cfg, ailment);
    let ground_dps = (unit_dps * ground_mult / 100.0).min(dot_cap);

    Some(DamagingAilmentOut {
        chance: denom,
        chance_on_hit: on_hit,
        chance_on_crit,
        chance_per_hit,
        duration,
        stacks_max: max_stacks,
        stack_potential,
        roll_average: roll_avg * 100.0,
        dps,
        damage: dps * duration,
        eff_mult,
        magnitude_effect: mag_eff,
        can_stack,
        unmitigated_damage: application_damage(source, (on_hit, chance_on_crit), pass.crit_chance)
            * source_mult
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
            source,
            stacks,
            ailment_crit,
            source_mult,
            duration: duration_parts,
            damage_type: eff_dmg_idx,
            percent: (spec.percent)(&ctx.env.misc),
            ground_mult,
        },
    })
}

pub(super) fn resolve_dmg_type(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    can_deal: [bool; 5],
    spec: &AilmentSpec,
) -> Option<usize> {
    if can_deal[spec.default_dmg_type] {
        return Some(spec.default_dmg_type);
    }
    (0..5).find(|&idx| db.flag(&[&format!("{}Can{}", TYPES[idx], spec.name)], cfg))
}
