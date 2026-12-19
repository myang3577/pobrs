//! Damage in player versus player combat: the scaling of a hit and its breakdown, which both
//! games share (`CalcOffence.lua`, "Calculate `PvP` values", and `CalcDefence.lua`, "pvp").

use super::lua_format::{f, g, ne};

/// The exponent and the divisor of the scaling of a damage group (`PvpNonElemental1` and
/// `PvpNonElemental2`, or `PvpElemental1` and `PvpElemental2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PvpGroup {
    /// The exponent of the damage of a time unit.
    pub exponent: f64,
    /// The damage of a time unit.
    pub divisor: f64,
}

/// The scaling constants of physical and chaos damage, and of elemental damage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PvpScaling {
    /// Scaling of physical and chaos damage.
    pub non_elemental: PvpGroup,
    /// Scaling of elemental damage.
    pub elemental: PvpGroup,
}

/// A hit of `damage` each `time` seconds after the scaling. `non_elemental` is the share of
/// physical and chaos damage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PvpHit {
    /// The damage of the hit before the scaling.
    pub damage: f64,
    /// The time of a use in seconds.
    pub time: f64,
    /// The share of physical and chaos damage.
    pub non_elemental: f64,
    /// The scaled damage of the physical and chaos share, and of the elemental share.
    pub portions: [f64; 2],
    /// The damage multiplier of player versus player combat.
    pub multiplier: f64,
    /// `(portions[0] + portions[1]) * multiplier`.
    pub total: f64,
}

impl PvpScaling {
    /// Scales `damage` each `time` seconds, then applies `multiplier`.
    #[must_use]
    pub fn hit(&self, damage: f64, time: f64, non_elemental: f64, multiplier: f64) -> PvpHit {
        let portion = |group: PvpGroup, share: f64| {
            (damage / time / group.divisor).powf(group.exponent) * time * group.divisor * share
        };
        let portions = [
            portion(self.non_elemental, non_elemental),
            portion(self.elemental, 1.0 - non_elemental),
        ];
        PvpHit {
            damage,
            time,
            non_elemental,
            portions,
            multiplier,
            total: (portions[0] + portions[1]) * multiplier,
        }
    }

    /// The breakdown of `hit`, such as `breakdown.PvpAverageHit`, with its total `total`.
    #[must_use]
    pub fn breakdown(&self, hit: &PvpHit, total: f64) -> Vec<String> {
        let (non_elemental, elemental) = (hit.non_elemental, 1.0 - hit.non_elemental);
        let both = non_elemental > 0.0 && elemental > 0.0;
        let mut lines = vec![
            format!(
                "Pvp Formula is (D/(T*M))^E*T*{}, where D is the damage, T is the time taken,",
                if both { "M*P" } else { "M" }
            ),
            format!(
                " M is the multiplier{}",
                if both {
                    ", E is the exponent and P is the percentage of that type (ele or non ele)"
                } else {
                    " and E is the exponent"
                }
            ),
        ];
        let [ne_portion, el_portion] = hit.portions;
        if both {
            lines.extend(self.both_portions(hit));
        } else if elemental <= 0.0 {
            lines.extend(one_portion(hit, self.non_elemental, ne_portion, "non-ele"));
        } else if non_elemental <= 0.0 {
            lines.extend(one_portion(hit, self.elemental, el_portion, "ele"));
        }
        lines.push(format!("= {}", f(total, 1)));
        lines
    }

    /// The lines of a hit with physical or chaos damage and elemental damage.
    fn both_portions(&self, hit: &PvpHit) -> Vec<String> {
        let (ne_group, el_group) = (self.non_elemental, self.elemental);
        let [ne_portion, el_portion] = hit.portions;
        let mut lines = vec![format!(
            "(M= {} for ele and {} for non-ele)(E= {} for ele and {} for non-ele)",
            f(el_group.divisor, 1),
            f(ne_group.divisor, 1),
            f(el_group.exponent, 2),
            f(ne_group.exponent, 2)
        )];
        let shares = [hit.non_elemental, 1.0 - hit.non_elemental];
        for ((group, share), portion) in [ne_group, el_group]
            .into_iter()
            .zip(shares)
            .zip(hit.portions)
        {
            let share = f(share, 2);
            lines.push(format!(
                "{} * {share} = {}",
                formula(hit, group),
                f(portion, 1)
            ));
        }
        let multiplied = ne(hit.multiplier, 1.0);
        lines.push(format!(
            "(portionNonElemental + portionElemental){}",
            if multiplied { " * PvP multiplier" } else { " " }
        ));
        let sum = format!("{} + {}", f(ne_portion, 1), f(el_portion, 1));
        lines.push(if multiplied {
            format!("({sum}) * {}", g(hit.multiplier))
        } else {
            sum
        });
        lines
    }
}

/// `(D / (T * M)) ^ E * T * M` of the hit with the constants of `group`.
fn formula(hit: &PvpHit, group: PvpGroup) -> String {
    format!(
        "({} / ({} * {})) ^ {} * {} * {}",
        f(hit.damage, 1),
        f(hit.time, 2),
        f(group.divisor, 1),
        f(group.exponent, 2),
        f(hit.time, 2),
        f(group.divisor, 1)
    )
}

/// The lines of a hit with only one damage group, `kind` (`non-ele` or `ele`).
fn one_portion(hit: &PvpHit, group: PvpGroup, portion: f64, kind: &str) -> Vec<String> {
    let mut lines = vec![
        format!(
            "(M= {} for {kind})(E= {} for {kind})",
            f(group.divisor, 1),
            f(group.exponent, 2)
        ),
        format!("{} = {}", formula(hit, group), f(portion, 1)),
    ];
    if ne(hit.multiplier, 1.0) {
        let name = if kind == "ele" {
            "portionElemental"
        } else {
            "portionNonElemental"
        };
        lines.push(format!(
            "{} * {} ^8({name} * PvP multiplier)",
            f(portion, 1),
            g(hit.multiplier)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{PvpGroup, PvpScaling};

    /// The constants of both games.
    const SCALING: PvpScaling = PvpScaling {
        non_elemental: PvpGroup {
            exponent: 0.57,
            divisor: 90.0,
        },
        elemental: PvpGroup {
            exponent: 0.55,
            divisor: 150.0,
        },
    };

    #[test]
    fn a_fire_hit_scales_with_the_elemental_constants() {
        // Upstream: level 1 Fireball of PoE 1 with `multiplierPvpTvalueOverride` 1000 hits for
        // 11.7875 and has `PvpAverageHit` 25.919167289267, after its PvP damage multiplier of
        // -30%.
        let hit = SCALING.hit(11.7875, 1.0, 0.0, 0.7);
        assert!(
            (hit.total - 25.919_167_289_267).abs() < 1e-9,
            "{}",
            hit.total
        );
        assert_eq!(
            SCALING.breakdown(&hit, hit.total),
            [
                "Pvp Formula is (D/(T*M))^E*T*M, where D is the damage, T is the time taken,",
                " M is the multiplier and E is the exponent",
                "(M= 150.0 for ele)(E= 0.55 for ele)",
                "(11.8 / (1.00 * 150.0)) ^ 0.55 * 1.00 * 150.0 = 37.0",
                "37.0 * 0.7 ^8(portionElemental * PvP multiplier)",
                "= 25.9",
            ]
        );
    }

    #[test]
    fn a_mixed_hit_shows_both_portions() {
        // Upstream PoE 2: the default enemy hit of 2958.0145 damage, of which 812.96425 is
        // physical and 391.79 chaos, each 0.7 seconds, with `enemyMultiplierPvpDamage` 50.
        let non_elemental = (812.964_25 + 391.79) / 2_958.014_5;
        let hit = SCALING.hit(2_958.014_5, 0.7, non_elemental, 0.5);
        assert!((hit.total - 310.259_333).abs() < 1e-6, "{}", hit.total);
        assert_eq!(
            SCALING.breakdown(&hit, hit.total),
            [
                "Pvp Formula is (D/(T*M))^E*T*M*P, where D is the damage, T is the time taken,",
                " M is the multiplier, E is the exponent and P is the percentage of that type (ele or non ele)",
                "(M= 150.0 for ele and 90.0 for non-ele)(E= 0.55 for ele and 0.57 for non-ele)",
                "(2,958.0 / (0.70 * 90.0)) ^ 0.57 * 0.70 * 90.0 * 0.41 = 230.2",
                "(2,958.0 / (0.70 * 150.0)) ^ 0.55 * 0.70 * 150.0 * 0.59 = 390.3",
                "(portionNonElemental + portionElemental) * PvP multiplier",
                "(230.2 + 390.3) * 0.5",
                "= 310.3",
            ]
        );
    }
}
