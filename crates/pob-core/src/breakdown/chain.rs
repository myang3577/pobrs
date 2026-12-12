//! Breakdown texts that both games make the same way (`CalcBreakdown.lua`).

use super::CalcBreakdown;
use super::lua_format::{d, f, g, ne};
use crate::mod_db::{EvalConfig, ModStore, ModType};

/// A value times some factors (`breakdown.multiChain`).
#[derive(Debug, Clone, Default)]
pub struct MultiChain {
    /// Line before the chain.
    pub label: Option<String>,
    /// Text and value of the base.
    pub base: Option<(String, f64)>,
    /// Text and value of each factor. A factor of 1 does not show.
    pub factors: Vec<(String, f64)>,
    /// Last line. Without it, the chain shows its product.
    pub total: Option<String>,
    /// Whether the product does not show.
    pub no_total: bool,
}

impl MultiChain {
    /// A chain from `base`.
    #[must_use]
    pub fn new(base: Option<(String, f64)>) -> Self {
        Self {
            base,
            ..Self::default()
        }
    }

    /// Adds a factor.
    #[must_use]
    pub fn factor(mut self, text: String, value: f64) -> Self {
        self.factors.push((text, value));
        self
    }

    /// Adds the increased/reduced and more/less factors.
    #[must_use]
    pub fn modifiers(self, inc: f64, more: f64) -> Self {
        let increased = 1.0 + inc / 100.0;
        self.factor(
            format!("{} ^8(increased/reduced)", f(increased, 2)),
            increased,
        )
        .factor(format!("{} ^8(more/less)", f(more, 2)), more)
    }

    /// Sets the last line.
    #[must_use]
    pub fn total(mut self, total: String) -> Self {
        self.total = Some(total);
        self
    }

    /// Sets the line before the chain.
    #[must_use]
    pub fn label(mut self, label: &str) -> Self {
        self.label = Some(label.to_owned());
        self
    }

    /// Adds the lines of the chain to `out`, and gives the number of factors that show.
    pub fn write(self, out: &mut Vec<String>) -> usize {
        let base = self.base.as_ref().map(|(_, value)| *value);
        let mut multiplier = 1.0;
        let mut lines = 0;
        if let Some(label) = self.label {
            out.push(label);
        }
        if let Some((text, _)) = self.base {
            out.push(text);
        }
        if base != Some(0.0) {
            for (text, value) in self.factors {
                if ne(value, 1.0) {
                    multiplier *= value;
                    out.push(format!("x {text}"));
                    lines += 1;
                }
            }
        }
        if let Some(total) = self.total {
            out.push(total);
        } else if (!self.no_total && lines > 0 && base.is_some()) || (lines > 1 && base.is_none()) {
            out.push(format!("= {}", f(multiplier * base.unwrap_or(1.0), 2)));
        }
        lines
    }
}

/// Base, increased, and more modifiers of `names` (`breakdown.simple`). `None` when they do not
/// change the base.
#[must_use]
pub fn simple(
    db: &dyn ModStore,
    extra_base: f64,
    cfg: &EvalConfig,
    total: f64,
    names: &[&str],
) -> Option<Vec<String>> {
    let base = db.sum(ModType::Base, names.get(..1)?, cfg);
    if base + extra_base == 0.0 {
        return None;
    }
    let inc = db.sum(ModType::Inc, names, cfg);
    let more = db.more(names, cfg);
    if inc == 0.0 && !ne(more, 1.0) && (base == 0.0 || extra_base == 0.0) {
        return None;
    }
    let mut out = vec![if base != 0.0 && extra_base != 0.0 {
        format!("({} + {}) ^8(base)", g(extra_base), g(base))
    } else {
        format!("{} ^8(base)", g(base + extra_base))
    }];
    if inc != 0.0 {
        out.push(format!(
            "x {} ^8(increased/reduced)",
            f(1.0 + inc / 100.0, 2)
        ));
    }
    if ne(more, 1.0) {
        out.push(format!("x {} ^8(more/less)", f(more, 2)));
    }
    out.push(format!("= {}", g(total)));
    Some(out)
}

/// Breakpoints of an area of effect: increased, more, reduced, and less.
#[derive(Debug, Clone, Copy)]
pub struct AreaBreakpoints {
    /// Increased area for the next 0.1 metre.
    pub inc: f64,
    /// More area for the next 0.1 metre.
    pub more: f64,
    /// Reduced area for the previous 0.1 metre.
    pub red: f64,
    /// Less area for the previous 0.1 metre.
    pub less: f64,
}

/// The radius of an area (`breakdown.area`), with the radius for upstream's picture. Radii are in
/// tenths of a metre.
#[must_use]
pub fn area(
    label: &str,
    (base, area_mod, total): (f64, f64, f64),
    breakpoints: Option<AreaBreakpoints>,
    radius_mod: Option<f64>,
) -> CalcBreakdown {
    let mut out = vec![label.to_owned()];
    if ne(base, total) {
        out.push(format!("{}m ^8(base radius)", f(base / 10.0, 1)));
        out.push(format!(
            "x {} ^8(square root of area of effect modifier)",
            f((100.0 * area_mod.sqrt()).floor() / 100.0, 2)
        ));
        if let Some(radius_mod) = radius_mod.filter(|value| ne(*value, 1.0)) {
            out.push(format!("x {} ^8(final radius modifier)", f(radius_mod, 2)));
        }
        out.push(format!("= {}m", f(total / 10.0, 1)));
    }
    if let Some(points) = breakpoints {
        out.push(format!(
            "^8Next 0.1m breakpoint: {}% increased AoE / a {}% more AoE multiplier",
            d(points.inc),
            d(points.more)
        ));
        out.push(format!(
            "^8Previous 0.1m breakpoint: {}% reduced AoE / a {}% less AoE multiplier",
            d(points.red),
            d(points.less)
        ));
    }
    CalcBreakdown {
        lines: out,
        tables: Vec::new(),
        radius: Some(total),
        mods: Vec::new(),
    }
}

/// Damage over time (`breakdown.dot`).
#[must_use]
pub fn dot(
    base: f64,
    (inc, more, mult): (f64, f64, f64),
    rest: [f64; 3],
    total: f64,
) -> MultiChain {
    let [rate, aura, eff_mult] = rest;
    MultiChain::new(Some((
        format!("{} ^8(base damage per second)", f(base, 1)),
        base,
    )))
    .factor(
        format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
        1.0 + inc / 100.0,
    )
    .factor(format!("{} ^8(more/less)", f(more, 2)), more)
    .factor(
        format!("{} ^8(multiplier)", f(1.0 + mult / 100.0, 2)),
        1.0 + mult / 100.0,
    )
    .factor(format!("{} ^8(rate modifier)", f(rate, 2)), rate)
    .factor(format!("{} ^8(aura effect modifier)", f(aura, 3)), aura)
    .factor(
        format!("{} ^8(effective DPS modifier)", f(eff_mult, 3)),
        eff_mult,
    )
    .total(format!("= {} ^8per second", f(total, 1)))
}

/// The weighted `DoT` multiplier of hits and critical hits (`breakdown.critDot`).
#[must_use]
pub fn crit_dot(
    (dot_multi, crit_multi): (f64, f64),
    (dot_chance, crit_chance): (f64, f64),
) -> Vec<String> {
    let mut out = Vec::new();
    if dot_chance > 0.0 {
        out.push("Contribution from Non-crits:".to_owned());
        out.push(format!(
            "{} ^8(dot multiplier for non-crits)",
            f(dot_multi, 2)
        ));
        out.push(format!(
            "x {} ^8(portion of instances created by non-crits)",
            f(dot_chance, 4)
        ));
        out.push(format!("= {}", f(dot_multi * dot_chance, 2)));
    }
    if crit_chance > 0.0 {
        out.push("Contribution from Crits:".to_owned());
        out.push(format!("{} ^8(dot multiplier for crits)", f(crit_multi, 2)));
        out.push(format!(
            "x {} ^8(portion of instances created by crits)",
            f(crit_chance, 4)
        ));
        out.push(format!("= {}", f(crit_multi * crit_chance, 2)));
    }
    if dot_chance > 0.0 && crit_chance > 0.0 && ne(dot_multi, crit_multi) {
        out.push("Effective DoT Multiplier:".to_owned());
        out.push(format!(
            "{} + {}",
            f(dot_multi * dot_chance, 2),
            f(crit_multi * crit_chance, 2)
        ));
        out.push(format!(
            "= {}",
            f(dot_multi * dot_chance + crit_multi * crit_chance, 2)
        ));
    }
    out
}
