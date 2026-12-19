//! Ailments of a skill that hits with both weapons (`combineStat`, `CHANCE` and `CHANCE_AILMENT`
//! of `CalcOffence.lua:2107-2190`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::f;

/// The values of both weapons that `CHANCE_AILMENT` combines.
pub(in crate::calc) struct BestHand {
    /// Values of the main hand and of the off hand.
    pub values: (f64, f64),
    /// Share of the ailments that use the higher value, from 0 to 1.
    pub best: f64,
    pub total: f64,
}

/// The lines of `CHANCE_AILMENT` of `stat`. Without values of both weapons, the lines tell which
/// weapon inflicts the ailments.
pub(in crate::calc) fn chance_ailment(
    b: &mut Breakdowns,
    stat: &str,
    hands: Result<BestHand, bool>,
) {
    let lines = &mut b.entry(stat).lines;
    let hand = |main: bool| if main { "Main Hand" } else { "Off Hand" };
    let both = match hands {
        Ok(both) => both,
        Err(main) => {
            lines.push(format!("All ailment stacks comes from {}", hand(main)));
            return;
        }
    };
    let (main, off) = both.values;
    let (high, low) = (main.max(off), main.min(off));
    lines.push(String::new());
    lines.push(format!(
        "{}% of ailment stacks use maximum damage",
        f(both.best * 100.0, 2)
    ));
    lines.push(format!("Max Damage comes from {}", hand(main >= off)));
    lines.push(format!("= {}", f(high * both.best, 1)));
    if both.best < 1.0 {
        lines.push(format!(
            "{}% of ailment stacks use non-maximum damage",
            f((1.0 - both.best) * 100.0, 2)
        ));
        lines.push(format!("= {}", f(low * (1.0 - both.best), 1)));
    }
    lines.push(String::new());
    lines.push("Total:".to_owned());
    if both.best < 1.0 {
        lines.push(format!(
            "{} + {}",
            f(high * both.best, 1),
            f(low * (1.0 - both.best), 1)
        ));
    }
    lines.push(format!("= {}", f(both.total, 1)));
}

/// The values of both weapons that `CHANCE` combines.
pub(in crate::calc) struct ChanceHands {
    /// Values of the main hand and of the off hand.
    pub values: (f64, f64),
    /// Weights of the main hand and of the off hand.
    pub weights: (f64, f64),
    /// Whether the skill hits with both weapons at once.
    pub double_hits: bool,
    pub total: f64,
}

/// The lines of `CHANCE` of `stat`.
pub(in crate::calc) fn chance(b: &mut Breakdowns, stat: &str, hands: &ChanceHands) {
    let (main, off) = hands.values;
    let (main_weight, off_weight) = hands.weights;
    let (main_text, off_text) = if hands.double_hits {
        ("chance of main hand", "chance of  off hand")
    } else {
        (
            "portion of instances created by main hand",
            "portion of instances created by off hand",
        )
    };
    let lines = &mut b.entry(stat).lines;
    for (title, value, weight, text) in [
        ("Main Hand", main, main_weight, main_text),
        ("Off Hand", off, off_weight, off_text),
    ] {
        lines.push(format!("Contribution from {title}:"));
        lines.push(f(value, 1));
        lines.push(format!("x {} ^8({text})", f(weight, 3)));
        lines.push(format!("= {}", f(value * weight, 1)));
    }
    lines.push("Total:".to_owned());
    lines.push(format!(
        "{} + {}",
        f(main * main_weight, 1),
        f(off * off_weight, 1)
    ));
    lines.push(format!("= {}", f(hands.total, 1)));
}
