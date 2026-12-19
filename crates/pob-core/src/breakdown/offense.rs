//! Offense breakdowns that upstream writes the same way for both games (`CalcOffence.lua`).

use super::calc::Breakdowns;
use super::lua_format::{d, f, ne};

/// The values of the hit time and hit speed of a skill with a channel time multiplier.
pub struct ChannelHit<'a> {
    /// `skillData.hitTimeMultiplier`.
    pub multiplier: f64,
    /// `attack` or `cast`.
    pub kind: &'a str,
    /// Time of one attack or cast.
    pub time: f64,
    /// Time of one hit.
    pub hit_time: f64,
    /// Cooldown of the skill, if it has one.
    pub cooldown: Option<f64>,
    /// Whether the skill is triggered.
    pub triggered: bool,
    /// Hits per second.
    pub hit_speed: f64,
}

/// `breakdown.HitSpeed` when `skillData.hitTimeOverride` sets the hit time.
pub fn hit_time_override(b: &mut Breakdowns, hit_time: f64, hit_speed: f64) {
    b.set(
        "HitSpeed",
        vec![
            format!("1 / {} ^8(hit time override)", f(hit_time, 2)),
            format!("= {}", f(hit_speed, 2)),
        ],
    );
}

/// `breakdown.HitTime` and `breakdown.HitSpeed` of a skill with a channel time multiplier.
pub fn channel_hit(b: &mut Breakdowns, hit: &ChannelHit<'_>) {
    let mut lines = Vec::new();
    if ne(hit.multiplier.floor(), hit.multiplier) {
        lines.push(format!(
            "^x5CF0BBNOTE: First stage has a {}x channel time multiplier",
            f(hit.multiplier - hit.multiplier.floor(), 2)
        ));
    }
    lines.push(format!("{} ^8({} time)", f(hit.time, 2), hit.kind));
    lines.push(format!(
        "x {} ^8(channel time multiplier)",
        f(hit.multiplier, 2)
    ));
    lines.push(format!("= {}", f(hit.hit_time, 2)));
    b.set("HitTime", lines);
    let first = match hit.cooldown {
        Some(cooldown) if hit.triggered => format!(
            "1 / min({}, {}) ^8min(hit time, cooldown)",
            f(hit.hit_time, 2),
            f(cooldown, 2)
        ),
        Some(cooldown) => format!(
            "1 / ({} + {}) ^8(hit time + cooldown)",
            f(hit.hit_time, 2),
            f(cooldown, 2)
        ),
        None => format!("1 / {} ^8(hit time)", f(hit.hit_time, 2)),
    };
    b.set(
        "HitSpeed",
        vec![first, format!("= {}", f(hit.hit_speed, 2))],
    );
}

/// `breakdown[durationType.."Uptime"]`. `waits` is true when the cooldown does not recover
/// during the duration.
pub fn uptime(
    b: &mut Breakdowns,
    name: &str,
    (duration, cooldown, waits): (f64, f64, bool),
    uptime: f64,
) {
    let first = if waits {
        format!(
            "{}s / ({}s + {}s)",
            f(duration, 2),
            f(cooldown, 2),
            f(duration, 2)
        )
    } else {
        format!("{}s / {}s", f(duration, 2), f(cooldown, 2))
    };
    b.set(name, vec![first, format!("= {}%", d(uptime))]);
}

/// `breakdown.StoredUses`: the base uses of a skill and the additional uses.
pub fn stored_uses(b: &mut Breakdowns, base: f64, additional: f64) {
    let plural = |count: f64| if ne(count, 1.0) { "s" } else { "" };
    let mut lines = vec![format!("{} ^8(skill use{})", d(base), plural(base))];
    if additional != 0.0 {
        let total = base + additional;
        lines.push(format!(
            "+ {} ^8(additional use{})",
            d(additional),
            plural(additional)
        ));
        lines.push(format!("= {} ^8(total use{})", d(total), plural(total)));
    }
    b.set("StoredUses", lines);
}

/// The lines of `breakdown.mod`: the increased and the more multipliers, and their product.
/// Each game has its own rule for when it shows them.
#[must_use]
pub fn mod_lines(inc: f64, more: f64) -> Vec<String> {
    vec![
        format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
        format!("x {} ^8(more/less)", f(more, 2)),
        format!("= {}", f((1.0 + inc / 100.0) * more, 2)),
    ]
}
