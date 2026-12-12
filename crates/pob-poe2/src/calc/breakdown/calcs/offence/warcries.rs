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

/// A source of Ancestral Boosts, for its breakdowns.
pub(in crate::calc) struct BoostText {
    /// Name of the source, such as `fist of war`.
    pub label: &'static str,
    /// Attacks per second.
    pub speed: f64,
    /// Cooldown that gives the uptime.
    pub cooldown: f64,
    /// Cooldown of Fist of War, whose uptime Ancestral Empowerment adds.
    pub added: Option<f64>,
    /// Percent of attacks that the source boosts.
    pub uptime: f64,
    /// More damage of a boosted attack, as a fraction.
    pub more_damage: f64,
}

/// `breakdown[<name>UptimeRatio]` and `breakdown["Avg"..<name>.."DamageEffect"]` of a source of
/// Ancestral Boosts with the average effect `average` (`calcAncestralBoost` and
/// `calcCombinedAncestralBoost`, `CalcOffence.lua:3495-3573`).
pub(in crate::calc) fn ancestral_boost(
    boost: &BoostText,
    average: f64,
) -> (Vec<String>, Vec<String>) {
    let label = boost.label;
    let per_attack = format!("min( (1 / {}) ^8(second per attack)", f(boost.speed, 2));
    let mut uptime = vec![
        per_attack.clone(),
        format!("/ {}, 1) ^8({label} cooldown)", f(boost.cooldown, 2)),
    ];
    let ratio = boost.uptime / 100.0;
    let effect = if let Some(added) = boost.added {
        uptime.extend([
            "+".to_owned(),
            per_attack,
            format!("/ {}, 1) ^8(fist of war cooldown)", f(added, 2)),
            "capped at 100%".to_owned(),
        ]);
        vec![format!(
            "1 + ({} x {}) ^8(combined ancestral boost damage multiplier x uptime ratio)",
            f(boost.more_damage, 2),
            f(ratio, 2)
        )]
    } else {
        vec![
            format!(
                "1 + ({} ^8({label} damage multiplier)",
                f(boost.more_damage, 2)
            ),
            format!("x {}) ^8({label} uptime ratio)", f(ratio, 2)),
        ]
    };
    uptime.push(format!("= {}%", d(boost.uptime)));
    let mut effect = effect;
    effect.push(format!("= {}", f(average, 2)));
    (uptime, effect)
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
