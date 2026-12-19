//! The stun duration of the enemy (`CalcOffence.lua:5577-5645`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{f, ne};

/// The steps of the stun duration of the enemy.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct StunSteps {
    pub base: f64,
    pub inc: f64,
    /// Increased duration of critical strikes.
    pub inc_crit: f64,
    pub more: f64,
    /// Chance to double the duration, in percent.
    pub double: f64,
    /// Increased stun recovery of the enemy.
    pub recovery: f64,
    /// Critical strike chance, in percent.
    pub crit_chance: f64,
    /// Average, minimum, and maximum duration.
    pub duration: (f64, f64, f64),
}

impl StunSteps {
    /// The minimum and the maximum duration.
    #[must_use]
    pub(in crate::calc) fn range(&self) -> (f64, f64) {
        let base = self.base * self.more / (1.0 + self.recovery / 100.0);
        let with = |inc: f64| base * (1.0 + inc / 100.0);
        let (min, max) = if self.inc_crit != 0.0 && self.crit_chance != 0.0 {
            if ne(self.crit_chance, 100.0) {
                (with(self.inc), with(self.inc + self.inc_crit))
            } else {
                let both = with(self.inc + self.inc_crit);
                (both, both)
            }
        } else {
            (with(self.inc), with(self.inc))
        };
        if self.double == 0.0 {
            (min, max)
        } else if ne(self.double, 100.0) {
            (min, max * 2.0)
        } else {
            (min * 2.0, max * 2.0)
        }
    }
}

/// `breakdown.EnemyStunDuration`. `action_speed` is the action speed modifier of the enemy.
pub(in crate::calc) fn enemy_stun(b: &mut Breakdowns, steps: &StunSteps, action_speed: f64) {
    let (duration, min, max) = steps.duration;
    if !ne(duration, steps.base) {
        return;
    }
    let mut lines = vec![format!("{}s ^8(base duration)", f(steps.base, 2))];
    if steps.inc != 0.0 || (steps.inc_crit != 0.0 && steps.crit_chance != 0.0) {
        let inc = steps.inc + steps.inc_crit * steps.crit_chance / 100.0;
        lines.push(format!(
            "x {} ^8(increased/reduced stun duration)",
            f(1.0 + inc / 100.0, 2)
        ));
    }
    if ne(steps.more, 1.0) {
        lines.push(format!(
            "x {} ^8(more/less stun duration)",
            f(steps.more, 2)
        ));
    }
    if steps.double != 0.0 {
        lines.push(format!(
            "x {} ^8(chance to double stun duration)",
            f(1.0 + steps.double / 100.0, 2)
        ));
    }
    if steps.recovery != 0.0 {
        lines.push(format!(
            "/ {} ^8(increased/reduced enemy stun recovery)",
            f(1.0 + steps.recovery / 100.0, 2)
        ));
    }
    lines.push(format!("= {}s", f(duration, 2)));
    let range = |lines: &mut Vec<String>, scale: f64| {
        if ne(min, max) {
            lines.push(format!(
                "(minimum: {}s, maximum: {}s)",
                f(min / scale, 2),
                f(max / scale, 2)
            ));
        }
    };
    range(&mut lines, 1.0);
    if ne(action_speed, 1.0) {
        lines.push(format!("/ {} ^8(enemy action speed)", f(action_speed, 2)));
        lines.push(format!(
            "= {}s (note that for effects that care about duration this is ignored)",
            f(duration / action_speed, 2)
        ));
        range(&mut lines, action_speed);
    }
    b.set("EnemyStunDuration", lines);
}
