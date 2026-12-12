//! `breakdown.TriggerRateCap`: the highest trigger rate that the cooldowns allow
//! (`CalcTriggers.lua:635-718`).

use pob_core::breakdown::lua_format::{d, f};

use super::extra_increase;

/// `data.misc.ServerTickTime`.
const SERVER_TICK_TIME: f64 = 0.033;

/// The cooldowns of a trigger and of the skill that it triggers.
pub(in crate::calc) struct RateCap<'a> {
    /// Name of the triggered skill, and `config.triggerName`.
    pub names: (&'a str, &'a str),
    /// Whether a minion uses the skill. Its trigger has no cooldown of its own.
    pub minion: bool,
    /// Cooldown recovery, as a factor.
    pub recovery: f64,
    pub cooldown_override: Option<f64>,
    /// `skillData.cooldown` of the triggered skill, and the cooldown that modifiers add to it.
    pub own: (Option<f64>, Option<f64>),
    /// Cooldown of the trigger, and the cast time that the skill adds to it.
    pub trigger: (Option<f64>, Option<f64>),
    /// Whether the cooldowns of the skill and of the trigger round up to server ticks.
    pub own_ticks: bool,
    pub trigger_ticks: bool,
    /// Time between two triggers, rounded up to server ticks.
    pub action: f64,
}

fn total((a, b): (Option<f64>, Option<f64>)) -> f64 {
    a.unwrap_or(0.0) + b.unwrap_or(0.0)
}

impl RateCap<'_> {
    /// Cooldown of the triggered skill, and of the trigger, with cooldown recovery.
    fn adjusted(&self) -> (f64, f64) {
        (
            total(self.own) / self.recovery,
            total(self.trigger) / self.recovery,
        )
    }

    /// The longer cooldown, without and with cooldown recovery, or the override.
    fn longest(&self) -> (f64, f64) {
        let (own, trigger) = self.adjusted();
        let longest = (total(self.trigger).max(total(self.own)), trigger.max(own));
        self.cooldown_override
            .map_or(longest, |cooldown| (cooldown, cooldown))
    }

    /// Extra cooldown recovery, in percent, that reaches the next server tick.
    fn extra_needed(&self, affected: f64) -> Option<f64> {
        if self.cooldown_override.is_some() {
            return None;
        }
        let (action, adjusted) = self.longest();
        let over = adjusted - (self.action - SERVER_TICK_TIME);
        extra_increase(affected, (over, action - adjusted), self.recovery)
    }

    fn recovery_line(&self) -> String {
        format!(
            "/ {} ^8(increased/reduced cooldown recovery)",
            f(self.recovery, 2)
        )
    }

    /// The lines of the cooldown of the triggered skill.
    fn own_lines(&self, lines: &mut Vec<String>) {
        let (name, _) = self.names;
        let (own_adjusted, _) = self.adjusted();
        let no_cooldown = format!("{name} has no base cooldown or cooldown override");
        if let Some(cooldown) = self.cooldown_override {
            lines.push(format!(
                "{} ^8(hard override of cooldown of {name})",
                f(cooldown, 2)
            ));
            return;
        }
        if own_adjusted == 0.0 {
            lines.push(no_cooldown);
            return;
        }
        let (own, added) = self.own;
        lines.push(own.map_or(no_cooldown, |own| {
            format!("{} ^8(base cooldown of triggered skill)", f(own, 2))
        }));
        if let Some(added) = added {
            lines.push(format!("+ {} ^8(flat added cooldown)", f(added, 2)));
        }
        lines.push(self.recovery_line());
        lines.push(format!(
            "= {} ^8(final cooldown of triggered skill)",
            f(own_adjusted, 4)
        ));
    }

    /// The lines of the cooldown of the trigger.
    fn trigger_lines(&self, lines: &mut Vec<String>) {
        let (triggered_name, trigger_name) = self.names;
        let (_, trigger_adjusted) = self.adjusted();
        if trigger_adjusted == 0.0 {
            lines.push(format!("Trigger rate based on {triggered_name} cooldown"));
            return;
        }
        let (trigger, cast_time) = self.trigger;
        lines.push(trigger.map_or_else(
            || format!("{trigger_name} has no base cooldown"),
            |trigger| format!("{} ^8(base cooldown of {trigger_name})", f(trigger, 2)),
        ));
        if let Some(time) = cast_time {
            lines.push(format!(
                "+ {} ^8(this skill adds cast time to cooldown when triggered)",
                f(time, 2)
            ));
        }
        lines.push(self.recovery_line());
        lines.push(format!(
            "= {} ^8(final cooldown of trigger)",
            f(trigger_adjusted, 4)
        ));
    }

    /// The lines of the time between two triggers.
    fn action_lines(&self, lines: &mut Vec<String>) {
        let (own, trigger) = self.adjusted();
        let (action, adjusted) = self.longest();
        if own != 0.0 && trigger != 0.0 {
            lines.push(format!(
                "{} ^8(biggest of trigger cooldown and triggered skill cooldown)",
                f(adjusted, 3)
            ));
        }
        if (self.own_ticks && own != 0.0) || (self.trigger_ticks && trigger != 0.0) {
            lines.push(format!(
                "{} ^8(adjusted for server tick rate)",
                f(self.action, 3)
            ));
        }
        if let Some(extra) = self.extra_needed(action) {
            lines.push(format!(
                "^8(extra ICDR of {}% would reach next breakpoint)",
                d(extra)
            ));
        }
        if let Some(extra) = self.trigger.1.and_then(|time| self.extra_needed(time)) {
            lines.push(format!(
                "^8(extra ICS  of {}% would reach next breakpoint)",
                d(extra)
            ));
        }
    }
}

/// The lines of `breakdown.TriggerRateCap` of a trigger rule.
pub(in crate::calc) fn lines(cap: &RateCap<'_>) -> Vec<String> {
    let mut lines = Vec::new();
    cap.own_lines(&mut lines);
    lines.push(String::new());
    if !cap.minion {
        cap.trigger_lines(&mut lines);
    }
    lines.push(String::new());
    cap.action_lines(&mut lines);
    lines.push(String::new());
    if cap.own.0.is_none() && cap.trigger.0.is_none() && cap.cooldown_override.is_none() {
        lines.push("Assuming cast on every kill/attack/hit".to_owned());
    } else {
        lines.push("Trigger rate:".to_owned());
        lines.push(format!("1 / {}", f(cap.action, 3)));
        lines.push(format!("= {} ^8per second", f(1.0 / cap.action, 2)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{RateCap, lines};

    #[test]
    fn a_trigger_cooldown_gives_the_rate_and_the_next_breakpoint() {
        let cap = RateCap {
            names: ("Punishment", "Cast when Damage Taken"),
            minion: false,
            recovery: 1.0,
            cooldown_override: None,
            own: (None, None),
            trigger: (Some(0.25), None),
            own_ticks: true,
            trigger_ticks: true,
            action: (0.25_f64 / 0.033).ceil() * 0.033,
        };
        assert_eq!(
            lines(&cap),
            [
                "Punishment has no base cooldown or cooldown override",
                "",
                "0.25 ^8(base cooldown of Cast when Damage Taken)",
                "/ 1.00 ^8(increased/reduced cooldown recovery)",
                "= 0.2500 ^8(final cooldown of trigger)",
                "",
                "0.264 ^8(adjusted for server tick rate)",
                "^8(extra ICDR of 9% would reach next breakpoint)",
                "",
                "Trigger rate:",
                "1 / 0.264",
                "= 3.79 ^8per second",
            ]
        );
    }
}
