//! Combined damage of hits and damage over time (`CombinedDPS`).

use pob_core::mod_db::{EvalConfig, ModStore};

use super::super::{cull, skill::MainSkill};
use super::{DOT_DPS_CAP, ground_dots};
use crate::calc::{
    modlib::{skill_data_flag, skill_data_num},
    output::Poe1CalcOutput,
};

/// Whether the skill displays average hit damage instead of DPS (`CalcOffence.lua:1259,2325`).
pub(in crate::calc::offence) fn show_average(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> bool {
    if out.stat("SkillTriggerRate") > 0.0
        || matches!(skill.skill.id.as_str(), "FrozenSweep" | "FrozenSweepAltX")
    {
        return false;
    }
    let has_cooldown = skill_data_num(db, cfg, "trapCooldown").is_some()
        || skill.level.and_then(|l| l.cooldown).is_some()
        || skill_data_num(db, cfg, "cooldown").is_some();
    if (skill.has_flag("trap") || skill.has_flag("mine")) && !has_cooldown {
        return false;
    }
    // The cooldown of a skill that the player uses gives its rate.
    let instant = skill.skill.cast_time == Some(0.0);
    let self_cast = !skill.is_ground_skill() && !skill.has_type("Triggered");
    if self_cast && !instant && out.stats.contains_key("Cooldown") {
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
pub(in crate::calc::offence) fn finalize_combined_dps(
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
    let ground: f64 = ground_dots(out).iter().sum();
    let total_dot_dps =
        (total_dot + total_poison_dps + ignite_dps + bleed_dps + ground + out.stat("DecayDPS"))
            .min(DOT_DPS_CAP);
    let cull = cull::multiplier(db, cfg, out, hit_speed);
    let base_dps = if show_avg {
        out.stat("AverageDamage")
    } else {
        total_dps
    };
    // The average damage of a skill does not include damage over time.
    let plain_dps = base_dps + impale_dps + if show_avg { 0.0 } else { total_dot_dps };
    if impale_dps > 0.0 {
        out.set("WithImpaleDPS", base_dps + impale_dps);
    }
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
    if out.stat("TotalDotInstance") > 0.0 {
        out.set("WithDotDPS", base_dps + total_dot);
    }
    out.set("TotalDotDPS", total_dot_dps);
    out.set("CombinedAvg", combined_avg);
    out.set("CullingDPS", plain_dps * (cull - 1.0));
    out.set("CombinedDPS", plain_dps * cull);
    cull
}
