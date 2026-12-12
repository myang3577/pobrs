//! Life loss that is prevented and taken over time instead (`CalcDefence.lua:625-660`, `2200`,
//! `3531-3536`). Sources are Petrified Blood, Sacrifice of Flesh, and the life flask wordings.

use pob_core::mod_db::{ModStore, ModType};

use super::super::breakdown::calcs::defence::recoup as breakdown;
use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::hitpool::life_hit_pool;
use super::{cfg, number};

/// Life loss prevention of the character, applied to every hit.
#[derive(Debug, Clone, Copy)]
pub(super) struct LifeLossRule {
    /// Maximum life, which sets the low life threshold of half of it.
    pub max_life: f64,
    /// `preventedLifeLoss` in percent.
    pub prevented: f64,
    /// `preventedLifeLossBelowHalf` in percent. Zero when no loss is prevented below half life.
    pub prevented_below_half: f64,
    /// `LifeLossBelowHalfPrevented` in percent, before the reduction by `prevented`.
    pub below_half_param: f64,
}

/// Damage that the life loss prevention moved to a later time in the simulated hits.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct LifeLoss {
    pub lost_over_time: f64,
    pub below_half_lost_over_time: f64,
}

/// What the tracked hit simulation sums over all simulated hits.
#[derive(Debug, Default)]
pub(super) struct HitTotals {
    pub recoupable: [f64; super::TYPE_COUNT],
    pub life_loss: LifeLoss,
}

impl HitTotals {
    /// Adds the damage of one simulated hit.
    pub(super) fn add_hit(&mut self, damage: &[f64; super::TYPE_COUNT]) {
        for (sum, dmg) in self.recoupable.iter_mut().zip(damage) {
            *sum += dmg;
        }
    }

    /// Adds the life loss over time of a finished simulation.
    pub(super) fn add_life_loss(&mut self, loss: LifeLoss) {
        self.life_loss.lost_over_time += loss.lost_over_time;
        self.life_loss.below_half_lost_over_time += loss.below_half_lost_over_time;
    }
}

impl LifeLossRule {
    /// The rule when `preventedLifeLossTotal` is above zero.
    pub(super) fn from_output(env: &Env, out: &CalcOutput) -> Option<Self> {
        (number(out, "preventedLifeLossTotal") > 0.0).then(|| Self {
            max_life: number(out, "Life"),
            prevented: number(out, "preventedLifeLoss"),
            prevented_below_half: number(out, "preventedLifeLossBelowHalf"),
            below_half_param: env
                .db
                .sum(ModType::Base, &["LifeLossBelowHalfPrevented"], &cfg()),
        })
    }

    /// The damage that `life` can take with the prevention (`calcLifeHitPoolWithLossPrevention`).
    pub(super) fn hit_pool(self, life: f64) -> f64 {
        life_hit_pool(life, self.max_life, self.prevented, self.below_half_param)
    }

    /// Splits the damage `remaining` into the part that life takes now and the part that it
    /// takes later. Returns the damage that life cannot take at all, which is overkill.
    pub(super) fn apply(self, life: &mut f64, loss: &mut LifeLoss, remaining: &mut f64) -> f64 {
        let half_life = self.max_life * 0.5;
        let prevent = self.prevented / 100.0;
        let below_half_prevent = self.below_half_param / 100.0;
        let pool_above_low = (*life - half_life).max(0.0) / (1.0 - prevent);
        let can_still_take = pool_above_low
            + life.min(half_life).max(0.0) / (1.0 - below_half_prevent) / (1.0 - prevent);
        let mut overkill = 0.0;
        if can_still_take < *remaining {
            overkill = *remaining - can_still_take;
            *remaining = can_still_take;
        }
        if self.prevented_below_half == 0.0 {
            // The multiplication comes first upstream, which changes the rounding.
            let prevented = *remaining * self.prevented / 100.0;
            loss.lost_over_time += prevented;
            *remaining -= prevented;
            return overkill;
        }
        let split = remaining.min(pool_above_low);
        loss.lost_over_time += split * prevent;
        *life -= split * (1.0 - prevent);
        *remaining -= split;
        if *life <= half_life {
            let unspecific = *remaining * prevent;
            loss.lost_over_time += unspecific;
            *remaining -= unspecific;
            let specific = *remaining * below_half_prevent;
            loss.below_half_lost_over_time += specific;
            *remaining -= specific;
        }
        overkill
    }
}

/// Writes the life loss over time of the simulated hits and the loss per second that results
/// from it (`LifeLossLostMax`, `LifeLossLostAvg`). `survival` is the survival time in seconds.
pub(super) fn record_life_loss(env: &Env, out: &mut CalcOutput, loss: LifeLoss, survival: f64) {
    out.set("LifeLossLostOverTime", loss.lost_over_time);
    out.set(
        "LifeBelowHalfLossLostOverTime",
        loss.below_half_lost_over_time,
    );
    let sum = |name: &str| env.db.sum(ModType::Base, &[name], &cfg()) / 100.0;
    let taken_later = loss.lost_over_time * sum("LifeLossLost")
        + loss.below_half_lost_over_time * sum("LifeLossBelowHalfLost");
    out.set("LifeLossLostMax", taken_later / 4.0);
    out.set("LifeLossLostAvg", taken_later / (survival + 4.0));
    if let Some(b) = out.breakdown() {
        let amounts = (loss.lost_over_time, loss.below_half_lost_over_time);
        let rates = (sum("LifeLossLost"), sum("LifeLossBelowHalfLost"));
        let per_second = (taken_later / 4.0, taken_later / (survival + 4.0));
        breakdown::life_loss(b, amounts, rates, survival, per_second);
    }
}

/// Net life recovery over time from enemy hits (`CalcDefence.lua:3568`).
pub(super) fn record_net_life(out: &mut CalcOutput) {
    let avg = number(out, "LifeRecoupRecoveryAvg");
    if avg > 0.0 || number(out, "preventedLifeLossTotal") > 0.0 {
        out.set(
            "netLifeRecoupAndLossLostOverTimeMax",
            number(out, "LifeRecoupRecoveryMax") - number(out, "LifeLossLostMax"),
        );
        out.set(
            "netLifeRecoupAndLossLostOverTimeAvg",
            avg - number(out, "LifeLossLostAvg"),
        );
        let max = (
            number(out, "LifeRecoupRecoveryMax"),
            number(out, "LifeLossLostMax"),
        );
        let avg = (avg, number(out, "LifeLossLostAvg"));
        let both = avg.0 > 0.0 && number(out, "preventedLifeLossTotal") > 0.0;
        if let Some(b) = out.breakdown().filter(|_| both) {
            pob_core::breakdown::defence::net_life_recoup(b, max, avg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LifeLoss, LifeLossRule};

    fn rule(prevented_below_half: f64) -> LifeLossRule {
        LifeLossRule {
            max_life: 1000.0,
            prevented: 20.0,
            prevented_below_half,
            below_half_param: 0.0,
        }
    }

    #[test]
    fn a_fifth_of_the_damage_is_taken_over_time() {
        let (mut life, mut loss, mut remaining) = (1000.0, LifeLoss::default(), 100.0);
        let overkill = rule(0.0).apply(&mut life, &mut loss, &mut remaining);
        assert_eq!(overkill, 0.0);
        assert!((loss.lost_over_time - 20.0).abs() < 1e-9);
        assert!((remaining - 80.0).abs() < 1e-9);
    }

    #[test]
    fn damage_beyond_the_hit_pool_is_overkill() {
        let (mut life, mut loss, mut remaining) = (1000.0, LifeLoss::default(), 2000.0);
        let overkill = rule(0.0).apply(&mut life, &mut loss, &mut remaining);
        // The pool of 1000 life with 20% prevented takes 1250 damage.
        assert!((overkill - 750.0).abs() < 1e-9);
        assert!((loss.lost_over_time - 250.0).abs() < 1e-9);
        assert!((remaining - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn prevention_below_half_life_is_tracked_separately() {
        let mut rule = rule(20.0);
        rule.below_half_param = 25.0;
        let (mut life, mut loss, mut remaining) = (500.0, LifeLoss::default(), 100.0);
        rule.apply(&mut life, &mut loss, &mut remaining);
        assert!((loss.lost_over_time - 20.0).abs() < 1e-9);
        assert!((loss.below_half_lost_over_time - 20.0).abs() < 1e-9);
        assert!((remaining - 60.0).abs() < 1e-9);
    }
}
