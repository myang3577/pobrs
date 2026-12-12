//! Costs of a skill and its costs per second (`CalcOffence.lua:1866-1899`, `:5965-6013`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, g, ne};

/// What upstream's `breakdown[costName]` reads.
pub(in crate::calc) struct CostSteps<'a> {
    /// `mana`, `life/s`, and so on.
    pub text: &'a str,
    pub upfront: bool,
    pub percent: bool,
    pub base: f64,
    /// Multiplier of the support gems.
    pub mult: f64,
    pub no_mult: f64,
    /// Share of the mana cost that converts to this cost.
    pub conversion: Option<f64>,
    pub inc: f64,
    pub more_cost: f64,
    pub more_type: f64,
    pub efficiency: f64,
    pub total: f64,
    /// Share of the mana cost that life pays.
    pub hybrid_life: Option<f64>,
    pub cost: f64,
}

/// `breakdown[costName]` (`CalcOffence.lua:1866-1899`).
pub(in crate::calc) fn cost(b: &mut Breakdowns, name: &str, steps: &CostSteps<'_>) {
    let percent = if steps.percent { "%" } else { "" };
    let text = steps.text;
    let mut lines = vec![format!(
        "{}{percent} ^8(base {text} cost)",
        f(steps.base, 2)
    )];
    if ne(steps.mult, 1.0) {
        lines.push(format!("x {} ^8(cost multiplier)", f(steps.mult, 4)));
    }
    if steps.no_mult != 0.0 {
        lines.push(format!("+ {} ^8(additional {text} cost)", d(steps.no_mult)));
    }
    if let Some(conversion) = steps.conversion {
        lines.push(format!("x {} ^8(mana cost conversion)", f(conversion, 2)));
    }
    modifier_lines(&mut lines, steps);
    if let Some(hybrid) = steps.hybrid_life {
        lines.push(format!(
            "x {} ^8({}% paid for with life)",
            f(1.0 - hybrid, 2),
            d(hybrid * 100.0)
        ));
    }
    let total = if steps.upfront {
        d(steps.cost)
    } else {
        f(steps.cost, 2)
    };
    lines.push(format!("= {total}{percent}"));
    b.set(name, lines);
}

/// The modifiers of a cost and its flat cost.
fn modifier_lines(lines: &mut Vec<String>, steps: &CostSteps<'_>) {
    let text = steps.text;
    if steps.inc != 0.0 {
        lines.push(format!(
            "x {} ^8(increased/reduced {text} cost)",
            f(1.0 + steps.inc / 100.0, 2)
        ));
    }
    if ne(steps.more_cost, 1.0) {
        lines.push(format!("x {} ^8(more/less cost)", f(steps.more_cost, 2)));
    }
    if ne(steps.more_type, 1.0) {
        lines.push(format!(
            "x {} ^8(more/less {text} cost)",
            f(steps.more_type, 2)
        ));
    }
    if ne(steps.efficiency, 1.0) {
        lines.push(format!(
            "/ {} ^8({text} cost efficiency)",
            f(steps.efficiency, 2)
        ));
    }
    if steps.total != 0.0 {
        let sign = if steps.total >= 0.0 { "+" } else { "" };
        lines.push(format!("{sign}{} ^8(total {text} cost)", d(steps.total)));
    }
}

/// `breakdown[usedResource.."PerSecondCost"]` (`CalcOffence.lua:6002-6010`).
pub(in crate::calc) fn per_second(
    b: &mut Breakdowns,
    (resource, used): (&str, &str),
    (speed, kind): (f64, &str),
    refund: f64,
    total: f64,
) {
    let mut lines = b
        .get(&format!("{resource}Cost"))
        .map_or_else(Vec::new, |cost| cost.lines.clone());
    lines.pop();
    lines.push(format!("x {} ^8({kind} speed)", f(speed, 2)));
    if ne(refund, 1.0) {
        lines.push(format!("x {} ^8(refunded every second use)", g(refund)));
    }
    lines.push(format!("= {} per second", f(total, 2)));
    b.set(format!("{used}PerSecondCost"), lines);
}
