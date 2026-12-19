//! Area of effect radius and melee weapon range outputs.

use pob_core::breakdown::CalcBreakdown;
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::super::hit::hit_damage::damage_store;
use super::{ExtraOffenseInput, mod_mult_full};
use crate::calc::breakdown::calcs;
use crate::calc::breakdown::calcs::offense::skill_types::Area;
use crate::calc::output::CalcOutput;

/// `calcAreaMod` of the primary, secondary, or tertiary area (`CalcOffence.lua:566`, `590`).
fn calc_area_mod(db: &ModDB<'_>, cfg: &EvalConfig, kind: &str) -> f64 {
    let names = ["AreaOfEffect", kind];
    let inc = 1.0 + db.sum(ModType::Inc, &names, cfg) / 100.0;
    let more = db.more(&names, cfg).max(0.0);
    let base_pct = (inc * 100.0).round();
    let final_pct = (more * 100.0).round();
    let prod = base_pct * final_pct / 100.0;
    let pct = if prod >= 0.0 {
        prod.floor()
    } else {
        prod.ceil()
    };
    pct.max(0.0) / 100.0
}

fn calc_radius(base_radius: f64, area_mod: f64, radius_mod: f64) -> f64 {
    let pct = ((100.0 * area_mod.sqrt()).floor() * radius_mod).floor();
    (base_radius * pct / 100.0).floor()
}

fn melee_hand_range(inp: &ExtraOffenseInput<'_>, cfg: &EvalConfig, offhand: bool) -> f64 {
    let weapon = if offhand {
        inp.env.gear.offhand.as_ref()
    } else {
        inp.env.gear.weapon.as_ref()
    };
    if let Some(w) = weapon {
        w.range
            + inp.db.sum(ModType::Base, &["MeleeWeaponRange"], cfg)
            + 10.0 * inp.db.sum(ModType::Base, &["MeleeWeaponRangeMetre"], cfg)
    } else {
        6.0 + inp.db.sum(ModType::Base, &["UnarmedRange"], cfg)
            + 10.0 * inp.db.sum(ModType::Base, &["UnarmedRangeMetre"], cfg)
    }
}

fn melee_weapon_range(inp: &ExtraOffenseInput<'_>) -> f64 {
    let mut range = 100.0_f64;
    if !inp.passes.is_empty() {
        range = range.min(melee_hand_range(inp, &inp.passes[0].cfg, false));
    }
    if inp.passes.len() == 2 {
        range = range.min(melee_hand_range(inp, &inp.passes[1].cfg, true));
    }
    range
}

/// `WeaponRange`, which the breakdown shows as an area (`CalcOffence.lua:1675-1681`).
fn record_weapon_range(range: f64, out: &mut CalcOutput) {
    out.set("WeaponRange", range);
    out.set("WeaponRangeMetre", range / 10.0);
    if let Some(b) = out.breakdown() {
        let radius = CalcBreakdown {
            radius: Some(range),
            ..CalcBreakdown::default()
        };
        b.set_breakdown("WeaponRange", radius);
    }
}

pub(super) fn record_weapon_range_and_area(inp: &ExtraOffenseInput<'_>, out: &mut CalcOutput) {
    // Ancestral Boosts change the area of attacks.
    let exerted = &inp.passes[0].exerted;
    let db = damage_store(inp.db, exerted, None);
    let inp = &ExtraOffenseInput { db: &db, ..*inp };
    let cfg = &inp.passes[0].cfg;
    let is_melee = inp.setup.skill_flags.contains("melee");
    if is_melee && inp.setup.types.contains("MeleeSingleTarget") {
        record_weapon_range(melee_weapon_range(inp) + 2.0, out);
        out.set(
            "StrikeTargets",
            1.0 + inp.db.sum(ModType::Base, &["AdditionalStrikeTarget"], cfg),
        );
    }

    let use_weapon_range = inp
        .setup
        .data
        .get("radiusIsWeaponRange")
        .is_some_and(|v| *v != 0.0);
    let base_radius = if use_weapon_range {
        let mut r = 0.0_f64;
        if inp.env.gear.weapon.is_some() || inp.is_attack {
            r = r.max(melee_hand_range(inp, cfg, false));
        }
        if inp.passes.len() == 2 {
            r = r.max(melee_hand_range(inp, &inp.passes[1].cfg, true));
        }
        Some(r + 2.0)
    } else {
        inp.setup.data.get("radius").copied()
    };

    let has_area = inp.setup.skill_flags.contains("area")
        || base_radius.is_some()
        || exerted.is_boosted()
        || (inp.setup.skill_flags.contains("mine") && inp.setup.types.contains("Aura"));
    if !has_area {
        return;
    }

    let area_mod = calc_area_mod(inp.db, cfg, "AreaOfEffectPrimary");
    out.set("AreaOfEffectMod", area_mod);
    if let Some(radius) = base_radius {
        let extra = inp.setup.data.get("radiusExtra").copied().unwrap_or(0.0);
        let full_base = radius + extra + inp.db.sum(ModType::Base, &["AreaOfEffect"], cfg);
        let radius_mod = mod_mult_full(inp.db, cfg, &["AreaOfEffectRadius"]);
        let final_radius = calc_radius(full_base, area_mod, radius_mod);
        out.set("AreaOfEffectRadius", final_radius);
        out.set("AreaOfEffectRadiusMetres", final_radius / 10.0);
        for kind in ["Secondary", "Tertiary"] {
            record_other_area(inp, kind, (extra, radius_mod), out);
        }
    }
    record_area_breakdowns(inp, base_radius, out);
}

/// The breakdowns of the areas of the skill.
fn record_area_breakdowns(
    inp: &ExtraOffenseInput<'_>,
    base_radius: Option<f64>,
    out: &mut CalcOutput,
) {
    let Some(mut b) = out.breakdowns.take() else {
        return;
    };
    let cfg = &inp.passes[0].cfg;
    let extra = inp.setup.data.get("radiusExtra").copied().unwrap_or(0.0);
    let full_base =
        base_radius.unwrap_or(0.0) + extra + inp.db.sum(ModType::Base, &["AreaOfEffect"], cfg);
    let speed_scaled = inp
        .setup
        .data
        .contains_key("projectileSpeedAppliesToMSAreaOfEffect");
    let areas = ["Primary", "Secondary", "Tertiary"].map(|kind| {
        let suffix = if kind == "Primary" { "" } else { kind };
        let other = inp.setup.data.get(&format!("radius{kind}"));
        Area {
            names: ["AreaOfEffect".to_owned(), format!("AreaOfEffect{kind}")],
            base_radius: if kind == "Primary" {
                full_base
            } else {
                other.copied().unwrap_or(0.0) + extra
            },
            output: format!("AreaOfEffectRadius{suffix}"),
            mod_output: format!("AreaOfEffectMod{suffix}"),
            breakpoints: kind == "Primary" || !speed_scaled,
        }
    });
    let radius_mod = mod_mult_full(inp.db, cfg, &["AreaOfEffectRadius"]);
    calcs::offense::skill_types::areas(&mut b, (inp.db, cfg), &areas, radius_mod, out);
    out.breakdowns = Some(b);
}

/// Writes the secondary or the tertiary area of a skill that has one.
fn record_other_area(
    inp: &ExtraOffenseInput<'_>,
    kind: &str,
    (extra_radius, radius_mod): (f64, f64),
    out: &mut CalcOutput,
) {
    let Some(base) = inp.setup.data.get(&format!("radius{kind}")) else {
        return;
    };
    let names = format!("AreaOfEffect{kind}");
    let area_mod = calc_area_mod(inp.db, &inp.passes[0].cfg, &names);
    let radius = calc_radius(base + extra_radius, area_mod, radius_mod);
    out.set(&format!("AreaOfEffectMod{kind}"), area_mod);
    out.set(&format!("AreaOfEffectRadius{kind}"), radius);
    out.set(&format!("AreaOfEffectRadius{kind}Metres"), radius / 10.0);
}
