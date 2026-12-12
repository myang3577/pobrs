//! Empowered and Ancestrally Boosted attacks (`CalcOffence.lua:3867-3952`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f};

use crate::calc::output::CalcOutput;

/// Uptimes of the warcries that empower attacks.
const WARCRY_RATIOS: [&str; 1] = ["InfernalCryUptimeRatio"];
/// Uptimes of the sources of Ancestral Boosts.
const BOOST_RATIOS: [&str; 4] = [
    "AncestralEmpowermentCombinedUptimeRatio",
    "AncestralEmpowermentUptimeRatio",
    "FistOfWarUptimeRatio",
    "AncestralCallUptimeRatio",
];

/// `breakdown.ExertedAttackUptimeRatio`, `BoostedAttackUptimeRatio`, and their hit effects.
/// `always_empowered` and `always_boosted` are the flags that set an uptime of 100%.
pub(in crate::calc) fn uptimes(
    b: &mut Breakdowns,
    out: &CalcOutput,
    (always_empowered, always_boosted): (bool, bool),
) {
    let combined: Vec<&str> = WARCRY_RATIOS.iter().chain(&BOOST_RATIOS).copied().collect();
    uptime(b, out, "ExertedAttack", &combined, always_empowered);
    uptime(b, out, "BoostedAttack", &BOOST_RATIOS, always_boosted);
    for (name, label) in [("ExertedAttack", "exerted"), ("BoostedAttack", "Boosted")] {
        let ratio = out.number(&format!("{name}UptimeRatio")).unwrap_or(0.0);
        let (Some(average), Some(effect)) = (
            out.number(&format!("{name}AvgDmg")),
            out.number(&format!("{name}HitEffect")),
        ) else {
            continue;
        };
        if ratio > 0.0 {
            b.set(
                format!("{name}HitEffect"),
                vec![
                    format!("({} ^8(average {label} damage)", f(average, 2)),
                    format!("x {}) ^8(uptime %)", f(ratio / 100.0, 2)),
                    format!("= {}", f(effect, 2)),
                ],
            );
        }
    }
}

fn uptime(b: &mut Breakdowns, out: &CalcOutput, name: &str, ratios: &[&str], always: bool) {
    let mut lines = vec!["Maximum of:".to_owned()];
    for ratio in ratios {
        let Some(value) = out.number(ratio) else {
            continue;
        };
        let (value, source) = if always {
            (100.0, "Override")
        } else {
            (
                value,
                ratio.rfind("Up").map_or("Override", |end| &ratio[..end]),
            )
        };
        lines.push(format!("{}% ^8({source} Uptime)", d(value)));
    }
    let total = out.number(&format!("{name}UptimeRatio")).unwrap_or(0.0);
    lines.push(format!("= {}%", d(total)));
    b.set(format!("{name}UptimeRatio"), lines);
}
