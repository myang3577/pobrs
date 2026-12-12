//! Impale (`CalcOffence.lua:5647-5698`, `:6210-6268`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, g, ne};

/// The steps of the damage multiplier of the impales of a pass.
pub(in crate::calc) struct ImpaleSteps {
    /// Multiplier of the stored damage.
    pub effect: f64,
    /// Stored damage of one impale, as a fraction.
    pub stored: f64,
    pub stacks: f64,
    /// Chance of a hit to impale, from 0 to 1.
    pub chance: f64,
    /// Physical damage reduction of the enemy against impales, in percent.
    pub resist: f64,
    /// Damage taken modifier of the enemy.
    pub taken: f64,
    /// Damage multiplier of the impales.
    pub modifier: f64,
}

/// `breakdown.ImpaleStoredDamage` and `breakdown.ImpaleModifier` of a pass.
pub(in crate::calc) fn modifier(b: &mut Breakdowns, steps: &ImpaleSteps) {
    b.set(
        "ImpaleStoredDamage",
        vec![
            "10% ^8(base value)".to_owned(),
            format!("x {} ^8(increased effectiveness)", f(steps.effect, 2)),
            format!("= {}%", f(steps.stored * 100.0, 1)),
        ],
    );
    let mut lines = vec![
        format!(
            "{} ^8(number of stacks, can be overridden in the Configuration tab)",
            d(steps.stacks)
        ),
        format!("x {} ^8(stored damage)", f(steps.stored, 3)),
        format!("x {} ^8(impale chance)", f(steps.chance, 2)),
        format!(
            "x {} ^8(impale enemy physical damage reduction)",
            f(1.0 - steps.resist / 100.0, 2)
        ),
    ];
    if ne(steps.taken, 1.0) {
        lines.push(format!(
            "x {} ^8(impale enemy damage taken)",
            f(steps.taken, 2)
        ));
    }
    lines.push(format!(
        "= {} ^8(impale damage multiplier)",
        f(steps.modifier, 3)
    ));
    b.set("ImpaleModifier", lines);
}

/// The values of one weapon of the damage of impales: the physical hit, the chance to hit, and the
/// damage multiplier of the impales.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct ImpaleHand {
    pub stored_hit: f64,
    pub hit_chance: f64,
    pub modifier: f64,
}

impl ImpaleHand {
    /// The damage that a hit adds to the impales.
    #[must_use]
    pub(in crate::calc) fn damage(&self, dps_multiplier: f64) -> f64 {
        self.stored_hit * (self.modifier - 1.0) * self.hit_chance / 100.0 * dps_multiplier
    }
}

/// The values of the damage of impales.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) enum ImpaleHands {
    /// The values of the skill.
    One(ImpaleHand),
    /// The values of each weapon of a skill that hits with both at once.
    Both([ImpaleHand; 2]),
}

/// The steps of the damage per second of impales.
pub(in crate::calc) struct ImpaleDps {
    pub hands: ImpaleHands,
    /// Hits per second and its text, when the skill does not show the average damage.
    pub rate: Option<(f64, &'static str)>,
    pub dps_multiplier: f64,
    pub quantity: f64,
    /// Whether impales have no duration.
    pub no_duration: bool,
    pub total: f64,
}

/// `breakdown.ImpaleDPS`.
pub(in crate::calc) fn dps(b: &mut Breakdowns, steps: &ImpaleDps) {
    let mut lines = Vec::new();
    match steps.hands {
        ImpaleHands::One(hand) => {
            lines.push(format!(
                "{} ^8(average physical hit before mitigation)",
                f(hand.stored_hit, 2)
            ));
            lines.push(format!(
                "x {} ^8(chance to hit)",
                f(hand.hit_chance / 100.0, 2)
            ));
            lines.push(format!(
                "x {} ^8(impale damage multiplier)",
                f(hand.modifier - 1.0, 2)
            ));
        }
        ImpaleHands::Both(hands) => both_hands(&mut lines, hands, steps.dps_multiplier),
    }
    if let Some((rate, text)) = steps.rate {
        lines.push(format!("x {} ^8({text})", f(rate, 2)));
    }
    if ne(steps.dps_multiplier, 1.0) {
        lines.push(format!(
            "x {} ^8(dps multiplier for this skill)",
            g(steps.dps_multiplier)
        ));
    }
    if steps.quantity > 1.0 {
        lines.push(format!(
            "x {} ^8(quantity multiplier for this skill)",
            g(steps.quantity)
        ));
    }
    if steps.no_duration {
        lines.push("x 0 ^8(no Impale Duration)".to_owned());
    }
    lines.push(format!("= {}", f(steps.total, 1)));
    b.set("ImpaleDPS", lines);
}

/// The damage of the impales of each weapon of a skill that hits with both at once.
fn both_hands(lines: &mut Vec<String>, hands: [ImpaleHand; 2], dps_multiplier: f64) {
    let [main, off] = hands;
    for (title, short, hand, newline) in
        [("Main Hand", "MH", main, "\n"), ("Off Hand", "OH", off, "")]
    {
        lines.push(format!("{title}:"));
        lines.push(format!(
            "{} ^8({short} average physical hit before mitigation)",
            f(hand.stored_hit, 2)
        ));
        lines.push(format!(
            "x {} ^8({short} chance to hit)",
            f(hand.hit_chance / 100.0, 2)
        ));
        lines.push(format!(
            "x {} ^8({short} impale damage multiplier){newline}",
            f(hand.modifier - 1.0, 2)
        ));
        lines.push(format!("= {}", f(hand.damage(dps_multiplier), 2)));
    }
    lines.push("Combined total:".to_owned());
    lines.push(format!(
        "{} + {}",
        f(main.damage(dps_multiplier), 2),
        f(off.damage(dps_multiplier), 2)
    ));
}
