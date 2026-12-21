//! Average hit, average damage, and damage per second (`CalcOffence.lua:4795-5125`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, g, ne};
use pob_core::mod_db::ModStore;

use crate::calc::damage::TYPES;
use crate::calc::offense::{HandResult, PassContext, is_fake_hit};
use crate::calc::output::CalcOutput;

/// `breakdown.AverageHit` and `breakdown.AverageDamage` of a pass.
pub(super) fn pass(b: &mut Breakdowns, ctx: &PassContext<'_>, hand: &HandResult, label: &str) {
    let (db, cfg) = (ctx.db, &hand.cfg);
    let chance = hand.crit_chance / 100.0;
    let crit_effect = 1.0 - chance + chance * hand.crit_multiplier;
    if ne(crit_effect, 1.0) && !is_fake_hit(cfg) {
        let hits = &hand.hits;
        let (mut hit_min, mut hit_max, mut crit_min, mut crit_max) = (0.0, 0.0, 0.0, 0.0);
        for index in 0..TYPES.len() {
            let (hit, crit) = (hits.mitigated_hit(index), hits.mitigated_crit(index));
            hit_min += hit.min;
            hit_max += hit.max;
            crit_min += crit.min;
            crit_max += crit.max;
        }
        let lucky = db.flag(&["LuckyHits"], cfg);
        let mut lines = Vec::new();
        if lucky {
            lines.push(format!(
                "(1/3) x {} + (2/3) x {} = {} ^8(average from non-crits)",
                d(hit_min),
                d(hit_max),
                f(hits.normal_mitigated, 1)
            ));
        }
        if lucky || db.flag(&["CritLucky"], cfg) {
            lines.push(format!(
                "(1/3) x {} + (2/3) x {} = {} ^8(average from crits)",
                d(crit_min),
                d(crit_max),
                f(hits.crit_mitigated, 1)
            ));
            lines.push(String::new());
        }
        lines.push(format!(
            "{} x (1 - {}) ^8(damage from non-crits)",
            f(hits.normal_mitigated, 1),
            f(chance, 4)
        ));
        lines.push(format!(
            "+ {} x {} ^8(damage from crits)",
            f(hits.crit_mitigated, 1),
            f(chance, 4)
        ));
        lines.push(format!("= {}", f(hand.average_hit, 1)));
        b.set("AverageHit", lines);
    }
    if hand.hit_chance < 100.0 {
        b.set(
            "AverageDamage",
            vec![
                format!("{label}:"),
                format!("{} ^8(average hit)", f(hand.average_hit, 1)),
                format!("x {} ^8(chance to hit)", f(hand.hit_chance / 100.0, 2)),
                format!("= {}", f(hand.average_damage, 1)),
            ],
        );
    }
}

/// `breakdown.AverageBurstDamage`, which the last pass writes (`CalcOffence.lua:4835-4853`).
pub(super) fn burst(b: &mut Breakdowns, hand: &HandResult, out: &CalcOutput, penalty: f64) {
    let total = out.number("AverageBurstDamage").unwrap_or(0.0);
    if total <= 0.0 {
        return;
    }
    let hits = out.number("AverageBurstHits").unwrap_or(1.0);
    let mut lines = vec![format!("{} ^8(average hit)", f(hand.average_hit, 1))];
    if hand.hit_chance < 100.0 {
        lines.push(format!(
            "x {} ^8(chance to hit)",
            f(hand.hit_chance / 100.0, 2)
        ));
    }
    if penalty < 1.0 {
        lines.push(format!("x {} ^8(number of repeats)", f(hits - 1.0, 2)));
        lines.push(format!("x {} ^8(repeat penalty)", f(penalty, 2)));
        lines.push(format!(
            "= {} ^8(repeat damage total)",
            f(total - hand.average_damage, 1)
        ));
        lines.push(String::new());
        lines.push(format!("+ {} ^8(first hit)", f(hand.average_hit, 1)));
        if hand.hit_chance < 100.0 {
            lines.push(format!(
                "x {} ^8(chance to hit)",
                f(hand.hit_chance / 100.0, 2)
            ));
        }
    } else {
        lines.push(format!("x {} ^8(number of hits)", f(hits, 2)));
    }
    lines.push(format!("= {} ^8(total burst damage)", f(total, 1)));
    b.set("AverageBurstDamage", lines);
}

/// `breakdown.TotalDPS` (`CalcOffence.lua:5071-5095`), and `breakdown.PvpTotalDPS` when the skill
/// has player versus player damage (`CalcOffence.lua:5096-5113`).
pub(super) fn total_dps(b: &mut Breakdowns, out: &CalcOutput, is_attack: bool, triggered: bool) {
    let number = |name: &str| out.number(name).unwrap_or(0.0);
    let label = if is_attack || triggered {
        "average damage"
    } else {
        "average hit"
    };
    let first = format!("{} ^8({label})", f(number("AverageDamage"), 1));
    let rates = dps_factors(out, is_attack, triggered);
    let total = format!("= {}", f(number("TotalDPS"), 1));
    b.set(
        "TotalDPS",
        [vec![first], rates.clone(), vec![total]].concat(),
    );
    if let Some(dps) = out.number("PvpTotalDPS") {
        let first = format!("{} ^8(average pvp hit)", f(number("PvpAverageDamage"), 1));
        let total = format!("= {}", f(dps, 1));
        b.set("PvpTotalDPS", [vec![first], rates, vec![total]].concat());
    }
}

/// The rate of the skill, and its DPS and quantity multipliers, which multiply its average damage.
fn dps_factors(out: &CalcOutput, is_attack: bool, triggered: bool) -> Vec<String> {
    let rate = out.number("HitSpeed").map_or_else(
        || {
            let kind = if is_attack {
                "attack"
            } else if triggered {
                "trigger"
            } else {
                "cast"
            };
            let speed = out.number("Speed").unwrap_or(0.0);
            format!("x {} ^8({kind} rate)", f(speed, 2))
        },
        |speed| format!("x {} ^8(hit rate)", f(speed, 2)),
    );
    let mut lines = vec![rate];
    let aftershock = out.number("AftershockEffect").unwrap_or(1.0);
    let mut multiplier = out.number("DpsMultiplier").unwrap_or(1.0);
    if ne(aftershock, 1.0) {
        let chance = out.number("AftershockChance").unwrap_or(0.0);
        lines.push(format!(
            "x {} ^8({}% Surpassing chance to cause an Aftershock)",
            f(aftershock, 2),
            d(chance),
        ));
        multiplier = (multiplier / aftershock * 10_000.0).round() / 10_000.0;
    }
    if ne(multiplier, 1.0) {
        lines.push(format!(
            "x {} ^8(DPS multiplier for this skill)",
            g(multiplier)
        ));
    }
    let quantity = out.number("QuantityMultiplier").unwrap_or(1.0);
    if quantity > 1.0 {
        lines.push(format!(
            "x {} ^8(quantity multiplier for this skill)",
            g(quantity)
        ));
    }
    lines
}

/// The parts of the cull threshold of a skill.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct CullParts {
    /// The cull and the critical cull, and whether an override sets them.
    pub regular: (f64, bool),
    pub critical: (f64, bool),
    /// Increased cull threshold.
    pub inc: f64,
    /// Rarity of the enemy: `Unique`, `Rare`, or `Normal`.
    pub rarity: &'static str,
    pub total: f64,
}

/// `globalBreakdown.CullingStrike` (`CalcOffence.lua:4249-4265`).
pub(in crate::calc) fn culling_strike(b: &mut Breakdowns, cull: &CullParts) {
    if cull.total <= 0.0 {
        return;
    }
    let (regular, regular_override) = cull.regular;
    let mut lines = vec![if regular_override {
        format!("{}% ^8(cull override)", d(regular))
    } else {
        format!(
            "{}% ^8(cull against {} enemy)",
            d(regular),
            cull.rarity.to_lowercase()
        )
    }];
    let (critical, critical_override) = cull.critical;
    if critical > 0.0 {
        lines.push(if critical_override {
            format!("{}% ^8(critical cull override)", d(critical))
        } else {
            format!(
                "{} ^8(critical cull against {} enemy)",
                d(critical),
                cull.rarity
            )
        });
    }
    lines.push(format!("x {} ^8(increased cull threshold)", f(cull.inc, 2)));
    lines.push(format!("= {}%", f(cull.total, 2)));
    b.set("CullingStrike", lines);
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, CullParts, culling_strike};

    #[test]
    fn culling_strike_shows_the_cull_and_the_critical_cull_against_the_enemy() {
        let mut b = Breakdowns::default();
        let mut cull = CullParts {
            regular: (0.0, false),
            critical: (0.0, false),
            inc: 1.0,
            rarity: "Rare",
            total: 0.0,
        };
        culling_strike(&mut b, &cull);
        assert!(b.get("CullingStrike").is_none());
        cull.critical = (9.5, false);
        cull.inc = 1.2;
        cull.total = 11.4;
        culling_strike(&mut b, &cull);
        assert_eq!(
            b.get("CullingStrike").map(|b| b.lines.clone()),
            Some(
                [
                    "0% ^8(cull against rare enemy)",
                    "9 ^8(critical cull against Rare enemy)",
                    "x 1.20 ^8(increased cull threshold)",
                    "= 11.40%",
                ]
                .map(str::to_owned)
                .to_vec()
            )
        );
    }
}
