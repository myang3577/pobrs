//! Breakdowns of an attack that combine its weapons, the hit rate of the skill, and the gain of
//! seals (`CalcOffence.lua:1471-1480`, `3326-3460`, and `4958-5070`).

use pob_core::breakdown::lua_format::{d, f};
use pob_core::breakdown::offense;
use pob_core::breakdown::{Breakdowns, CalcBreakdown, MultiChain};

use super::{PassKind, SkillPasses};
use crate::calc::offense::{HandResult, PassContext};
use crate::calc::output::CalcOutput;

/// The breakdowns that combine the weapons of an attack.
pub(super) fn hands(
    b: &mut Breakdowns,
    passes: &[HandResult],
    kind: SkillPasses,
    out: &CalcOutput,
) {
    let number = |name: &str| out.number(name).unwrap_or(0.0);
    let hand = if kind.kind == PassKind::OffHand {
        "OffHand"
    } else {
        "MainHand"
    };
    let copy = |b: &mut Breakdowns, name: &str, from: &[&str]| {
        let found = from
            .iter()
            .find_map(|stat| b.get(&format!("{hand}.{stat}")).cloned());
        if let Some(found) = found {
            b.set_breakdown(name, found);
        }
    };
    let [main, off] = passes else {
        copy(b, "Speed", &["Speed"]);
        copy(b, "HitChance", &["HitChance", "AccuracyHitChance"]);
        copy(b, "PreEffectiveCritChance", &["PreEffectiveCritChance"]);
        copy(b, "CritChance", &["CritChance"]);
        return;
    };
    let speeds = format!("(1 / {} + 1 / {})", f(main.speed, 2), f(off.speed, 2));
    let speed = number("Speed");
    b.set(
        "Speed",
        if kind.combines_hits {
            vec![
                "Combined hit from both weapons:".to_owned(),
                format!("1 / {speeds}"),
                format!("= {}", f(speed, 2)),
            ]
        } else if kind.double_hits {
            vec![
                "Simultaneous hits from each weapon:".to_owned(),
                format!("2 / {speeds}"),
                format!("{} ^8(hits twice per attack)", f(speed, 2)),
                format!("= {}", f(speed, 2)),
            ]
        } else {
            vec![
                "Alternating both weapons:".to_owned(),
                format!("2 / {speeds}"),
                format!("= {}", f(speed, 2)),
            ]
        },
    );
    b.set(
        "HitChance",
        vec![
            "Both weapons:".to_owned(),
            format!("{}% ^8(main hand)", f(main.hit_chance, 2)),
            format!("{}% ^8(off hand)", f(off.hit_chance, 2)),
            format!("= {}% ^8(average)", f(number("HitChance"), 2)),
        ],
    );
    combined_crit(
        b,
        "PreEffectiveCritChance",
        [main.pre_effective_crit, off.pre_effective_crit],
        None,
    );
    combined_crit(
        b,
        "CritChance",
        [main.crit_chance, off.crit_chance],
        Some(number("CritChance")),
    );
    both_average_damage(b, kind, (main, off), out);
}

/// `breakdown.AverageDamage` of both weapons, and `breakdown.PvpAverageDamage` when the skill has
/// player versus player damage (`CalcOffence.lua:5047-5068`).
fn both_average_damage(
    b: &mut Breakdowns,
    kind: SkillPasses,
    (main, off): (&HandResult, &HandResult),
    out: &CalcOutput,
) {
    let number = |name: &str| out.number(name).unwrap_or(0.0);
    let (main_damage, off_damage) = (f(main.average_damage, 1), f(off.average_damage, 1));
    b.set(
        "AverageDamage",
        vec![
            "Both weapons:".to_owned(),
            if kind.combines_hits {
                format!("{main_damage} + {off_damage} ^8(skill hits with both weapons at once)")
            } else if kind.double_hits {
                format!("({main_damage} + {off_damage}) / 2 ^8(skill hits once with each weapon)")
            } else {
                format!("({main_damage} + {off_damage}) / 2 ^8(skill alternates weapons)")
            },
            format!("= {}", f(number("AverageDamage"), 1)),
        ],
    );
    let pvp = |hand: &str| out.number(&format!("{hand}.PvpAverageDamage"));
    if let (Some(main_pvp), Some(off_pvp)) = (pvp("MainHand"), pvp("OffHand")) {
        let (main_pvp, off_pvp) = (f(main_pvp, 1), f(off_pvp, 1));
        b.set(
            "PvpAverageDamage",
            vec![
                "Both weapons:".to_owned(),
                if kind.combines_hits {
                    format!("{main_pvp} + {off_pvp} ^8(skill hits with both weapons at once)")
                } else {
                    format!("({main_pvp} + {off_pvp}) / 2 ^8(skill alternates weapons)")
                },
                format!("= {}", f(number("PvpAverageDamage"), 1)),
            ],
        );
    }
}

/// The breakdown of a crit stat of both weapons, from the breakdown of each weapon.
fn combined_crit(b: &mut Breakdowns, stat: &str, values: [f64; 2], combined: Option<f64>) {
    let mut lines = vec!["Both weapons:".to_owned()];
    for (label, value) in [("Main Hand", values[0]), ("Off Hand", values[1])] {
        lines.push(format!("{label}:"));
        let key = format!("{}.{stat}", label.replace(' ', ""));
        match b.get(&key) {
            Some(CalcBreakdown { lines: own, .. }) => lines.extend(own.iter().cloned()),
            None => lines.push(format!("{}%", f(value, 2))),
        }
    }
    let average = combined.unwrap_or_else(|| f64::midpoint(values[0], values[1]));
    lines.push(format!("= {}% ^8(average)", f(average, 2)));
    b.set(stat, lines);
}

/// `breakdown.ChannelTime`, `breakdown.HitTime`, and `breakdown.HitSpeed`
/// (`CalcOffence.lua:3415-3460`).
pub(super) fn timing(b: &mut Breakdowns, ctx: &PassContext<'_>, is_attack: bool, out: &CalcOutput) {
    let data = |name: &str| ctx.setup.data.get(name).copied();
    let Some(time) = out.number("Time") else {
        return;
    };
    if data("triggeredOnDeath").is_some_and(|v| v != 0.0) {
        return;
    }
    let use_kind = if is_attack { "attack" } else { "cast" };
    if let Some(multiplier) = data("channelTimeMultiplier")
        && let (Some(channel), Some(speed)) =
            (out.number("ChannelTime"), out.number("ChannelSpeed"))
    {
        let mut lines = Vec::new();
        if let Some(min) = data("minChannelTime") {
            lines.push(format!("{}s ^8(minimum channel time)", f(min, 2)));
            lines.push(String::new());
        }
        lines.push(format!(
            "{} ^8({use_kind} time per stage)",
            f(1.0 / speed, 2)
        ));
        lines.push(format!(
            "x {} ^8(channel time multiplier)",
            f(multiplier, 2)
        ));
        lines.push(format!("= {}", f(channel, 2)));
        b.set("ChannelTime", lines);
    }
    let (Some(hit_time), Some(hit_speed)) = (out.number("HitTime"), out.number("HitSpeed")) else {
        return;
    };
    if data("hitTimeOverride").is_some() {
        offense::hit_time_override(b, hit_time, hit_speed);
    } else if data("hitRateLimitedByDetonation").is_some_and(|v| v != 0.0)
        && let (Some(detonation), Some(limit)) = (
            out.number("DetonationTime"),
            out.number("ActiveEarthquakeLimit"),
        )
    {
        b.set(
            "HitTime",
            vec![
                format!(
                    "max({}, {}s / {}) ^8max({use_kind} time, detonation time / limit)",
                    f(time, 3),
                    f(detonation, 2),
                    d(limit)
                ),
                format!("= {}", f(hit_time, 3)),
            ],
        );
        b.set(
            "HitSpeed",
            vec![
                format!("1 / {} ^8(hit time)", f(hit_time, 2)),
                format!("= {}", f(hit_speed, 2)),
            ],
        );
    } else if let Some(multiplier) = data("hitTimeMultiplier") {
        offense::channel_hit(
            b,
            &offense::ChannelHit {
                multiplier,
                kind: use_kind,
                time,
                hit_time,
                cooldown: out.number("Cooldown"),
                triggered: data("triggered").is_some_and(|v| v != 0.0),
                hit_speed,
            },
        );
    }
}

/// The values of the time to gain a seal.
pub(in crate::calc) struct SealGain {
    pub cast_time: f64,
    /// Increased gain frequency, and the percent of the cast time.
    pub frequency: (f64, f64),
    /// `calcLib.mod` of the cast speed.
    pub speed: f64,
    pub cooldown: f64,
}

/// `breakdown.SealGainTime`.
pub(in crate::calc) fn seal_gain_time(b: &mut Breakdowns, seal: &SealGain) {
    let (inc, percent) = seal.frequency;
    let increased = 1.0 + inc / 100.0;
    let mut lines = Vec::new();
    let base = format!("{}s ^8(base cast time)", f(seal.cast_time, 2));
    MultiChain::new(Some((base, seal.cast_time)))
        .label("Gain frequency:")
        .factor(
            format!("{} ^8(increased/reduced gain frequency)", f(increased, 2)),
            increased,
        )
        .factor(format!("{}% ^8(of cast time)", d(percent)), percent)
        .factor(
            format!(
                "{} ^8(increased/reduced cast speed)",
                f(1.0 / seal.speed, 2)
            ),
            1.0 / seal.speed,
        )
        .total(format!("= {}s ^8per Seal", f(seal.cooldown, 2)))
        .write(&mut lines);
    b.set("SealGainTime", lines);
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, SealGain, seal_gain_time};

    #[test]
    fn seal_gain_time_multiplies_the_cast_time_by_its_factors() {
        let mut b = Breakdowns::default();
        let seal = SealGain {
            cast_time: 1.0,
            frequency: (25.0, 300.0),
            speed: 1.25,
            cooldown: 1.0 * 300.0 / 1.25 / 100.0,
        };
        seal_gain_time(&mut b, &seal);
        // `CalcOffence.lua:1471-1480`.
        assert_eq!(
            b.get("SealGainTime").map(|b| b.lines.clone()),
            Some(
                [
                    "Gain frequency:",
                    "1.00s ^8(base cast time)",
                    "x 1.25 ^8(increased/reduced gain frequency)",
                    "x 300% ^8(of cast time)",
                    "x 0.80 ^8(increased/reduced cast speed)",
                    "= 2.40s ^8per Seal",
                ]
                .map(str::to_owned)
                .to_vec()
            )
        );
    }
}
