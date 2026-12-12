//! Stats of skill types: movement while using the skill, areas, and other skill stats
//! (`CalcOffence.lua:700-830` and `1563-2140`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f};

/// `breakdown.MovementSpeedWhileUsingSkill` (`CalcOffence.lua:3466-3480`).
pub(in crate::calc) fn movement_while_using(
    b: &mut Breakdowns,
    base: f64,
    (inc, more): (f64, f64),
    percent: f64,
) {
    b.set(
        "MovementSpeedWhileUsingSkill",
        vec![
            "Minimum Movement Speed while using this skill".to_owned(),
            "^8(This is the lowest movement speed you will reach while using this skill,"
                .to_owned(),
            "^8subject to acceleration and deceleration)".to_owned(),
            String::new(),
            format!(
                "{}% ^8(movement speed penalty from using skill)",
                d(100.0 - base * 100.0)
            ),
            format!(
                "x {}) ^8(increased/reduced penalty)",
                f(1.0 + inc / 100.0, 2)
            ),
            format!("x {}) ^8(more/less penalty)", f(more, 2)),
            format!("= {}% ^8(movement speed penalty)", f(100.0 - percent, 1)),
            String::new(),
            format!(
                "100% - {}% ^8(100 - movement speed penalty)",
                f(100.0 - percent, 1)
            ),
            format!("= {}% ^8(movement speed while casting)", f(percent, 1)),
        ],
    );
}
