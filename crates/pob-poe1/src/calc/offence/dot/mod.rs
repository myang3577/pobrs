//! Shared `DoT` multipliers, `Impale`, and skill-based `TotalDot` (`CalcOffence.lua`).

mod ignite;

pub(super) use self::ignite::calc_ignite;

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType};

use super::{mitigation, skill::MainSkill};
use crate::calc::{
    modlib::skill_data_flag, output::Poe1CalcOutput, setup::Env, weapon::is_elemental,
};

const DOT_IS_AREA_SKILLS: &[&str] = &[
    "AzmeriZombieCausticGroundWhenHit",
    "CausticArrow",
    "ColdSnap",
    "CreepingFrost",
    "CreepingFrostAltX",
    "DeathAura",
    "Desecrate",
    "FireTrap",
    "FlameDash",
    "FlameDashAltY",
    "FlameWall",
    "FrostBladesAltX",
    "GuardianSentinelFireAura",
    "InfernalLegion",
    "ReplicaSiegebreakerBurningGround",
    "RighteousFire",
    "RighteousFireAltX",
    "SandstormChaosElementalSummoned",
    "SandstormChaosElementalSummonedEmpowered",
    "SiegebreakerCausticGround",
    "ToxicRain",
    "ToxicRainAltY",
    "VaalCausticArrow",
    "VaalColdSnap",
    "VaalFirestorm",
    "VaalReap",
    "VaalRighteousFire",
    "VolatileAnomaly",
    "Vortex",
    "VortexAltX",
];

const IMPALE_STORED_BASE: f64 = 0.1;
pub(in crate::calc) const DOT_DPS_CAP: f64 = 35_791_394.0;
const PDR_CAP: f64 = 75.0;

pub(super) fn dot_effective_mult(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> f64 {
    dot_effective_mult_with_taken_cfg(env, cfg, cfg, kind)
}

fn dot_effective_mult_with_taken_cfg(
    env: &Env<'_>,
    resist_cfg: &EvalConfig,
    taken_cfg: &EvalConfig,
    kind: &str,
) -> f64 {
    let taken = mitigation::dot_damage_taken(env, taken_cfg, kind);
    if kind == "Physical" {
        let cap = env
            .constants
            .and_then(|c| c.misc_const("EnemyPhysicalDamageReductionCap"))
            .unwrap_or(PDR_CAP);
        let pdr = env
            .enemy_db
            .sum(
                ModType::Base,
                &["PhysicalDamageReduction"],
                &EvalConfig::default(),
            )
            .clamp(0.0, cap);
        return (1.0 - pdr / 100.0) * env.enemy.damage_taken_mult * taken;
    }
    let resist = mitigation::enemy_resistance(env, resist_cfg, kind);
    (1.0 - resist / 100.0) * env.enemy.damage_taken_mult * taken
}

pub(super) fn dot_multiplier(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    specific: &str,
    force_non_crit: bool,
) -> f64 {
    let mut cfg = dot_cfg.clone();
    if force_non_crit {
        cfg.conditions.insert("CriticalStrike".to_owned(), false);
    }
    let val = db
        .override_val(&["DotMultiplier"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| db.sum(ModType::Base, &["DotMultiplier", specific], &cfg));
    1.0 + val / 100.0
}

#[derive(Clone, Copy)]
pub(super) struct ImpaleInput {
    pub(super) speed: f64,
    pub(super) hit_chance: f64,
    pub(super) crit_chance: f64,
    pub(super) stored_hit_avg: f64,
    pub(super) on_hit: f64,
    pub(super) on_crit: f64,
}

pub(super) fn calc_impale(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    input: ImpaleInput,
    out: &mut Poe1CalcOutput,
) -> f64 {
    if input.stored_hit_avg <= 0.0 || (input.on_hit + input.on_crit) <= 0.0 {
        return 0.0;
    }
    let cc = input.crit_chance / 100.0;
    let impale_prob = (input.on_hit / 100.0 * (1.0 - cc) + input.on_crit / 100.0 * cc).min(1.0);
    let max_stacks = db.sum(ModType::Base, &["ImpaleStacksMax"], cfg)
        * (1.0 + db.sum(ModType::Base, &["ImpaleAdditionalDurationChance"], cfg) / 100.0);
    // The buff pass sets the default and the cap on the enemy (`normalize_impale_stacks`).
    let stacks = env
        .enemy_db
        .sum(ModType::Base, &["Multiplier:ImpaleStacks"], cfg)
        .min(max_stacks);
    let bleed_bonus = db.sum(ModType::Inc, &["ImpaleEffectOnBleed"], cfg)
        * (db.sum(ModType::Base, &["BleedChance"], cfg) / 100.0).min(1.0);
    let eff_inc = 1.0 + (db.sum(ModType::Inc, &["ImpaleEffect"], cfg) + bleed_bonus) / 100.0;
    let eff_more = (db.more(&["ImpaleEffect"], cfg) * 100.0).round() / 100.0;
    let stored_dmg = IMPALE_STORED_BASE * eff_inc * eff_more;
    let hit_mod = stored_dmg * stacks;
    let cap = env
        .constants
        .and_then(|c| c.misc_const("EnemyPhysicalDamageReductionCap"))
        .unwrap_or(PDR_CAP);
    let resist = if db.flag(&["IgnoreEnemyImpalePhysicalDamageReduction"], cfg) {
        0.0
    } else {
        let armour_dr =
            mitigation::armour_reduction(env.enemy.armour.max(0.0), hit_mod * input.stored_hit_avg);
        (env.enemy_db.sum(
            ModType::Base,
            &["PhysicalDamageReduction"],
            &EvalConfig::default(),
        ) + db.sum(ModType::Base, &["EnemyImpalePhysicalDamageReduction"], cfg)
            + armour_dr)
            .clamp(0.0, cap)
    };
    let taken = mitigation::impale_damage_taken(env);
    let impale_mult = 1.0 + hit_mod * (1.0 - resist / 100.0) * impale_prob * taken;
    let dps = input.stored_hit_avg * (impale_mult - 1.0) * input.hit_chance / 100.0 * input.speed;
    out.set("ImpaleStacksMax", max_stacks);
    out.set("ImpaleStacks", stacks);
    out.set("ImpaleStoredDamage", stored_dmg * 100.0);
    out.set("ImpaleModifier", impale_mult);
    out.set("ImpaleDPS", dps);
    out.set("WithImpaleDPS", out.stat("TotalDPS") + dps);
    dps
}

fn skill_dot_flags(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> ModFlags {
    let mut bits = (cfg.flags | ModFlags::DOT).bits();
    let dot_is_hit = skill_data_flag(db, cfg, "dotIsHit");
    let dot_is_area = skill_data_flag(db, cfg, "dotIsArea")
        || DOT_IS_AREA_SKILLS.contains(&skill.skill.id.as_str());
    let dot_is_spell = skill_data_flag(db, cfg, "dotIsSpell");
    if dot_is_spell {
        bits |= ModFlags::SPELL.bits();
    }
    for (flag, allowed) in [
        (ModFlags::AREA, dot_is_area),
        (
            ModFlags::PROJECTILE,
            skill_data_flag(db, cfg, "dotIsProjectile"),
        ),
        (ModFlags::SPELL, dot_is_spell),
        (ModFlags::ATTACK, skill_data_flag(db, cfg, "dotIsAttack")),
        (ModFlags::HIT, dot_is_hit),
        (ModFlags::MELEE_HIT, dot_is_hit),
    ] {
        if !allowed {
            bits &= !flag.bits();
        }
    }
    ModFlags::from_bits(bits)
}

pub(super) fn calc_skill_dot(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let stats = skill.stats(env);
    let base_kw = KeywordFlags::from_bits(cfg.keyword_flags.bits() & !KeywordFlags::HIT.bits());
    let mut dot_cfg = cfg.clone();
    dot_cfg.flags = skill_dot_flags(skill, db, cfg);
    let mut taken_cfg = dot_cfg.clone();
    taken_cfg.flags = ModFlags::from_bits(taken_cfg.flags.bits() & !ModFlags::SPELL.bits());
    taken_cfg.keyword_flags = base_kw;
    let mut total = 0.0;
    for (kind, stat_key, kw_dot, multi_name) in [
        (
            "Physical",
            "base_physical_damage_to_deal_per_minute",
            KeywordFlags::PHYSICAL_DOT,
            "PhysicalDotMultiplier",
        ),
        (
            "Lightning",
            "base_lightning_damage_to_deal_per_minute",
            KeywordFlags::LIGHTNING_DOT,
            "LightningDotMultiplier",
        ),
        (
            "Cold",
            "base_cold_damage_to_deal_per_minute",
            KeywordFlags::COLD_DOT,
            "ColdDotMultiplier",
        ),
        (
            "Fire",
            "base_fire_damage_to_deal_per_minute",
            KeywordFlags::FIRE_DOT,
            "FireDotMultiplier",
        ),
        (
            "Chaos",
            "base_chaos_damage_to_deal_per_minute",
            KeywordFlags::CHAOS_DOT,
            "ChaosDotMultiplier",
        ),
    ] {
        if db.flag(&[&format!("DealNo{kind}"), "DealNoDamage"], cfg) {
            continue;
        }
        let base_dps = stats.get(stat_key).copied().unwrap_or(0.0) / 60.0;
        if base_dps <= 0.0 {
            continue;
        }
        dot_cfg.keyword_flags = base_kw | kw_dot;
        let kind_name = format!("{kind}Damage");
        let dmg_names: &[&str] = if is_elemental(kind) {
            &["Damage", &kind_name, "ElementalDamage"]
        } else {
            &["Damage", &kind_name]
        };
        let inc = 1.0 + db.sum(ModType::Inc, dmg_names, &dot_cfg) / 100.0;
        let more = db.more(dmg_names, &dot_cfg);
        let dot_multi = dot_multiplier(db, &dot_cfg, multi_name, true);
        let effective = dot_effective_mult_with_taken_cfg(env, &dot_cfg, &taken_cfg, kind);
        out.set(&format!("{kind}DotEffMult"), effective);
        let kind_total = base_dps * inc * more * dot_multi * effective;
        out.set(&format!("{kind}Dot"), kind_total);
        total += kind_total;
    }
    total.min(DOT_DPS_CAP)
}

/// Sets `WithBleedDPS`, `WithIgniteDPS`, `WithPoisonDPS`, `TotalDot*`, `CombinedAvg`,
/// `CullingDPS`, and `CombinedDPS`.
#[expect(
    clippy::too_many_arguments,
    reason = "final offence aggregation passes the computed ailment DPS scalars cleanly"
)]
pub(super) fn finalize_combined_dps(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    total_dps: f64,
    bleed_dps: f64,
    total_poison_dps: f64,
    ignite_dps: f64,
    impale_dps: f64,
    total_dot: f64,
    hit_speed: f64,
    show_avg: bool,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let total_dot_dps =
        (total_dot + total_poison_dps + ignite_dps + bleed_dps + out.stat("BurningGroundDPS"))
            .min(DOT_DPS_CAP);
    let cull = super::cull::multiplier(db, cfg, out, hit_speed);
    let plain_dps = total_dps + impale_dps + total_dot_dps;
    let base_dps = if show_avg {
        out.stat("AverageDamage")
    } else {
        total_dps
    };
    let poison_avg = out.stat("PoisonDamage") * out.stat("PoisonStacks").max(1.0);
    let mut combined_avg = base_dps;
    if show_avg {
        combined_avg +=
            poison_avg + out.stat("IgniteDamage") + out.stat("BleedDamage") + impale_dps;
    }

    for (key, avg_val, dps_val) in [
        ("WithBleedDPS", out.stat("BleedDamage"), bleed_dps),
        ("WithIgniteDPS", out.stat("IgniteDamage"), ignite_dps),
        ("WithPoisonDPS", poison_avg, total_poison_dps),
    ] {
        out.set(key, base_dps + if show_avg { avg_val } else { dps_val });
    }
    out.set("TotalDot", total_dot);
    if total_dot > 0.0 {
        out.set("WithDotDPS", base_dps + total_dot);
    }
    out.set("TotalDotDPS", total_dot_dps);
    out.set("CombinedAvg", combined_avg);
    out.set("TotalDotInstance", total_dot);
    out.set("TotalDotCalcSection", total_dot);
    out.set("CullingDPS", plain_dps * (cull - 1.0));
    out.set("CombinedDPS", plain_dps * cull);
    cull
}
