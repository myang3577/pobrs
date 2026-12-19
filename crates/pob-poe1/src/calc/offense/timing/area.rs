//! Area of effect modifiers and primary, secondary, and tertiary radii
//! (`CalcOffence.lua:374-492`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill::MainSkill;
use super::super::skill_misc::weapon_range_for;
use pob_core::breakdown::AreaBreakpoints;

use crate::calc::breakdown::calcs::offense::area::{self as breakdown, MoltenRadius, RandomRadius};
use crate::calc::modlib::{modifier, round, skill_data_flag, skill_data_num, skill_data_text};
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
    margin_base_radii(base_radius, margin_pct)
        .map(|base| calc_radius(base, aoe_mod, radius_mod))
        .collect()
}

/// Each random base radius, with a base radius that deviates by up to `margin_pct`.
fn margin_base_radii(base_radius: f64, margin_pct: f64) -> impl Iterator<Item = f64> {
    let margin = margin_pct / 100.0;
    let limit = 1.0 + margin + 0.01;
    std::iter::successors(Some(1.0 - margin), |deviation| Some(deviation + 0.01))
        .take_while(move |deviation| *deviation <= limit)
        .map(move |deviation| (base_radius * deviation).floor())
}

/// Increased, more, reduced, and less area that change the radius by 0.1 meter
/// (`calcRadiusBreakpoints`). `None` for a radius of zero.
pub(super) fn radius_breakpoints(
    base: f64,
    (inc, more): (f64, f64),
    radius_mod: f64,
) -> Option<AreaBreakpoints> {
    let radius = |inc: f64, more: f64| calc_radius(base, area_mod(inc, more), radius_mod);
    let current = radius(inc, more);
    if current <= 0.0 {
        return None;
    }
    let find = |reached: &dyn Fn(f64) -> bool| {
        (1..=10_000)
            .map(f64::from)
            .find(|step| reached(*step))
            .unwrap_or(f64::INFINITY)
    };
    Some(AreaBreakpoints {
        inc: find(&|step| radius(inc + step / 100.0, more) > current),
        red: find(&|step| radius(inc - step / 100.0, more) < current),
        more: find(&|step| radius(inc, more * (1.0 + step / 100.0)) > current),
        less: find(&|step| radius(inc, more * (1.0 - step / 100.0)) < current),
    })
}

/// `breakdown.area` of a radius with its breakpoints.
fn radius_breakdown(
    (db, cfg): (&dyn ModStore, &EvalConfig),
    (name, label): (&str, &str),
    (base, mods, total): (f64, Option<(f64, f64, f64)>, f64),
    radius_mod: f64,
    out: &mut Poe1CalcOutput,
) {
    let Some(b) = out.skill_breakdown() else {
        return;
    };
    let label = skill_data_text(db, cfg, label);
    let area_mod = mods.map_or(1.0, |(_, _, area_mod)| area_mod);
    let breakpoints =
        mods.and_then(|(inc, more, _)| radius_breakpoints(base, (inc, more), radius_mod));
    breakdown::radius(
        b,
        name,
        label.as_deref(),
        (base, area_mod, total),
        (breakpoints, radius_mod),
    );
}

/// The random tertiary radii of a skill that has them (`AreaOfEffectRadiusTertiaryOccurrences`).
pub(in crate::calc::offense) fn tertiary_radii(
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
    let molten = skill_data_flag(db, cfg, "projectileSpeedAppliesToMSAreaOfEffect");
    let name = ("AreaOfEffectRadiusSecondary", "radiusSecondaryLabel");
    let mods = (!molten).then_some((inc, more, mod_sec));
    radius_breakdown(
        (db, cfg),
        name,
        (radius + extra, mods, final_radius),
        radius_mod,
        out,
    );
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
    let label = skill_data_text(db, cfg, "radiusTertiaryLabel");
    let final_radius = if skill_data_flag(db, cfg, "projectileSpeedAppliesToMSAreaOfEffect") {
        let inc_speed = 1.0 + db.sum(ModType::Inc, &["ProjectileSpeed"], cfg) / 100.0;
        let more_speed = db.more(&["ProjectileSpeed"], cfg);
        let speed_mod = round(round(inc_speed * more_speed * 1e10) / 1e10 * 100.0) / 100.0;
        out.set("SpeedModTertiary", speed_mod);
        let deadzone = skill_data_num(db, cfg, "radiusSecondary").unwrap_or(0.0);
        if let Some(b) = out.skill_breakdown() {
            let molten =
                molten_breakdown(base_radius, deadzone, (inc, more), (inc_speed, more_speed));
            breakdown::molten_tertiary(b, label.as_deref(), &molten);
        }
        molten_strike_tertiary_radius(base_radius, deadzone, mod_ter, speed_mod)
    } else if let Some(margin) = skill_data_num(db, cfg, "radiusTertiaryBaseMargin") {
        let radii = random_margin_radii(base_radius, margin, mod_ter, radius_mod);
        let average = radii.iter().sum::<f64>() / (margin * 2.0 + 1.0);
        if let Some(b) = out.skill_breakdown() {
            let random = random_breakdown(
                base_radius,
                margin,
                (inc, more, mod_ter),
                radius_mod,
                average,
            );
            breakdown::random_tertiary(b, label.as_deref(), &random);
        }
        average
    } else {
        let final_radius = calc_radius(base_radius, mod_ter, radius_mod);
        let name = ("AreaOfEffectRadiusTertiary", "radiusTertiaryLabel");
        let radii = (base_radius, Some((inc, more, mod_ter)), final_radius);
        radius_breakdown((db, cfg), name, radii, radius_mod, out);
        final_radius
    };
    out.set("AreaOfEffectRadiusTertiary", final_radius);
    out.set("AreaOfEffectRadiusTertiaryMetres", final_radius / 10.0);
}

/// Lua's `round(value, places)`.
fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10_f64.powi(places);
    (value * scale + 0.5).floor() / scale
}

/// The tertiary radius of Molten Strike as its breakdown calculates it, with its breakpoints.
fn molten_breakdown(
    base: f64,
    deadzone: f64,
    (inc, more): (f64, f64),
    (inc_speed, more_speed): (f64, f64),
) -> MoltenRadius {
    let calc = |extra: [f64; 4]| {
        let modifier = |inc: f64, more: f64, extra_inc: f64, extra_more: f64| {
            round_to(
                round_to(
                    (inc + extra_inc / 100.0) * more * (1.0 + extra_more / 100.0),
                    10,
                ),
                2,
            )
        };
        let area = modifier(inc, more, extra[0], extra[1]);
        let speed = modifier(inc_speed, more_speed, extra[2], extra[3]);
        let reach = (base * base * area - deadzone * deadzone * (area - 1.0)).sqrt();
        (((reach - deadzone) * speed + deadzone).floor(), area, speed)
    };
    let (radius, area_mod, speed_mod) = calc([0.0; 4]);
    let find = |sign: f64, index: usize| {
        let mut extra = [0.0; 4];
        for _ in 0..10_000 {
            extra[index] += sign;
            let (next, _, _) = calc(extra);
            if next.partial_cmp(&radius) != Some(std::cmp::Ordering::Equal) || next == 0.0 {
                break;
            }
        }
        extra[index] * sign
    };
    let breakpoints = (radius > 0.0).then(|| {
        [
            find(1.0, 0),
            find(1.0, 1),
            find(1.0, 2),
            find(1.0, 3),
            find(-1.0, 0),
            find(-1.0, 1),
            find(-1.0, 2),
            find(-1.0, 3),
        ]
    });
    MoltenRadius {
        deadzone,
        base,
        area_mod,
        speed_mod,
        radius,
        breakpoints,
    }
}

/// The random tertiary radii with their shares and the closest breakpoints.
fn random_breakdown(
    base: f64,
    margin: f64,
    (inc, more, area_mod): (f64, f64, f64),
    radius_mod: f64,
    average: f64,
) -> RandomRadius {
    let width = margin * 2.0 + 1.0;
    let mut bases: Vec<(f64, f64)> = Vec::new();
    for radius in margin_base_radii(base, margin) {
        match bases
            .iter_mut()
            .find(|(known, _)| known.total_cmp(&radius).is_eq())
        {
            Some((_, count)) => *count += 1.0,
            None => bases.push((radius, 1.0)),
        }
    }
    bases.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut breakpoints = [f64::INFINITY; 4];
    let radii = bases
        .iter()
        .map(|&(radius, count)| {
            if let Some(points) = radius_breakpoints(radius, (inc, more), radius_mod) {
                let found = [points.inc, points.more, points.red, points.less];
                for (closest, point) in breakpoints.iter_mut().zip(found) {
                    *closest = closest.min(point);
                }
            }
            let total = calc_radius(radius, area_mod, radius_mod);
            (radius, count / width * 100.0, total)
        })
        .collect();
    RandomRadius {
        area_mod,
        radius_mod,
        radii,
        breakpoints,
        average,
    }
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
pub(in crate::calc::offense) fn calculate(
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
        let name = ("AreaOfEffectRadius", "radiusLabel");
        let radii = (total_base, Some((inc, more, aoe_mod)), final_radius);
        radius_breakdown((db, cfg), name, radii, radius_mod, out);
        calc_secondary(db, cfg, extra, radius_mod, out);
        calc_tertiary(db, cfg, extra, radius_mod, out);
    }
    if let Some(b) = out.skill_breakdown() {
        let mods = (
            db.sum(ModType::Inc, &["AreaOfEffect"], cfg),
            db.more(&["AreaOfEffect"], cfg),
        );
        breakdown::area_mod(b, mods, aoe_mod);
    }
}
