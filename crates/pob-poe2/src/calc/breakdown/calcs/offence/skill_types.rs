//! Stats of skill types: movement while using the skill, areas, and other skill stats
//! (`CalcOffence.lua:700-830` and `1563-2140`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{AreaBreakpoints, Breakdowns, MultiChain, area};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::scaled;
use crate::calc::output::CalcOutput;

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

/// One area of a skill: its modifier names, base radius, and output names.
pub(in crate::calc) struct Area {
    /// `AreaOfEffectPrimary`, `AreaOfEffectSecondary`, or `AreaOfEffectTertiary`.
    pub names: [String; 2],
    pub base_radius: f64,
    /// Output of the radius, such as `AreaOfEffectRadiusSecondary`.
    pub output: String,
    /// Output of the area modifier.
    pub mod_output: String,
    /// Whether upstream shows the breakpoints of the radius.
    pub breakpoints: bool,
}

/// `breakdown.AreaOfEffectRadius*` (`breakdown.area`) of the areas of a skill, and
/// `breakdown.AreaOfEffectMod` (`CalcOffence.lua:707-827`).
pub(in crate::calc) fn areas(
    b: &mut Breakdowns,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    areas: &[Area],
    radius_mod: f64,
    out: &CalcOutput,
) {
    for area_kind in areas {
        let names: Vec<&str> = area_kind.names.iter().map(String::as_str).collect();
        let (Some(total), Some(area_mod)) = (
            out.number(&area_kind.output),
            out.number(&area_kind.mod_output),
        ) else {
            continue;
        };
        let inc = 1.0 + db.sum(ModType::Inc, &names, cfg) / 100.0;
        let more = db.more(&names, cfg);
        let points = area_kind
            .breakpoints
            .then(|| radius_breakpoints(area_kind.base_radius, (inc, more), radius_mod))
            .flatten();
        let mut breakdown = area(
            "",
            (area_kind.base_radius, area_mod, total),
            points,
            Some(radius_mod),
        );
        // Upstream inserts no line for a missing label.
        breakdown.lines.remove(0);
        b.set_breakdown(area_kind.output.clone(), breakdown);
    }
    let Some(area_mod) = out.number("AreaOfEffectMod") else {
        return;
    };
    let mut lines = Vec::new();
    if ne(area_mod, 1.0) {
        let chain = MultiChain::default();
        let inc = db.sum(ModType::Inc, &["AreaOfEffect"], cfg);
        let more = db.more(&["AreaOfEffect"], cfg);
        scaled(chain, inc, more)
            .total(format!("= {}", f(area_mod, 2)))
            .write(&mut lines);
    }
    b.set("AreaOfEffectMod", lines);
}

/// `calcAreaMod`.
fn area_mod(inc: f64, more: f64) -> f64 {
    let base = (inc * 100.0).round();
    let last = (more.max(0.0) * 100.0).round();
    let product = base * last / 100.0;
    let percent = if product >= 0.0 {
        product.floor()
    } else {
        product.ceil()
    };
    percent.max(0.0) / 100.0
}

/// `calcRadius`.
fn radius(base: f64, area_mod: f64, radius_mod: f64) -> f64 {
    let percent = ((100.0 * area_mod.sqrt()).floor() * radius_mod).floor();
    (base * percent / 100.0).floor()
}

/// The steps of increased and more area that change the radius (`calcRadiusBreakpoints`).
fn radius_breakpoints(
    base: f64,
    (inc, more): (f64, f64),
    radius_mod: f64,
) -> Option<AreaBreakpoints> {
    let current = radius(base, area_mod(inc, more), radius_mod);
    if current <= 0.0 {
        return None;
    }
    let step = |change: &dyn Fn(f64) -> f64, grows: bool| {
        (1..=10_000)
            .map(f64::from)
            .find(|points| {
                let next = radius(base, change(*points / 100.0), radius_mod);
                if grows {
                    next > current
                } else {
                    next < current
                }
            })
            .unwrap_or(f64::INFINITY)
    };
    Some(AreaBreakpoints {
        inc: step(&|points| area_mod(inc + points, more), true),
        red: step(&|points| area_mod(inc - points, more), false),
        more: step(&|points| area_mod(inc, more * (1.0 + points)), true),
        less: step(&|points| area_mod(inc, more * (1.0 - points)), false),
    })
}
