//! Leech of the main skill (`CalcOffence.lua:4192-4204`, `CalcBreakdown.lua` `leech`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne};

/// `data.misc.LeechRateBase`.
const LEECH_RATE_BASE: f64 = 0.02;

/// What `breakdown.leech` reads for one resource.
pub(in crate::calc) struct LeechSteps {
    pub instant: f64,
    pub instant_rate: f64,
    pub instances: f64,
    /// Size of the pool that the leech recovers.
    pub pool: f64,
    /// Modifier of the leech rate.
    pub rate_mod: f64,
    pub max: f64,
    pub duration: f64,
    pub instant_proportion: f64,
    pub hit_rate: f64,
}

/// `breakdown.leech` of `name` (`CalcBreakdown.lua:183-235`). `average` is the
/// `skillData.showAverage` of the main skill.
pub(in crate::calc) fn leech(b: &mut Breakdowns, name: &str, steps: &LeechSteps, average: bool) {
    let mut out = Vec::new();
    let shown = if average {
        steps.instant
    } else {
        steps.instant_rate
    };
    if shown > 0.0 {
        if ne(steps.instant_proportion, 1.0) {
            let whole =
                steps.duration * steps.pool * LEECH_RATE_BASE / (1.0 - steps.instant_proportion);
            out.push(format!(
                "Instant Leech: {} ^8({}% x {})",
                f(steps.instant, 1),
                d(steps.instant_proportion * 100.0),
                f(whole, 1)
            ));
        } else {
            out.push(format!("Instant Leech: {}", f(steps.instant, 1)));
        }
        if !average {
            out.push(format!(
                "Instant Leech per second: {} ^8({} x {})",
                f(steps.instant_rate, 1),
                f(steps.instant, 1),
                f(steps.hit_rate, 2)
            ));
        }
    }
    if steps.instances > 0.0 {
        gradual(&mut out, steps, average);
    }
    b.set(name, out);
}

fn gradual(out: &mut Vec<String>, steps: &LeechSteps, average: bool) {
    let rate = steps.pool * LEECH_RATE_BASE * steps.rate_mod;
    out.push(
        if average {
            "Total leeched per instance:"
        } else {
            "Rate per instance:"
        }
        .to_owned(),
    );
    out.push(format!(
        "{} ^8(size of leech destination pool)",
        d(steps.pool)
    ));
    out.push(format!(
        "x {} ^8(base leech rate is {}% per second)",
        f(LEECH_RATE_BASE, 2),
        d(100.0 * LEECH_RATE_BASE)
    ));
    if ne(steps.rate_mod, 1.0) {
        out.push(format!(
            "x {} ^8(leech rate modifier)",
            f(steps.rate_mod, 2)
        ));
    }
    if average {
        out.push(format!("x {}s ^8(instance duration)", f(steps.duration, 2)));
        out.push(format!("= {}", f(rate * steps.duration, 1)));
        return;
    }
    out.push(format!("= {} ^8per second", f(rate, 1)));
    out.push("Maximum leech rate against one target:".to_owned());
    out.push(f(rate, 1));
    out.push(format!("x {} ^8(average instances)", f(steps.instances, 2)));
    let total = rate * steps.instances;
    out.push(format!("= {} ^8per second", f(total, 1)));
    if total <= steps.max {
        out.push(format!("Time to reach max: {}s", f(steps.duration, 1)));
    }
    out.push(format!("Leech rate cap: {}", f(steps.max, 1)));
    if total > steps.max {
        out.push(format!(
            "Time to reach cap: {}s",
            f(steps.duration / total * steps.max, 1)
        ));
    }
}
