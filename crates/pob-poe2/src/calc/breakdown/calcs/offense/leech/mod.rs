//! Leech and gain on hit (`CalcOffence.lua:4615-4757` and `:5128-5304`, and the leech helpers
//! of `CalcBreakdown.lua:206-628`).

mod base;
#[cfg(test)]
mod tests;

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{Breakdowns, MultiChain};

pub(in crate::calc) use self::base::{LeechBase, LeechRolls, LeechTypeRow, base};

/// How the two weapons of an attack combine their leech.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum DualWield {
    /// Both weapons hit as one hit.
    Combined {
        /// Whether the damage cap scaled the combined hit.
        capped: bool,
    },
    /// Both weapons hit separately on each attack.
    DoubleHits,
    /// The weapons hit in turn, and their instances overlap.
    Alternating,
    /// The weapons hit in turn, and their instances do not overlap.
    AlternatingNonOverlap,
}

/// The leech of one resource of a skill, after both weapons combine (`leechBreakdownData`).
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct LeechRecovery {
    /// `LeechAmount` modifier.
    pub amount_mod: f64,
    /// Strongest active instance before the modifiers.
    pub raw_amount: f64,
    /// Average base leech of a hit.
    pub average_base: f64,
    /// Over-time leech of the active instance, before and after the instant part.
    pub over_time_scaled: f64,
    pub over_time_amount: f64,
    /// Instant leech of a hit.
    pub instant_per_hit: f64,
    /// Active instances.
    pub instances: f64,
    /// The combination of the weapons of an attack with both weapons.
    pub dual_wield: Option<DualWield>,
    /// Strongest instance and instances of the main hand, then of the off hand.
    pub hands: ((f64, f64), (f64, f64)),
}

/// The outputs of the leech and gain on hit of one resource.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct LeechOutputs {
    pub instant_proportion: f64,
    pub duration: f64,
    pub amount_instant: f64,
    pub amount_total: f64,
    pub amount_per_hit: f64,
    pub rate_instant: f64,
    pub rate_over_time: f64,
    pub rate_total: f64,
    pub recovery_rate_mod: f64,
    pub on_hit: f64,
    pub on_hit_rate: f64,
}

/// The values of the skill that the leech breakdowns use.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct LeechSkill {
    /// Hits per second.
    pub hit_rate: f64,
    /// Leech resistance of the enemy in percent, and the level of the enemy.
    pub enemy_resistance: f64,
    pub enemy_level: u32,
    /// Base leech duration.
    pub base_duration: f64,
    /// Leech damage cap.
    pub cap: f64,
    /// Whether the skill shows the average damage of a use (`showAverage`).
    pub show_average: bool,
}

/// The leech breakdowns of one resource of the skill.
pub(in crate::calc) fn recovery(
    b: &mut Breakdowns,
    skill: &LeechSkill,
    resource: &str,
    (out, leech): (&LeechOutputs, &LeechRecovery),
    speed_mod: f64,
) {
    let leeches = out.rate_total > 0.0 || out.amount_per_hit > 0.0;
    let mut rate = None;
    if leeches {
        b.set(
            format!("{resource}LeechDuration"),
            duration(skill, out, speed_mod),
        );
        b.set(format!("{resource}LeechAmount"), amount(skill, out, leech));
        let lines = if skill.show_average {
            rate_per_hit(out)
        } else {
            rate_per_second(skill, out, leech)
        };
        b.set(format!("{resource}Leech"), lines.clone());
        rate = Some(lines);
    }
    if out.on_hit_rate > 0.0 {
        b.set(
            format!("{resource}OnHitRate"),
            vec![
                format!("{} ^8(gain per hit)", f(out.on_hit, 1)),
                format!("x {} ^8(hits per second)", f(skill.hit_rate, 2)),
                format!("= {} ^8per second", f(out.on_hit_rate, 1)),
            ],
        );
    }
    if leeches || out.on_hit_rate > 0.0 || out.on_hit > 0.0 {
        let gain = if skill.show_average {
            gain_per_hit(out)
        } else {
            gain_per_second(skill, out)
        };
        if let Some(lines) = gain.or(rate) {
            b.set(format!("{resource}LeechGain"), lines);
        }
    }
}

/// `breakdown.leechDuration`.
fn duration(skill: &LeechSkill, out: &LeechOutputs, speed_mod: f64) -> Vec<String> {
    if out.instant_proportion >= 1.0 {
        return vec!["0.00s ^8(100% of leech is instant)".to_owned()];
    }
    let mut lines = vec![format!(
        "{}s ^8(base leech duration)",
        f(skill.base_duration, 2)
    )];
    let clamped = speed_mod.max(0.01);
    if ne(clamped, 1.0) {
        let note = if speed_mod < 0.01 {
            ", clamped at 99% slower"
        } else {
            ""
        };
        lines.push(format!(
            "/ {} ^8(leech speed modifier{note})",
            f(clamped, 2)
        ));
    }
    lines.push(format!("= {}s", f(out.duration, 2)));
    lines
}

/// The factors of the leech amount modifier and of the enemy leech resistance.
fn amount_chain(skill: &LeechSkill, base: String, value: f64, amount_mod: f64) -> MultiChain {
    let resistance = ((100.0 - skill.enemy_resistance) / 100.0).max(0.0);
    MultiChain::new(Some((base, value)))
        .factor(
            format!("{} ^8(leech amount modifier)", f(amount_mod, 2)),
            amount_mod,
        )
        .factor(
            format!(
                "{} ^8(level {} enemy leech resistance: {}%)",
                f(resistance, 4),
                skill.enemy_level,
                f(skill.enemy_resistance, 2)
            ),
            resistance,
        )
}

/// The lines of the base leech of both weapons.
fn dual_wield_lines(lines: &mut Vec<String>, kind: DualWield, leech: &LeechRecovery, cap: f64) {
    let ((main, main_instances), (off, off_instances)) = leech.hands;
    let (main, off) = (round(main), round(off));
    let combined = d(round(leech.raw_amount));
    match kind {
        DualWield::Combined { capped } => {
            lines.push("Combined Base Leech (both weapons hit as one):".to_owned());
            lines.push(format!("{} ^8(Main Hand)", d(main)));
            lines.push(format!("+ {} ^8(Off Hand)", d(off)));
            if capped {
                lines.push(format!("^8(combined hit scaled to {} damage cap)", d(cap)));
            }
            lines.push(format!("= {combined}"));
        }
        DualWield::AlternatingNonOverlap => {
            let total = main_instances + off_instances;
            let share = |instances: f64| {
                if total > 0.0 {
                    instances / total * 100.0
                } else {
                    50.0
                }
            };
            lines.push("Combined Base Leech (alternating, non-overlapping):".to_owned());
            lines.push(format!(
                "{} x {}% ^8(Main Hand)",
                d(main),
                f(share(main_instances), 1)
            ));
            lines.push(format!(
                "+ {} x {}% ^8(Off Hand)",
                d(off),
                f(share(off_instances), 1)
            ));
            lines.push(format!("= {combined}"));
        }
        DualWield::DoubleHits | DualWield::Alternating => {
            let double = kind == DualWield::DoubleHits;
            lines.push(
                if double {
                    "Combined Base Leech (both weapons hit separately):"
                } else {
                    "Combined Base Leech (alternating weapons):"
                }
                .to_owned(),
            );
            lines.push(format!("{} ^8(Main Hand)", d(main)));
            lines.push(format!("{} ^8(Off Hand)", d(off)));
            let note = if double {
                "expected strongest simultaneous hit"
            } else {
                "strongest active instance applies"
            };
            lines.push(format!("= {combined} ^8({note})"));
        }
    }
    lines.push(String::new());
}

/// `floor(x + 0.5)`.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `breakdown.leechAmount`.
fn amount(skill: &LeechSkill, out: &LeechOutputs, leech: &LeechRecovery) -> Vec<String> {
    let mut lines = Vec::new();
    let instant = out.instant_proportion;
    let over_time = (out.amount_total - out.amount_instant).max(0.0);
    let has_instant = instant > 0.0 && out.amount_instant > 0.0;
    if over_time > 0.0 && leech.over_time_amount > 0.0 {
        if let Some(kind) = leech.dual_wield {
            dual_wield_lines(&mut lines, kind, leech, skill.cap);
        }
        let label = if has_instant {
            Some("Over-Time Leech Amount:")
        } else {
            leech.dual_wield.map(|_| "Final Leech Amount:")
        };
        let base = format!(
            "{} ^8({})",
            d(round(leech.raw_amount)),
            if leech.dual_wield.is_some() {
                "combined base leech"
            } else {
                "effective base leech"
            }
        );
        let mut chain = amount_chain(skill, base, round(leech.raw_amount), leech.amount_mod);
        chain.label = label.map(str::to_owned);
        chain.no_total = true;
        let factors = chain.write(&mut lines);
        if has_instant {
            if factors > 0 {
                lines.push(format!("= {}", f(leech.over_time_scaled, 1)));
            }
            lines.push(format!("x {} ^8(non-instant portion)", f(1.0 - instant, 2)));
        }
        lines.push(format!("= {}", f(leech.over_time_amount, 1)));
    }
    if has_instant {
        instant_lines(&mut lines, skill, out, leech, over_time);
    }
    lines
}

/// The instant part of `breakdown.leechAmount`.
fn instant_lines(
    lines: &mut Vec<String>,
    skill: &LeechSkill,
    out: &LeechOutputs,
    leech: &LeechRecovery,
    over_time: f64,
) {
    let instant = out.instant_proportion;
    if !lines.is_empty() {
        lines.push(String::new());
    }
    lines.push("Instant Leech Amount (average instance):".to_owned());
    lines.push("^8(uses average instance, not strongest active instance)".to_owned());
    let average = round(leech.average_base);
    let mut chain = amount_chain(
        skill,
        format!("{} ^8(average base leech)", d(average)),
        average,
        leech.amount_mod,
    );
    chain.no_total = true;
    let factors = chain.write(lines);
    if instant < 1.0 {
        if factors > 0 {
            let resistance = ((100.0 - skill.enemy_resistance) / 100.0).max(0.0);
            let scaled = leech.average_base * leech.amount_mod * resistance;
            lines.push(format!("= {}", f(scaled, 1)));
        }
        lines.push(format!("x {} ^8(instant portion)", f(instant, 2)));
    }
    lines.push(format!("= {}", f(leech.instant_per_hit, 1)));
    if over_time > 0.0 {
        lines.extend([
            String::new(),
            "Total:".to_owned(),
            format!("{} ^8(over-time)", f(over_time, 1)),
            format!("+ {} ^8(instant)", f(leech.instant_per_hit, 1)),
            format!("= {}", f(out.amount_total, 1)),
        ]);
    }
}

/// `breakdown.leechRate` of a skill that shows the average damage of a use.
fn rate_per_hit(out: &LeechOutputs) -> Vec<String> {
    let mut lines = Vec::new();
    let instant = out.amount_instant;
    let over_time = (out.amount_per_hit - instant).max(0.0);
    let recovery = out.recovery_rate_mod;
    if instant > 0.0 {
        lines.push("Instant Leech:".to_owned());
        lines.push(format!(
            "{} ^8({}% instant)",
            f(instant, 1),
            d(round(out.instant_proportion * 100.0))
        ));
    }
    if over_time > 0.0 {
        if instant > 0.0 {
            lines.push(String::new());
        }
        let divisor = if recovery > 0.0 { recovery } else { 1.0 };
        let base = over_time / divisor;
        MultiChain::new(Some((
            format!("{} ^8(over-time leech per hit)", f(base, 1)),
            base,
        )))
        .label("Over-Time Leech:")
        .factor(
            format!("{} ^8(recovery rate modifier)", f(recovery, 2)),
            recovery,
        )
        .total(format!("= {}", f(over_time, 1)))
        .write(&mut lines);
    }
    if instant > 0.0 && over_time > 0.0 {
        lines.extend([
            String::new(),
            "Total Leech per Hit:".to_owned(),
            format!("{} ^8(instant)", f(instant, 1)),
            format!("+ {} ^8(over-time)", f(over_time, 1)),
            format!("= {} ^8per hit", f(out.amount_per_hit, 1)),
        ]);
    }
    lines
}

/// `breakdown.leechRate` of a skill that shows the damage per second.
fn rate_per_second(skill: &LeechSkill, out: &LeechOutputs, leech: &LeechRecovery) -> Vec<String> {
    let mut lines = Vec::new();
    let (instant, over_time) = (out.rate_instant, out.rate_over_time);
    if instant > 0.0 {
        MultiChain::new(Some((
            format!(
                "{} ^8(instant leech per instance; {}% instant)",
                f(leech.instant_per_hit, 1),
                d(round(out.instant_proportion * 100.0))
            ),
            leech.instant_per_hit,
        )))
        .label("Instant Leech Rate:")
        .factor(
            format!("{} ^8(hits per second)", f(skill.hit_rate, 2)),
            skill.hit_rate,
        )
        .total(format!("= {} ^8per second", f(instant, 1)))
        .write(&mut lines);
    }
    if over_time > 0.0 {
        if instant > 0.0 {
            lines.push(String::new());
        }
        lines.push("Over-Time Leech Rate:".to_owned());
        lines.push(format!(
            "{} ^8(active instance over-time amount)",
            f(leech.over_time_amount, 1)
        ));
        lines.push(format!("/ {}s ^8(leech duration)", f(out.duration, 2)));
        let uptime = leech.instances.min(1.0);
        MultiChain::default()
            .factor(
                format!("{} ^8(recovery rate modifier)", f(out.recovery_rate_mod, 2)),
                out.recovery_rate_mod,
            )
            .factor(
                format!(
                    "{} ^8(uptime with {} active instances)",
                    f(uptime, 2),
                    f(leech.instances, 2)
                ),
                uptime,
            )
            .total(format!("= {} ^8per second", f(over_time, 1)))
            .write(&mut lines);
    }
    if instant > 0.0 && over_time > 0.0 {
        lines.extend([
            String::new(),
            "Total Leech Rate:".to_owned(),
            format!("{} ^8(instant)", f(instant, 1)),
            format!("+ {} ^8(over-time)", f(over_time, 1)),
            format!("= {} ^8per second", f(out.rate_total, 1)),
        ]);
    }
    lines
}

/// `breakdown.leechGain` of a skill that shows the average damage of a use. `None` keeps the
/// leech breakdown.
fn gain_per_hit(out: &LeechOutputs) -> Option<Vec<String>> {
    let (leech, on_hit) = (out.amount_per_hit, out.on_hit);
    if on_hit <= 0.0 {
        return None;
    }
    let mut lines = Vec::new();
    if leech > 0.0 {
        lines.extend([
            "Leech per Hit:".to_owned(),
            format!("= {}", f(leech, 1)),
            String::new(),
        ]);
    }
    lines.extend(["Gain on Hit:".to_owned(), format!("= {}", f(on_hit, 1))]);
    if leech > 0.0 {
        lines.extend([
            String::new(),
            "Total Recovery per Hit:".to_owned(),
            format!("{} ^8(leech)", f(leech, 1)),
            format!("+ {} ^8(gain on hit)", f(on_hit, 1)),
            format!("= {} ^8per hit", f(leech + on_hit, 1)),
        ]);
    }
    Some(lines)
}

/// `breakdown.leechGain` of a skill that shows the damage per second. `None` keeps the leech
/// breakdown.
fn gain_per_second(skill: &LeechSkill, out: &LeechOutputs) -> Option<Vec<String>> {
    let (leech, on_hit_rate) = (out.rate_total, out.on_hit_rate);
    if on_hit_rate <= 0.0 {
        return None;
    }
    let mut lines = Vec::new();
    if leech > 0.0 {
        lines.push("Leech Rate:".to_owned());
        if out.rate_instant > 0.0 && out.rate_over_time > 0.0 {
            lines.push(format!("{} ^8(instant leech)", f(out.rate_instant, 1)));
            lines.push(format!(
                "+ {} ^8(over-time leech)",
                f(out.rate_over_time, 1)
            ));
        }
        lines.push(format!("= {} ^8per second", f(leech, 1)));
        lines.push(String::new());
    }
    MultiChain::new(Some((
        format!("{} ^8(gain per hit)", f(out.on_hit, 1)),
        out.on_hit,
    )))
    .label("Gain on Hit Rate:")
    .factor(
        format!("{} ^8(hits per second)", f(skill.hit_rate, 2)),
        skill.hit_rate,
    )
    .total(format!("= {} ^8per second", f(on_hit_rate, 1)))
    .write(&mut lines);
    if leech > 0.0 {
        lines.extend([
            String::new(),
            "Total Recovery on Hit:".to_owned(),
            format!("{} ^8(leech)", f(leech, 1)),
            format!("+ {} ^8(gain on hit)", f(on_hit_rate, 1)),
            format!("= {} ^8per second", f(leech + on_hit_rate, 1)),
        ]);
    }
    Some(lines)
}
