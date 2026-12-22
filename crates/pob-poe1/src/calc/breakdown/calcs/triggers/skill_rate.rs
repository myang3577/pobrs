//! `breakdown.SkillTriggerRate` and `breakdown.SimData`: the trigger rate of the skill, and the
//! simulation of the skills that share the trigger (`CalcTriggers.lua:745-905`).

use pob_core::breakdown::lua_format::{d, f, ne, num};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown};

use super::extra_increase;

/// The result of the simulation of the skills that share a trigger
/// (`calcMultiSpellRotationImpact`).
pub(in crate::calc) struct Simulation {
    /// The rate of each skill, by its cache name (`cacheSkillUUID`).
    pub rates: Vec<(String, f64)>,
    /// Seconds that the simulation covers.
    pub time: f64,
}

/// The chance that a use of the skill that triggers does trigger, with its lines.
#[derive(Default)]
pub(in crate::calc) struct TriggerChance {
    /// Chance in percent.
    pub chance: f64,
    /// `triggerChanceBreakdown`.
    pub lines: Vec<String>,
}

impl TriggerChance {
    /// `x <chance>% ^8(<what>)`.
    pub(in crate::calc) fn push(&mut self, chance: f64, what: &str) {
        self.lines.push(format!("x {}% ^8({what})", f(chance, 2)));
    }
}

/// What the rate of a skill that the simulation gives comes from.
pub(in crate::calc) struct Simulated<'a> {
    /// The effective source rate, and what it is.
    pub source: (f64, &'a str),
    /// Trigger rate of the skill.
    pub rate: f64,
    /// Whether Triggerbots trigger the skill twice.
    pub doubled: bool,
    pub chance: &'a TriggerChance,
}

/// `breakdown.SkillTriggerRate` of a skill whose rate comes from the simulation.
pub(in crate::calc) fn simulated(b: &mut Breakdowns, skill: &Simulated<'_>, sim: &Simulation) {
    let (source, what) = skill.source;
    let mut lines = Vec::new();
    let chance = skill.chance;
    if ne(chance.chance, 100.0) {
        lines.push("100% ^8(Base chance)".to_owned());
        // Upstream inserts each line before the previous ones.
        lines.extend(chance.lines.iter().rev().cloned());
        lines.push(format!(
            "= {}% ^8(Effective chance to trigger)",
            f(chance.chance, 2)
        ));
        lines.push(String::new());
    }
    lines.push(format!("{} ^8({what})", f(source, 2)));
    lines.push(format!(
        "/ {} ^8(Estimated impact of skill rotation, cooldown alignment and trigger chance)",
        f((source / skill.rate).max(1.0), 2)
    ));
    if skill.doubled {
        lines.push("x 2 ^8(Trigger bots effectively cause the skill to trigger twice)".to_owned());
    }
    lines.push(format!("= {} ^8per second", f(skill.rate, 2)));
    b.set("SkillTriggerRate", lines);
    sim_data(
        b,
        sim,
        Some(format!(
            "Simulation duration: {} ^8(In game source skill usage duration in seconds)",
            f(sim.time, 2)
        )),
    );
}

/// `breakdown.SimData`: the rate of each skill that shares the trigger.
fn sim_data(b: &mut Breakdowns, sim: &Simulation, line: Option<String>) {
    let mut table = BreakdownTable::new(&["Rate", "Skill Name", "Slot Name", "Gem Index"]);
    for (name, rate) in &sim.rates {
        let mut parts = name.split('_').filter(|part| !part.is_empty());
        let mut cell = || parts.next().unwrap_or_default().to_owned();
        let rounded = (rate * 100.0).round() / 100.0;
        table.rows.push(vec![num(rounded), cell(), cell(), cell()]);
    }
    b.set_breakdown(
        "SimData",
        CalcBreakdown {
            lines: line.into_iter().collect(),
            tables: vec![table],
            radius: None,
            mods: Vec::new(),
        },
    );
}

/// `breakdown.SkillTriggerRate` of a skill that ignores server ticks: the trigger rate cap, or the
/// source rate with the overlaps of the triggers.
pub(in crate::calc) fn capped(
    b: &mut Breakdowns,
    (cap, source): (f64, f64),
    overlaps: Option<f64>,
) {
    let line = match overlaps {
        Some(overlaps) => format!(
            "min({}, {} *  {}) ^8({} overlaps)",
            f(cap, 2),
            f(source, 2),
            d(overlaps),
            d(overlaps)
        ),
        None => format!("min({}, {})", f(cap, 2), f(source, 2)),
    };
    b.set("SkillTriggerRate", vec![line]);
}

/// `breakdown.SkillTriggerRate` of a skill whose trigger is not triggered.
pub(in crate::calc) fn not_triggered(b: &mut Breakdowns) {
    b.set(
        "SkillTriggerRate",
        vec!["The trigger needs to be triggered for any skill to be triggered.".to_owned()],
    );
}

/// The cooldowns of Focus and of the skill that it triggers (`helmetFocusHandler`).
pub(in crate::calc) struct Focus {
    /// Cooldown of the triggered skill, and of the support gem.
    pub own: Option<f64>,
    pub trigger: f64,
    /// Cooldown recovery of the skill, and of Focus, as factors.
    pub recovery: (f64, f64),
    /// Whether the cooldown does not round up to server ticks.
    pub ignores_tick_rate: bool,
    /// Base cooldown and duration of Focus.
    pub base: (f64, f64),
}

/// `breakdown.TriggerRateCap` and `breakdown.SkillTriggerRate` of a skill that Focus triggers.
pub(in crate::calc) fn focus(b: &mut Breakdowns, focus: &Focus, tick_rate: f64) {
    let (recovery, focus_recovery) = focus.recovery;
    let action = focus.own.unwrap_or(0.0).max(focus.trigger / recovery);
    let adjusted = (action * tick_rate).ceil() / tick_rate;
    let rate = if adjusted == 0.0 {
        f64::INFINITY
    } else {
        1.0 / adjusted
    };
    let recovery_line = format!(
        "/ {} ^8(increased/reduced cooldown recovery)",
        f(recovery, 2)
    );
    let trigger = [
        format!("{} ^8(base cooldown of trigger)", f(focus.trigger, 2)),
        recovery_line.clone(),
        format!(
            "= {} ^8(final cooldown of trigger)",
            f(focus.trigger / recovery, 4)
        ),
        String::new(),
    ];
    let tick = if focus.ignores_tick_rate {
        String::new()
    } else {
        format!("{} ^8(adjusted for server tick rate)", f(adjusted, 3))
    };
    let mut lines = Vec::new();
    let places = if let Some(own) = focus.own {
        lines.push(format!(
            "{} ^8(base cooldown of triggered skill)",
            f(own, 2)
        ));
        lines.push(recovery_line);
        lines.push(format!(
            "= {} ^8(final cooldown of triggered skill)",
            f(own / recovery, 4)
        ));
        lines.push(String::new());
        lines.extend(trigger);
        lines.push(format!(
            "{} ^8(biggest of trigger cooldown and triggered skill cooldown)",
            f(action, 3)
        ));
        lines.push(String::new());
        2
    } else {
        lines.push("Triggered skill has no base cooldown".to_owned());
        lines.push(String::new());
        lines.extend(trigger);
        3
    };
    lines.extend([
        tick,
        String::new(),
        "Trigger rate:".to_owned(),
        format!("1 / {}", f(adjusted, 3)),
        format!("= {} ^8per second", f(rate, places)),
    ]);
    b.set("TriggerRateCap", lines);
    let (cooldown, duration) = focus.base;
    let total = duration + cooldown / focus_recovery;
    b.set(
        "SkillTriggerRate",
        vec![
            format!("{} ^8(focus base cooldown)", f(cooldown, 2)),
            format!(
                "/ {} ^8(increased/reduced cooldown recovery)",
                f(focus_recovery, 2)
            ),
            format!(
                "+ {} ^8(skills are only triggered on activation thus we add focus duration)",
                f(duration, 2)
            ),
            format!(
                "= {} ^8(effective skill cooldown for trigger purposes)",
                f(total, 2)
            ),
            String::new(),
            format!(
                "{} casts per second ^8(Assuming player uses focus exactly when its cooldown of \
                 {}s expires)",
                f(1.0 / total, 3),
                f(total, 2)
            ),
        ],
    );
}

/// The values of Cast while Channelling and of the skill that it triggers (`CWCHandler`).
pub(in crate::calc) struct Channeling<'a> {
    /// Name of the triggered skill, and of the channeling skill.
    pub names: (&'a str, &'a str),
    /// Seconds between two triggers.
    pub interval: f64,
    /// `skillData.cooldown`, and the cast time that the skill adds to the cooldown.
    pub own: (Option<f64>, Option<f64>),
    pub cooldown_override: Option<f64>,
    pub recovery: f64,
    /// Cooldown of the skill with recovery, and rounded up to server ticks.
    pub cooldown: (f64, f64),
    /// `TriggerRateCap`, and the trigger rate of the skill.
    pub rates: (f64, f64),
    pub doubled: bool,
}

impl Channeling<'_> {
    /// Extra cooldown recovery or cast speed, in percent, that reaches the next trigger.
    fn extra_needed(&self, affected: f64) -> Option<f64> {
        if self.cooldown_override.is_some() {
            return None;
        }
        let (total, rounded) = self.cooldown;
        let rate = 1.0 / self.interval;
        let effective = (rounded * rate).ceil() / rate;
        let over = total - (effective - self.interval);
        let reduced = total * self.recovery - total;
        extra_increase(affected, (over, reduced), self.recovery)
    }
}

/// `breakdown.TriggerRateCap` of a skill that Cast while Channelling triggers.
fn channeling_cap(cwc: &Channeling<'_>) -> Vec<String> {
    let (name, channeled) = cwc.names;
    let (own, cast_time) = cwc.own;
    let recovery = cwc.recovery;
    let mut lines = vec![
        format!(
            "Cast while Channelling triggers {name} every {}s while channelling {channeled} ",
            f(cwc.interval, 2)
        ),
        String::new(),
    ];
    if own.is_some() || cwc.cooldown_override.is_some() {
        let own = own.unwrap_or(0.0);
        lines.push(format!(
            "{} ^8(base cooldown of triggered skill)",
            f(own, 2)
        ));
        if let Some(cooldown) = cwc.cooldown_override {
            lines.push(format!(
                "{} ^8(hard override of cooldown of {name})",
                f(cooldown, 2)
            ));
        } else {
            lines.extend([
                format!(
                    "/ {} ^8(increased/reduced cooldown recovery)",
                    f(recovery, 2)
                ),
                format!(
                    "= {} ^8(final cooldown of triggered skill)",
                    f(own / recovery, 4)
                ),
                String::new(),
            ]);
        }
    } else {
        lines.push(format!("{name} has no base cooldown or cooldown override"));
        lines.push(String::new());
    }
    let extra_recovery = cwc.extra_needed(cwc.cooldown.0 * recovery);
    let recovery_line = |extra: f64| {
        format!(
            "^8(extra ICDR of {}% would reach next breakpoint)",
            d(extra)
        )
    };
    if let Some(time) = cast_time {
        lines.extend([
            "Cast while Channelling had no base cooldown".to_owned(),
            format!(
                "+ {} ^8({name} adds cast time as cooldown to trigger)",
                f(time, 2)
            ),
            format!(
                "/ {} ^8(increased/reduced cooldown recovery)",
                f(recovery, 2)
            ),
            format!(
                "= {} ^8(final cooldown of triggered skill)",
                f(time / recovery, 4)
            ),
            String::new(),
            format!("{} ^8(adjusted for server tick rate)", f(cwc.cooldown.1, 3)),
            String::new(),
        ]);
        lines.extend(extra_recovery.map(recovery_line));
        if let Some(extra) = cwc.extra_needed(time) {
            lines.push(format!(
                "^8(extra Cast Rate Increase of {}% would reach next breakpoint)",
                d(extra)
            ));
            lines.push(String::new());
        }
    } else if let Some(extra) = extra_recovery {
        lines.push(recovery_line(extra));
        lines.push(String::new());
    }
    let (cap, _) = cwc.rates;
    lines.extend([
        "Trigger rate:".to_owned(),
        format!(
            "1 / {} ^8(trigger rate adjusted for triggering interval)",
            f(1.0 / cap, 3)
        ),
        format!("= {} ^8 {name} casts per second", f(cap, 2)),
    ]);
    lines
}

/// `breakdown.TriggerRateCap`, `breakdown.SkillTriggerRate`, and `breakdown.SimData` of a skill
/// that Cast while Channelling triggers.
pub(in crate::calc) fn channeling(b: &mut Breakdowns, cwc: &Channeling<'_>, sim: &Simulation) {
    b.set("TriggerRateCap", channeling_cap(cwc));
    let (name, _) = cwc.names;
    let (_, rate) = cwc.rates;
    if sim.rates.len() > 1 {
        let source = 1.0 / cwc.interval;
        let mut lines = vec![
            format!(
                "{} ^8(Cast while Channelling triggers per second)",
                f(source, 2)
            ),
            format!(
                "/ {} ^8(Estimated impact of linked spells)",
                f(source / rate, 2)
            ),
        ];
        if cwc.doubled {
            lines.push(
                "x 2 ^8(Trigger bots effectively cause the skill to trigger twice)".to_owned(),
            );
        }
        lines.push(format!("= {} ^8{name} casts per second", f(rate, 2)));
        b.set("SkillTriggerRate", lines);
        sim_data(b, sim, None);
    }
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, Simulated, Simulation, TriggerChance, simulated};

    #[test]
    fn the_chance_lines_come_before_the_source_rate_in_reverse_order() {
        let mut b = Breakdowns::default();
        let mut chance = TriggerChance {
            chance: 28.0,
            lines: Vec::new(),
        };
        chance.push(90.0, "Cyclone hit chance");
        chance.push(31.11, "Cyclone crit chance");
        let skill = Simulated {
            source: (4.8, "Effective source rate"),
            rate: 1.2,
            doubled: false,
            chance: &chance,
        };
        let sim = Simulation {
            rates: vec![("Fireball_WEAPON1_2_1".to_owned(), 1.2)],
            time: 208.33,
        };
        simulated(&mut b, &skill, &sim);
        let lines = b.get("SkillTriggerRate").map(|x| x.lines.clone());
        assert_eq!(
            lines.unwrap_or_default(),
            [
                "100% ^8(Base chance)",
                "x 31.11% ^8(Cyclone crit chance)",
                "x 90.00% ^8(Cyclone hit chance)",
                "= 28.00% ^8(Effective chance to trigger)",
                "",
                "4.80 ^8(Effective source rate)",
                "/ 4.00 ^8(Estimated impact of skill rotation, cooldown alignment and trigger \
                 chance)",
                "= 1.20 ^8per second",
            ]
        );
        let rows = b.get("SimData").map(|x| x.tables[0].rows.clone());
        assert_eq!(
            rows.unwrap_or_default(),
            [["1.2", "Fireball", "WEAPON1", "2"]]
        );
    }
}
