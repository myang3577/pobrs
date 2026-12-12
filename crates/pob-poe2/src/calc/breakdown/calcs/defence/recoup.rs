//! Recoup recovery and life loss over time in the hit simulation (`CalcDefence.lua:3407-3567`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f};

/// Values of the recoup recovery of one resource.
pub(in crate::calc) struct RecoupRecovery<'a> {
    pub resource: &'a str,
    /// Recoupable damage of all types and of the elemental types.
    pub damage: (f64, f64),
    /// Recoup percent of all damage and of elemental damage.
    pub rates: (f64, f64),
    /// Recoup percent and recoupable damage of each damage type.
    pub by_type: Vec<(&'a str, f64, f64)>,
    pub total: f64,
    /// Seconds of the recoup.
    pub time: f64,
    /// Pseudo recoup amount and its seconds.
    pub pseudo: (f64, f64),
    /// Pseudo recoup that the regeneration of another resource gives, and its seconds.
    pub extra: Option<(f64, f64)>,
    pub survival: f64,
    /// Recovery per second at most and on average.
    pub per_second: (f64, f64),
}

/// The lines of the recoup amount that both breakdowns of a resource start with.
fn amount_lines(recoup: &RecoupRecovery<'_>) -> Vec<String> {
    let (all, elemental) = recoup.damage;
    let (rate, elemental_rate) = recoup.rates;
    let mut lines = Vec::new();
    let mut parts = 0;
    let mut part = |lines: &mut Vec<String>, what: &str, rate: f64| {
        if parts > 0 {
            lines.push(String::new());
        }
        let plus = if parts > 0 { "+" } else { "" };
        lines.push(format!(
            "{plus}{} ^8(total {what}taken during ehp calcs)",
            d(all)
        ));
        lines.push(format!(
            "* {} ^8(percent of damage recouped)",
            f(rate / 100.0, 2)
        ));
        parts += 1;
    };
    if rate > 0.0 {
        part(&mut lines, "damage ", rate);
    }
    if elemental_rate > 0.0 && elemental > 0.0 {
        part(&mut lines, "elemental damage ", elemental_rate);
    }
    for (damage_type, rate, damage) in &recoup.by_type {
        if *rate > 0.0 && *damage > 0.0 {
            part(&mut lines, &format!("{damage_type} damage "), *rate);
        }
    }
    lines.push(format!(
        "= {} ^8(total damage recoup amount)",
        d(recoup.total)
    ));
    lines
}

/// `breakdown[recoupType.."RecoupRecoveryMax"]` and `breakdown[recoupType.."RecoupRecoveryAvg"]`
/// (`CalcDefence.lua:3443-3496`).
pub(in crate::calc) fn recoup_recovery(b: &mut Breakdowns, recoup: &RecoupRecovery<'_>) {
    let mut max = amount_lines(recoup);
    let mut avg = max.clone();
    let time = recoup.time;
    max.push(format!("/ {} ^8(over {} seconds)", f(time, 2), d(time)));
    avg.push(format!(
        "/ {} ^8(total time of the recoup (survival time + {} seconds))",
        f(recoup.survival + time, 2),
        d(time)
    ));
    let (pseudo, pseudo_time) = recoup.pseudo;
    let parts = [
        (pseudo > 0.0).then_some((pseudo, pseudo_time)),
        recoup.extra,
    ];
    for (amount, seconds) in parts.into_iter().flatten() {
        let line = format!(
            "+ {} ^8(total damage mitigated pseudo recoup amount)",
            f(amount, 2)
        );
        max.push(line.clone());
        max.push(format!(
            "/ {} ^8(over {} seconds)",
            f(seconds, 2),
            d(seconds)
        ));
        avg.push(line);
        avg.push(format!(
            "/ {} ^8(total time of the recoup (survival time + {} seconds)",
            f(recoup.survival + seconds, 2),
            d(seconds)
        ));
    }
    let (per_max, per_avg) = recoup.per_second;
    max.push(format!("= {} per second ^8", f(per_max, 2)));
    avg.push(format!("= {} per second ^8", f(per_avg, 2)));
    let resource = recoup.resource;
    b.set(format!("{resource}RecoupRecoveryMax"), max);
    b.set(format!("{resource}RecoupRecoveryAvg"), avg);
}

/// `breakdown.LifeLossLostMax` and `breakdown.LifeLossLostAvg` (`CalcDefence.lua:3501-3532`).
/// `lost` holds the life loss over time and below half life; `rates` the parts of them that the
/// player takes; `per_second` the loss per second at most and on average.
pub(in crate::calc) fn life_loss(
    b: &mut Breakdowns,
    (lost, below_half): (f64, f64),
    (rate, below_half_rate): (f64, f64),
    survival: f64,
    (max, avg): (f64, f64),
) {
    let mut lines = Vec::new();
    if lost != 0.0 {
        lines.push(format!(
            "( {} ^8(total damage prevented by Grasping Wounds / Sacrifice of Flesh)",
            d(lost)
        ));
        if rate != 0.0 {
            lines.push(format!(
                "* {} ^8(percent of damage taken from Sacrifice of Flesh)",
                f(rate, 2)
            ));
        }
    }
    if below_half != 0.0 {
        let open = if lost == 0.0 { "(" } else { "+" };
        lines.push(format!(
            "{open} {} ^8(total damage prevented by petrified blood)",
            d(below_half)
        ));
        lines.push(format!(
            "* {} ^8(percent of damage taken from petrified blood)",
            f(below_half_rate, 2)
        ));
    }
    let mut max_lines = lines.clone();
    max_lines.push(") / 4.00 ^8(over 4 seconds)".to_owned());
    max_lines.push(format!("= {} per second", f(max, 2)));
    lines.push(format!(
        ") / {} ^8(total time of the degen (survival time + 4 seconds))",
        f(survival + 4.0, 2)
    ));
    lines.push(format!("= {} per second", f(avg, 2)));
    b.set("LifeLossLostMax", max_lines);
    b.set("LifeLossLostAvg", lines);
}

/// `breakdown.netLifeRecoupAndLossLostOverTimeMax` and `...Avg` (`CalcDefence.lua:3537-3548`):
/// the recoup and the loss per second, at most and on average.
pub(in crate::calc) fn net_life(b: &mut Breakdowns, max: (f64, f64), avg: (f64, f64)) {
    for (name, (recoup, loss)) in [
        ("netLifeRecoupAndLossLostOverTimeMax", max),
        ("netLifeRecoupAndLossLostOverTimeAvg", avg),
    ] {
        b.set(
            name,
            vec![
                format!("{} ^8(total life recouped per second)", f(recoup, 2)),
                format!("- {} ^8(total life taken over time per second)", f(loss, 2)),
                format!("= {} per second", f(recoup - loss, 2)),
            ],
        );
    }
}
