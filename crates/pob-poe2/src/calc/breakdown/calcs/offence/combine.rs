//! Breakdowns of an attack that combine its weapons, and the hit rate of the skill
//! (`CalcOffence.lua:3326-3460` and `4958-5070`).

use pob_core::breakdown::lua_format::f;
use pob_core::breakdown::{Breakdowns, CalcBreakdown};

use super::{PassKind, SkillPasses};
use crate::calc::offence::{HandResult, PassContext};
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
        b.set(
            "HitSpeed",
            vec![
                format!("1 / {} ^8(hit time override)", f(hit_time, 2)),
                format!("= {}", f(hit_speed, 2)),
            ],
        );
    } else if let Some(multiplier) = data("hitTimeMultiplier") {
        let mut lines = Vec::new();
        if multiplier.floor() < multiplier {
            lines.push(format!(
                "^x5CF0BBNOTE: First stage has a {}x channel time multiplier",
                f(multiplier - multiplier.floor(), 2)
            ));
        }
        lines.push(format!("{} ^8({use_kind} time)", f(time, 2)));
        lines.push(format!(
            "x {} ^8(channel time multiplier)",
            f(multiplier, 2)
        ));
        lines.push(format!("= {}", f(hit_time, 2)));
        b.set("HitTime", lines);
        let cooldown = out.number("Cooldown");
        let triggered = data("triggered").is_some_and(|v| v != 0.0);
        let first = match cooldown {
            Some(cooldown) if triggered => format!(
                "1 / min({}, {}) ^8min(hit time, cooldown)",
                f(hit_time, 2),
                f(cooldown, 2)
            ),
            Some(cooldown) => format!(
                "1 / ({} + {}) ^8(hit time + cooldown)",
                f(hit_time, 2),
                f(cooldown, 2)
            ),
            None => format!("1 / {} ^8(hit time)", f(hit_time, 2)),
        };
        b.set("HitSpeed", vec![first, format!("= {}", f(hit_speed, 2))]);
    }
}
