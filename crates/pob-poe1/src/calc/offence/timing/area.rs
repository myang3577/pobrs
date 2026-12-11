//! Area of effect modifiers and primary, secondary, and tertiary radii
//! (`CalcOffence.lua:374-492`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill::MainSkill;
use super::super::skill_misc::weapon_range_for;
use crate::calc::modlib::{modifier, round, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// `calcAreaMod`: the area modifier in whole percent steps.
pub(super) fn area_mod(inc: f64, more: f64) -> f64 {
    let base = (inc * 100.0).round();
    let finished = (more.max(0.0) * 100.0).round();
    let percent = base * finished / 100.0;
    let percent = if percent >= 0.0 {
        percent.floor()
    } else {
        percent.ceil()
    };
    percent.max(0.0) / 100.0
}

pub(super) fn calc_radius(base_radius: f64, aoe_mod: f64, radius_mod: f64) -> f64 {
    let radius_pct = ((100.0 * aoe_mod.sqrt()).floor() * radius_mod).floor();
    (base_radius * radius_pct / 100.0).floor()
}

fn molten_strike_tertiary_radius(
    base_radius: f64,
    deadzone_radius: f64,
    aoe_mod: f64,
    speed_mod: f64,
) -> f64 {
    let max_dist_no_speed = (base_radius * base_radius * aoe_mod
        - deadzone_radius * deadzone_radius * (aoe_mod - 1.0))
        .max(0.0)
        .sqrt();
    ((max_dist_no_speed - deadzone_radius) * speed_mod + deadzone_radius).floor()
}

/// Radius of each random tertiary area, with a base radius that deviates by up to `margin_pct`.
fn random_margin_radii(
    base_radius: f64,
    margin_pct: f64,
    aoe_mod: f64,
    radius_mod: f64,
) -> Vec<f64> {
    let margin = margin_pct / 100.0;
    let limit = 1.0 + margin + 0.01;
    std::iter::successors(Some(1.0 - margin), |deviation| Some(deviation + 0.01))
        .take_while(|deviation| *deviation <= limit)
        .map(|deviation| calc_radius((base_radius * deviation).floor(), aoe_mod, radius_mod))
        .collect()
}

/// The random tertiary radii of a skill that has them (`AreaOfEffectRadiusTertiaryOccurrences`).
pub(in crate::calc::offence) fn tertiary_radii(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> Vec<f64> {
    let data = |key: &str| skill_data_num(db, cfg, key).unwrap_or(0.0);
    random_margin_radii(
        data("radiusTertiary") + data("radiusExtra"),
        data("radiusTertiaryBaseMargin"),
        out.stat("AreaOfEffectModTertiary"),
        modifier(db, cfg, &["AreaOfEffectRadius"]),
    )
}

fn calc_secondary(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    extra: f64,
    radius_mod: f64,
    out: &mut Poe1CalcOutput,
) {
    let Some(radius) = skill_data_num(db, cfg, "radiusSecondary") else {
        return;
    };
    let inc = 1.0
        + db.sum(
            ModType::Inc,
            &["AreaOfEffect", "AreaOfEffectSecondary"],
            cfg,
        ) / 100.0;
    let more = db.more(&["AreaOfEffect", "AreaOfEffectSecondary"], cfg);
    let mod_sec = area_mod(inc, more);
    out.set("AreaOfEffectModSecondary", mod_sec);
    let final_radius = calc_radius(radius + extra, mod_sec, radius_mod);
    out.set("AreaOfEffectRadiusSecondary", final_radius);
    out.set("AreaOfEffectRadiusSecondaryMetres", final_radius / 10.0);
}

fn calc_tertiary(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    extra: f64,
    radius_mod: f64,
    out: &mut Poe1CalcOutput,
) {
    let Some(radius) = skill_data_num(db, cfg, "radiusTertiary") else {
        return;
    };
    let inc = 1.0 + db.sum(ModType::Inc, &["AreaOfEffect", "AreaOfEffectTertiary"], cfg) / 100.0;
    let more = db.more(&["AreaOfEffect", "AreaOfEffectTertiary"], cfg);
    let mod_ter = area_mod(inc, more);
    out.set("AreaOfEffectModTertiary", mod_ter);
    let base_radius = radius + extra;
    let final_radius = if skill_data_flag(db, cfg, "projectileSpeedAppliesToMSAreaOfEffect") {
        let inc_speed = 1.0 + db.sum(ModType::Inc, &["ProjectileSpeed"], cfg) / 100.0;
        let more_speed = db.more(&["ProjectileSpeed"], cfg);
        let speed_mod = round(round(inc_speed * more_speed * 1e10) / 1e10 * 100.0) / 100.0;
        out.set("SpeedModTertiary", speed_mod);
        let deadzone = skill_data_num(db, cfg, "radiusSecondary").unwrap_or(0.0);
        molten_strike_tertiary_radius(base_radius, deadzone, mod_ter, speed_mod)
    } else if let Some(margin) = skill_data_num(db, cfg, "radiusTertiaryBaseMargin") {
        let radii = random_margin_radii(base_radius, margin, mod_ter, radius_mod);
        radii.iter().sum::<f64>() / (margin * 2.0 + 1.0)
    } else {
        calc_radius(base_radius, mod_ter, radius_mod)
    };
    out.set("AreaOfEffectRadiusTertiary", final_radius);
    out.set("AreaOfEffectRadiusTertiaryMetres", final_radius / 10.0);
}

/// Radius of a skill that hits with the range of the weapons.
fn weapon_radius(env: &Env<'_>, skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let main = weapon_range_for(skill, db, cfg);
    let off = skill
        .off_hand_pass(env)
        .map_or(0.0, |off| weapon_range_for(&off, db, &off.config()));
    main.max(off) + 2.0
}

/// Computes primary, secondary, and tertiary `AoE` modifiers and radii (`CalcOffence.lua:374-481`).
pub(in crate::calc::offence) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let radius_base = if skill_data_flag(db, cfg, "radiusIsWeaponRange") {
        Some(weapon_radius(env, skill, db, cfg))
    } else {
        skill_data_num(db, cfg, "radius")
    };
    // Aura mines need the area modifier for their aura radius (`CalcOffence.lua:1191`).
    let aura_mine = skill.has_flag("mine") && skill.has_type("Aura");
    if !(skill.has_flag("area") || radius_base.is_some() || aura_mine) {
        return;
    }
    let inc = 1.0 + db.sum(ModType::Inc, &["AreaOfEffect", "AreaOfEffectPrimary"], cfg) / 100.0;
    let more = db.more(&["AreaOfEffect", "AreaOfEffectPrimary"], cfg);
    let aoe_mod = area_mod(inc, more);
    out.set("AreaOfEffectMod", aoe_mod);
    if let Some(radius) = radius_base {
        let extra = skill_data_num(db, cfg, "radiusExtra").unwrap_or(0.0);
        let total_base = radius + extra + db.sum(ModType::Base, &["AreaOfEffect"], cfg);
        let radius_mod = modifier(db, cfg, &["AreaOfEffectRadius"]);
        let final_radius = calc_radius(total_base, aoe_mod, radius_mod);
        out.set("AreaOfEffectRadius", final_radius);
        out.set("AreaOfEffectRadiusMetres", final_radius / 10.0);
        calc_secondary(db, cfg, extra, radius_mod, out);
        calc_tertiary(db, cfg, extra, radius_mod, out);
    }
}
