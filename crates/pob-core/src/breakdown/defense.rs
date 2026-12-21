//! Defense breakdowns that upstream writes the same way for both games (`CalcDefence.lua`).

use super::calc::Breakdowns;
use super::lua_format::{d, f, ne};

/// `colorCodes.CUSTOM`.
const CUSTOM: &str = "^x5CF0BB";

/// `breakdown.StunAvoidChance`: the note on the stun avoidance of energy shield.
pub fn stun_avoid_note(b: &mut Breakdowns) {
    b.set(
        "StunAvoidChance",
        vec![
            format!(
                "{CUSTOM}NOTE: Having any energy shield when the hit occurs grants 50% chance to \
                 avoid stun."
            ),
            format!("{CUSTOM}POB only applies this modifier when ES > Total incoming damage."),
        ],
    );
}

/// The values of the chance to be stunned by the hit of the enemy.
pub struct SelfStun {
    /// Stun multiplier (`data.misc.StunBaseMult`).
    pub base_mult: f64,
    /// Effective stun damage of the enemy hit.
    pub damage: f64,
    /// Stun threshold of the player.
    pub threshold: f64,
    /// Chance before avoidance, in percent.
    pub base_chance: f64,
    /// Lowest chance that stuns (`data.misc.MinStunChanceNeeded`).
    pub min_chance: f64,
    /// Whether a chance equal to `min_chance` stuns. `PoE` 2 needs at least the minimum and `PoE` 1
    /// needs more than it.
    pub stuns_at_min: bool,
    /// Chance not to avoid the stun, in percent.
    pub not_avoid: f64,
    /// Chance to be stunned, in percent.
    pub chance: f64,
}

/// `breakdown.SelfStunChance`.
pub fn self_stun(b: &mut Breakdowns, stun: &SelfStun) {
    let mut lines = vec![
        format!("{}% ^8(stun multiplier)", d(stun.base_mult)),
        format!("* {} ^8(effective enemy stun damage)", f(stun.damage, 1)),
        format!("/ {} ^8(stun threshold)", d(stun.threshold)),
    ];
    if stun.base_chance < stun.min_chance {
        lines.push(format!("= {}%", f(stun.base_chance, 2)));
        let rule = if stun.stuns_at_min {
            "at least"
        } else {
            "more than"
        };
        lines.push(format!(
            "Stun Chance has to be {rule} {}% to stun.",
            d(stun.min_chance)
        ));
    } else {
        if ne(stun.not_avoid, 100.0) {
            lines.push(format!(
                "* {} ^8(1 - chance to avoid stun)",
                f(stun.not_avoid / 100.0, 2)
            ));
        }
        lines.push(format!("= {}%", f(stun.chance, 2)));
    }
    b.set("SelfStunChance", lines);
}

/// `breakdown.netLifeRecoupAndLossLostOverTimeMax` and `...Avg`: the life recouped and the life
/// lost per second, at most and on average.
pub fn net_life_recoup(b: &mut Breakdowns, max: (f64, f64), avg: (f64, f64)) {
    for (name, (recoup, loss)) in [
        ("netLifeRecoupAndLossLostOverTimeMax", max),
        ("netLifeRecoupAndLossLostOverTimeAvg", avg),
    ] {
        b.set(
            name,
            vec![
                format!("{} ^8(total life recouped per second)", f(recoup, 2)),
                format!("- {} ^8(total life taken over time per second)", f(loss, 2)),
                format!("= {} per second", f(recoup - loss, 2)),
            ],
        );
    }
}

/// The reductions of the damage of one type of hit, as `breakdown[damageType.."TakenHitMult"]`
/// shows them.
pub struct HitReduction<'a> {
    /// The damage type, such as `Physical`.
    pub kind: &'a str,
    /// Base damage reduction, in percent.
    pub reduction: f64,
    /// Reduction from armor, in percent.
    pub armor_reduct: f64,
    /// Damage reduction that the enemy overwhelms, in percent.
    pub overwhelm: f64,
    /// Multiplier of all reductions.
    pub reduct_mult: f64,
    /// Multiplier of the resistance.
    pub res_mult: f64,
}

impl HitReduction<'_> {
    /// The overwhelm line and the multiplier of all reductions.
    pub fn overwhelm_lines(&self, lines: &mut Vec<String>) {
        if self.overwhelm != 0.0 {
            lines.push(format!(
                "+ Enemy Overwhelm {} Damage: {}",
                self.kind,
                f(self.overwhelm / 100.0, 2)
            ));
        }
        if self.reduction != 0.0 || self.armor_reduct != 0.0 || self.overwhelm != 0.0 {
            lines.push(format!("= {}", f(self.reduct_mult, 2)));
        }
    }

    /// The product of the resistance and reduction multipliers, when both apply.
    pub fn combined_line(&self, lines: &mut Vec<String>) {
        if ne(self.res_mult, 1.0) && ne(self.reduct_mult, 1.0) {
            lines.push(format!(
                "{} x {} = {}",
                f(self.res_mult, 2),
                f(self.reduct_mult, 2),
                f(self.res_mult * self.reduct_mult, 3)
            ));
        }
    }
}
