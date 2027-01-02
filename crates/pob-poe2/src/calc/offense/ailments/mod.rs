//! `PoE` 2 damaging and non-damaging ailments (`CalcOffence.lua` upstream).

mod damaging;
pub(in crate::calc) mod non_damaging;
pub(super) mod record;
pub(super) mod threshold;

pub(super) use damaging::calc_damaging_ailment;

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2MiscConstants;

use crate::calc::damage::{Enemy, HitPass, TYPES, crit_cfg, is_elemental};
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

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
    pub unmitigated_dps: f64,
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
    /// The configured number of stacks that replaces [`Self::stacks`] (`configStacks`), or zero.
    pub config_stacks: f64,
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
    pub setup: &'a SkillSetup,
}

impl AilmentEnv<'_> {
    /// Duration of the skill, when it is also the duration of `ailment`.
    fn skill_duration(&self, ailment: &str) -> Option<f64> {
        let key = format!("{}DurationIsSkillDuration", ailment.to_lowercase());
        let applies = self.setup.data.get(&key).is_some_and(|value| *value != 0.0);
        let duration = self.setup.data.get("duration").copied();
        duration.filter(|_| applies)
    }
}

/// Poison effects that have independent stacking limits and Full DPS totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum PoisonKind {
    #[default]
    Regular,
    GasCloud,
    Necrotic,
}

pub(super) fn poison_kind(setup: &SkillSetup, ailment: &str) -> PoisonKind {
    if ailment != "Poison" {
        return PoisonKind::Regular;
    }
    if setup.skill_flags.contains("gasCloudPoison") {
        PoisonKind::GasCloud
    } else if setup.skill_flags.contains("necroticPoison") {
        PoisonKind::Necrotic
    } else {
        PoisonKind::Regular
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
    // Unbound expands the eligible hit damage types, subject to the same ailment restrictions.
    let unbound = matches!(ailment, "Shock" | "Ignite" | "Chill" | "Freeze")
        && db.flag(&["AllDamageContributesToElementalAilments"], cfg);
    if unbound || default_scales[index] {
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
        let crit_cfg = crit_cfg(cfg, crit);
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

/// Chance in percent that a hit inflicts ailments as a critical hit, of hits with `crit_chance`.
pub(in crate::calc) fn ailment_crit_chance(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
) -> f64 {
    if db.flag(&["AilmentsAreNeverFromCrit"], cfg) {
        0.0
    } else {
        crit_chance
    }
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
