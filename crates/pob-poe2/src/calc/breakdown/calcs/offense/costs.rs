//! Costs of the skill (`CalcOffence.lua:2343-2545` and `6540-6584`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne};

/// The values of one cost.
pub(in crate::calc) struct CostParts {
    /// Output name, such as `ManaCost`.
    pub name: String,
    /// Resource in upstream's text, such as `mana`.
    pub text: String,
    pub percent: bool,
    pub upfront: bool,
    pub base: f64,
    /// Cost multiplier of the supports.
    pub mult: f64,
    /// Cost that the multiplier does not change.
    pub no_mult: f64,
    /// Share of the mana cost that this resource pays.
    pub conversion: f64,
    pub inc: f64,
    pub more_cost: f64,
    pub more_type: f64,
    pub efficiency: f64,
    /// Flat cost after the modifiers.
    pub total: f64,
    /// Share of a mana cost that life pays.
    pub paid_with_life: f64,
    pub value: f64,
}

/// `breakdown[costName]`.
pub(in crate::calc) fn write(b: &mut Breakdowns, cost: &CostParts) {
    let percent = if cost.percent { "%" } else { "" };
    let text = &cost.text;
    let mut lines = vec![format!("{}{percent} ^8(base {text} cost)", f(cost.base, 2))];
    if ne(cost.mult, 1.0) {
        lines.push(format!("x {} ^8(cost multiplier)", f(cost.mult, 4)));
    }
    if cost.no_mult != 0.0 {
        lines.push(format!("+ {} ^8(additional {text} cost)", d(cost.no_mult)));
    }
    if cost.conversion != 0.0 {
        lines.push(format!(
            "x {} ^8(mana cost conversion)",
            f(cost.conversion, 2)
        ));
    }
    if cost.inc != 0.0 {
        lines.push(format!(
            "x {} ^8(increased/reduced {text} cost)",
            f(1.0 + cost.inc / 100.0, 2)
        ));
    }
    if ne(cost.more_cost, 1.0) {
        lines.push(format!("x {} ^8(more/less cost)", f(cost.more_cost, 2)));
    }
    if ne(cost.more_type, 1.0) {
        lines.push(format!(
            "x {} ^8(more/less {text} cost)",
            f(cost.more_type, 2)
        ));
    }
    if ne(cost.efficiency, 1.0) {
        lines.push(format!(
            "/ {} ^8({text} cost efficiency)",
            f(cost.efficiency, 2)
        ));
    }
    final_lines(&mut lines, cost);
    b.set(cost.name.clone(), lines);
}

/// The flat cost, the share that life pays, and the total.
fn final_lines(lines: &mut Vec<String>, cost: &CostParts) {
    let (percent, text) = (if cost.percent { "%" } else { "" }, &cost.text);
    if cost.total != 0.0 {
        let sign = if cost.total >= 0.0 { "+" } else { "" };
        lines.push(format!("{sign}{} ^8(total {text} cost)", d(cost.total)));
    }
    if cost.paid_with_life > 0.0 {
        lines.push(format!(
            "x {} ^8({}% paid for with life)",
            f(1.0 - cost.paid_with_life, 2),
            d(cost.paid_with_life * 100.0)
        ));
    }
    let value = if cost.upfront {
        d(cost.value)
    } else {
        f(cost.value, 2)
    };
    lines.push(format!("= {value}{percent}"));
}

/// `breakdown[usedResource.."PerSecondCost"]`: the breakdown of the upfront cost without its
/// total, times the uses per second.
pub(in crate::calc) fn per_second(
    b: &mut Breakdowns,
    (resource, used): (&str, &str),
    (speed, kind): (f64, &str),
    total: f64,
) {
    let mut lines = b
        .get(&format!("{resource}Cost"))
        .map_or_default(|cost| cost.lines.clone());
    lines.pop();
    lines.push(format!("x {} ^8({kind} speed)", f(speed, 2)));
    lines.push(format!("= {} per second", f(total, 2)));
    b.set(format!("{used}PerSecondCost"), lines);
}
