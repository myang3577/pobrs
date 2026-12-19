//! Formula inputs for the selected skill and Full DPS.

use pob_core::BreakdownUnit::{Multiplier, Number, PerSecond, Percent};
use pob_core::breakdown::StatBreakdown;

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::offense::DamagingAilmentOut;
use crate::calc::output::CalcOutput;

pub(super) fn capture_output(b: &mut StatBreakdown, out: &CalcOutput) {
    if b.stat_key == "FullDPS" {
        b.add_full_dps_components(&out.full_dps_skills);
    }
}

pub(in crate::calc) fn capture_combined(
    b: &mut StatBreakdown,
    (base, dot, cull, reservation): (f64, f64, f64, f64),
    show_average: bool,
) {
    let (label, unit) = if show_average {
        ("Average damage", Number)
    } else {
        ("Hit DPS", PerSecond)
    };
    b.add_components(&[
        (label, base, unit),
        ("Damage over time", dot, PerSecond),
        ("Culling multiplier", cull, Multiplier),
        ("Enemy life reservation multiplier", reservation, Multiplier),
    ]);
}

pub(in crate::calc) fn capture_ailment(
    b: &mut StatBreakdown,
    db: &dyn ModStore,
    enemy_db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &DamagingAilmentOut,
    other_passes: Option<(f64, f64)>,
    cap: f64,
) {
    b.add_ailment_dps_components(
        (
            ailment.base_dps,
            ailment.effect_mod,
            ailment.rate_mod,
            ailment.eff_mult,
            ailment.applied_stacks,
        ),
        cap,
    );
    b.add_components(&[
        ("Duration in seconds", ailment.duration, Number),
        ("Maximum stacks", ailment.stacks_max, Number),
        ("Hit damage roll percentile", ailment.roll_average, Percent),
    ]);
    if let Some((share, dps)) = other_passes {
        b.add_components(&[
            ("Strongest pass weight", share, Multiplier),
            ("Other stacking pass DPS", dps, PerSecond),
        ]);
    }
    let name = b.stat_key.trim_end_matches("DPS").to_owned();
    b.add_entries(db, ModType::Base, &[&format!("{name}Chance")], cfg);
    b.add_scaling_entries(
        db,
        &[&format!("{name}Faster"), &format!("{name}Slower")],
        cfg,
    );
    b.add_entries(enemy_db, ModType::Inc, &[&format!("Self{name}Faster")], cfg);
    b.add_scaling_entries(db, &["AilmentMagnitude", "AilmentEffect"], &ailment.dot_cfg);
}
