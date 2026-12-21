//! Combined damage of hits and damage over time (`CombinedDPS`).

use pob_core::mod_db::{EvalConfig, ModStore};

use super::super::{cull, skill::MainSkill, timing};
use super::ground_dots;
use crate::calc::{modlib::skill_data_flag, output::Poe1CalcOutput};

/// Whether the player uses the skill and waits for its cooldown (`CalcOffence.lua:2460`).
fn waits_for_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> bool {
    let self_cast = !skill.is_ground_skill() && !skill.has_type("Triggered");
    self_cast
        && skill.base_time(db, cfg) > 0.0
        && timing::triggers::triggered_speed(db, cfg).is_none()
        && out.stats.contains_key("Cooldown")
}

/// Whether the skill displays average hit damage instead of DPS (`CalcOffence.lua:1259,2325`).
pub(in crate::calc::offense) fn show_average(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> bool {
    average(skill, (db, cfg), out, true)
}

/// The `showAverage` skill flag. Upstream sets it before a trigger rate clears
/// `skillData.showAverage`, so a skill with a trigger rate keeps it (`CalcOffence.lua:362,2326`).
pub(in crate::calc::offense) fn show_average_flag(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> bool {
    average(skill, (db, cfg), out, false)
}

/// Whether the skill shows average hit damage. `by_trigger_rate`: a trigger rate clears it.
fn average(
    skill: &MainSkill<'_>,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    out: &Poe1CalcOutput,
    by_trigger_rate: bool,
) -> bool {
    if matches!(skill.skill.id.as_str(), "FrozenSweep" | "FrozenSweepAltX") {
        return false;
    }
    if timing::warcry::exertable(skill) && timing::warcry::max_hit(db) {
        return true;
    }
    let thrown = skill.has_flag("trap") || skill.has_flag("mine");
    if thrown && !timing::traps::has_cooldown(skill, db, cfg) {
        return false;
    }
    let has_trigger_rate = timing::triggers::trigger_rate(db, cfg).is_some();
    if (by_trigger_rate && has_trigger_rate) || waits_for_cooldown(skill, db, cfg, out) {
        return false;
    }
    skill_data_flag(db, cfg, "showAverage")
}

/// Sets `WithBleedDPS`, `WithIgniteDPS`, `WithPoisonDPS`, `TotalDot*`, `CombinedAvg`,
/// `CullingDPS`, and `CombinedDPS`.
#[expect(
    clippy::too_many_arguments,
    reason = "final offence aggregation passes the computed ailment DPS scalars cleanly"
)]
pub(in crate::calc::offense) fn finalize_combined_dps(
    dot_dps_cap: f64,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    total_dps: f64,
    bleed_dps: f64,
    total_poison_dps: f64,
    ignite_dps: f64,
    impale: Option<f64>,
    total_dot: f64,
    hit_speed: f64,
    show_avg: bool,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let ground: f64 = ground_dots(out).iter().sum();
    let total_dot_dps =
        (total_dot + total_poison_dps + ignite_dps + bleed_dps + ground + out.stat("DecayDPS"))
            .min(dot_dps_cap);
    let cull = cull::multiplier(db, cfg, out, hit_speed);
    let base_dps = if show_avg {
        out.stat("AverageDamage")
    } else {
        total_dps
    };
    // The average damage of a skill does not include damage over time.
    let impale_dps = impale.unwrap_or(0.0);
    let plain_dps = base_dps + impale_dps + if show_avg { 0.0 } else { total_dot_dps };
    if impale.is_some() {
        out.set("WithImpaleDPS", base_dps + impale_dps);
    }
    let poison_avg = out.stat("TotalPoisonAverageDamage");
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
    if out.stat("TotalDotInstance") > 0.0 {
        out.set("WithDotDPS", base_dps + total_dot);
    }
    out.set("TotalDotDPS", total_dot_dps);
    out.set("CombinedAvg", combined_avg);
    out.set("CullingDPS", plain_dps * (cull - 1.0));
    out.set("CombinedDPS", plain_dps * cull);
    cull
}
