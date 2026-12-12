//! Recoup after the hits of the enemy, life loss over time, degeneration, and net regeneration
//! (`CalcDefence.lua:3006-3780`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f};

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// The recoup of one resource after the hits of the EHP calculation.
pub(in crate::calc) struct RecoupRecovery {
    /// Damage taken, and the elemental damage taken.
    pub damage: (f64, f64),
    /// Recoup of any damage, of elemental damage, and of each type, in percent.
    pub recoup: (f64, f64, [f64; 5]),
    /// Damage taken of each type.
    pub taken: [f64; 5],
    pub total: f64,
    /// Seconds of the recoup.
    pub time: f64,
    /// Pseudo recoup and its duration.
    pub pseudo: (f64, f64),
    /// Pseudo recoup from another resource, and its duration.
    pub extra: Option<(f64, f64)>,
    pub survival: f64,
    /// `<Type>RecoupRecoveryMax` and `Avg`.
    pub max: f64,
    pub avg: f64,
}

/// `breakdown[recoupType.."RecoupRecoveryMax"]` and `Avg` (`CalcDefence.lua:3038-3088`).
pub(in crate::calc) fn recoup_recovery(b: &mut Breakdowns, kind: &str, recoup: &RecoupRecovery) {
    let (damage, elemental) = recoup.damage;
    let (any, elemental_recoup, typed) = recoup.recoup;
    let mut lines = Vec::new();
    let mut parts = Vec::new();
    if any > 0.0 {
        parts.push((String::new(), any));
    }
    if elemental_recoup > 0.0 && elemental > 0.0 {
        parts.push(("elemental ".to_owned(), elemental_recoup));
    }
    for (index, type_name) in DAMAGE_TYPES.into_iter().enumerate() {
        if typed[index] > 0.0 && recoup.taken[index] > 0.0 {
            parts.push((format!("{type_name} "), typed[index]));
        }
    }
    for (index, (what, percent)) in parts.into_iter().enumerate() {
        if index > 0 {
            lines.push(String::new());
        }
        let plus = if index > 0 { "+" } else { "" };
        // Upstream shows the damage of all types for each part.
        lines.push(format!(
            "{plus}{} ^8(total {what}damage taken during ehp calcs)",
            d(damage)
        ));
        lines.push(format!(
            "* {} ^8(percent of damage recouped)",
            f(percent / 100.0, 2)
        ));
    }
    lines.push(format!(
        "= {} ^8(total damage recoup amount)",
        d(recoup.total)
    ));
    let mut avg = lines.clone();
    let mut max = lines;
    max.push(format!(
        "/ {} ^8(over {} seconds)",
        f(recoup.time, 2),
        d(recoup.time)
    ));
    avg.push(format!(
        "/ {} ^8(total time of the recoup (survival time + {} seconds))",
        f(recoup.survival + recoup.time, 2),
        d(recoup.time)
    ));
    let (pseudo, duration) = recoup.pseudo;
    let pseudos = [(pseudo > 0.0).then_some((pseudo, duration)), recoup.extra];
    for (amount, duration) in pseudos.into_iter().flatten() {
        let amount_line = format!(
            "+ {} ^8(total damage mitigated pseudo recoup amount)",
            f(amount, 2)
        );
        max.push(amount_line.clone());
        max.push(format!(
            "/ {} ^8(over {} seconds)",
            f(duration, 2),
            d(duration)
        ));
        avg.push(amount_line);
        avg.push(format!(
            "/ {} ^8(total time of the recoup (survival time + {} seconds)",
            f(recoup.survival + duration, 2),
            d(duration)
        ));
    }
    max.push(format!("= {} per second ^8", f(recoup.max, 2)));
    avg.push(format!("= {} per second ^8", f(recoup.avg, 2)));
    b.set(format!("{kind}RecoupRecoveryMax"), max);
    b.set(format!("{kind}RecoupRecoveryAvg"), avg);
}

/// `breakdown.LifeLossLostMax` and `Avg` (`CalcDefence.lua:3096-3125`): the loss prevented by
/// Progenesis and by Petrified Blood, the share of the latter that is lost, and the survival
/// time.
pub(in crate::calc) fn life_loss(
    b: &mut Breakdowns,
    (over_time, below_half, lost): (f64, f64, f64),
    survival: f64,
) {
    let mut lines = Vec::new();
    if over_time != 0.0 {
        lines.push(format!(
            "( {} ^8(total damage prevented by Progenesis)",
            d(over_time)
        ));
    }
    if below_half != 0.0 {
        let open = if over_time == 0.0 { "(" } else { "+" };
        lines.push(format!(
            "{open} {} ^8(total damage prevented by petrified blood)",
            d(below_half)
        ));
        lines.push(format!(
            "* {} ^8(percent of damage taken from petrified blood)",
            f(lost, 2)
        ));
    }
    let total = over_time + below_half * lost;
    let mut max = lines.clone();
    max.push(format!(") / {} ^8(over 4 seconds)", f(4.0, 2)));
    max.push(format!("= {} per second", f(total / 4.0, 2)));
    let mut avg = lines;
    avg.push(format!(
        ") / {} ^8(total time of the degen (survival time + 4 seconds))",
        f(survival + 4.0, 2)
    ));
    avg.push(format!("= {} per second", f(total / (survival + 4.0), 2)));
    b.set("LifeLossLostMax", max);
    b.set("LifeLossLostAvg", avg);
}
