//! Area of effect radii and modifier (`CalcOffence.lua` `calcAreaOfEffect` and
//! `setMoltenStrikeTertiaryRadiusBreakdown`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{
    AreaBreakpoints, BreakdownTable, Breakdowns, CalcBreakdown, MultiChain, area,
};

/// `breakdown.area` of `name`. Without a label, the breakdown has no label line.
pub(in crate::calc) fn radius(
    b: &mut Breakdowns,
    name: &str,
    label: Option<&str>,
    (base, area_mod, total): (f64, f64, f64),
    (breakpoints, radius_mod): (Option<AreaBreakpoints>, f64),
) {
    let mut breakdown = area(
        label.unwrap_or_default(),
        (base, area_mod, total),
        breakpoints,
        Some(radius_mod),
    );
    if label.is_none() {
        breakdown.lines.remove(0);
    }
    b.set_breakdown(name, breakdown);
}

/// `breakdown.AreaOfEffectMod` (`CalcOffence.lua:482-489`).
pub(in crate::calc) fn area_mod(b: &mut Breakdowns, (inc, more): (f64, f64), area_mod: f64) {
    let mut lines = Vec::new();
    if ne(area_mod, 1.0) {
        MultiChain::new(None)
            .factor(
                format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
                1.0 + inc / 100.0,
            )
            .factor(format!("{} ^8(more/less)", f(more, 2)), more)
            .total(format!("= {}", f(area_mod, 2)))
            .write(&mut lines);
    }
    b.set("AreaOfEffectMod", lines);
}

/// The tertiary radius of Molten Strike, and the modifiers that change it.
pub(in crate::calc) struct MoltenRadius {
    pub deadzone: f64,
    pub base: f64,
    pub area_mod: f64,
    pub speed_mod: f64,
    pub radius: f64,
    /// Increased and more area, then increased and more projectile speed, that reach the next
    /// radius, then those that reach the previous radius.
    pub breakpoints: Option<[f64; 8]>,
}

/// `breakdown.AreaOfEffectRadiusTertiary` of Molten Strike (`CalcOffence.lua:235-302`).
pub(in crate::calc) fn molten_tertiary(
    b: &mut Breakdowns,
    label: Option<&str>,
    molten: &MoltenRadius,
) {
    let mut lines: Vec<String> = label.map(str::to_owned).into_iter().collect();
    lines.push(" = (sqrt(R*R*a - r*r*(a-1)) - r) * s + r".to_owned());
    lines.push(format!(" = {}", d(molten.radius)));
    if let Some(points) = molten.breakpoints {
        let [
            inc,
            more,
            inc_speed,
            more_speed,
            red,
            less,
            red_speed,
            less_speed,
        ] = points.map(d);
        lines.push(format!(
            "^8Next AoE breakpoint: {inc}% increased or {more}% more"
        ));
        lines.push(format!(
            "^8Next Proj. Speed breakpoint: {inc_speed}% increased or {more_speed}% more"
        ));
        lines.push(format!(
            "^8Previous AoE breakpoint: {red}% increased or {less}% more"
        ));
        lines.push(format!(
            "^8Previous Proj. Speed breakpoint: {red_speed}% increased or {less_speed}% more"
        ));
    }
    let mut table = BreakdownTable::new(&["Variable", "Value", "Description"]);
    table.label = Some("Inputs".to_owned());
    table.rows = vec![
        row("r", d(molten.deadzone), "fixed deadzone radius"),
        row("R", d(molten.base), "base outer radius"),
        row(
            "a",
            f(molten.area_mod, 2),
            "net AoE multiplier (scales area)",
        ),
        row(
            "s",
            f(molten.speed_mod, 2),
            "net projectile speed multiplier (scales range)",
        ),
    ];
    b.set_breakdown(
        "AreaOfEffectRadiusTertiary",
        CalcBreakdown {
            lines,
            tables: vec![table],
            radius: Some(molten.radius),
        },
    );
}

fn row(name: &str, value: String, description: &str) -> Vec<String> {
    vec![name.to_owned(), value, description.to_owned()]
}

/// Tertiary radii of a skill whose base radius is random (`CalcOffence.lua:416-462`).
pub(in crate::calc) struct RandomRadius {
    pub area_mod: f64,
    pub radius_mod: f64,
    /// Each base radius with its share of the occurrences in percent and its radius.
    pub radii: Vec<(f64, f64, f64)>,
    /// The closest breakpoints: increased, more, reduced, and less.
    pub breakpoints: [f64; 4],
    pub average: f64,
}

/// `breakdown.AreaOfEffectRadiusTertiary` of a skill whose base radius is random.
pub(in crate::calc) fn random_tertiary(
    b: &mut Breakdowns,
    label: Option<&str>,
    random: &RandomRadius,
) {
    let mut lines: Vec<String> = label.map(str::to_owned).into_iter().collect();
    lines.push(format!(
        "R ^8(base radius)^7 x {} ^8(square root of area of effect modifier)",
        f((100.0 * random.area_mod.sqrt()).floor() / 100.0, 2)
    ));
    if ne(random.radius_mod, 1.0) {
        lines.push(format!(
            "x {} ^8(final radius modifier)",
            f(random.radius_mod, 2)
        ));
    }
    for (base, share, radius) in &random.radii {
        lines.push(format!(
            "{}% ^8chance of^7 {}m ^8base radius resulting in^7 {}m ^8final radius",
            f(*share, 1),
            f(base / 10.0, 1),
            f(radius / 10.0, 1)
        ));
    }
    let [inc, more, red, less] = random.breakpoints.map(d);
    lines.push(format!(
        "^8Next closest 0.1m breakpoint: {inc}% increased AoE / a {more}% more AoE multiplier"
    ));
    lines.push(format!(
        "^8Previous closest 0.1m breakpoint: {red}% reduced AoE / a {less}% less AoE multiplier"
    ));
    lines.push(format!(
        "On average, the radius is {}m",
        f(random.average / 10.0, 2)
    ));
    b.set("AreaOfEffectRadiusTertiary", lines);
}
