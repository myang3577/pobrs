//! Attacks that warcries empower, and Empowered and Ancestrally Boosted attacks
//! (`CalcPerform.lua:2264-2286` and `CalcOffence.lua:3867-3952`).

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

/// The attacks that one warcry empowers.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct EmpoweringWarcry {
    /// Name of the warcry without ` Cry`, `'s`, and spaces, such as `Infernal`.
    pub name: String,
    /// Warcry power, at most the power cap of the warcry.
    pub power: f64,
    /// Power for each empowered attack.
    pub per: f64,
    /// Base, extra, and more empowered attacks.
    pub base: f64,
    pub extra: f64,
    pub more: f64,
}

/// `breakdown[warcryName.."EmpoweringWarcryCount"]` of each warcry that empowers attacks.
pub(in crate::calc) fn empowering_counts(b: &mut Breakdowns, warcries: &[EmpoweringWarcry]) {
    for cry in warcries {
        b.set(
            format!("{}EmpoweringWarcryCount", cry.name),
            vec![
                format!("({} / {}) ^8(Power / per = base)", d(cry.power), d(cry.per)),
                format!(
                    "= (({} + {}) x {}) ^8((base + extra) x more)",
                    f(cry.base, 2),
                    f(cry.extra, 2),
                    f(cry.more, 2)
                ),
                format!("= {}", f((cry.base + cry.extra) * cry.more, 2)),
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, EmpoweringWarcry, empowering_counts};

    #[test]
    fn empowering_count_divides_the_power_and_adds_the_extra_attacks() {
        let mut b = Breakdowns::default();
        // `InfernalEmpoweringWarcryCount` of an upstream build with 20 power.
        let cry = EmpoweringWarcry {
            name: "Infernal".to_owned(),
            power: 20.0,
            per: 10.0,
            base: 2.0,
            extra: 0.0,
            more: 1.0,
        };
        empowering_counts(&mut b, &[cry]);
        assert_eq!(
            b.get("InfernalEmpoweringWarcryCount")
                .map(|b| b.lines.clone()),
            Some(
                [
                    "(20 / 10) ^8(Power / per = base)",
                    "= ((2.00 + 0.00) x 1.00) ^8((base + extra) x more)",
                    "= 2.00",
                ]
                .map(str::to_owned)
                .to_vec()
            )
        );
    }
}
