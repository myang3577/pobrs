//! Ailments and poise buildups (`CalcOffence.lua:5317-6322`).

mod damaging;
mod non_damaging;
#[cfg(test)]
mod tests;

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::ailment::{self, Application, ApplicationTarget};
use pob_core::breakdown::lua_format::{f, num};

pub(in crate::calc) use self::damaging::{HandAilment, combine_hands, damaging};
pub(in crate::calc) use self::non_damaging::{chilling_area, non_damaging};

use super::enemy_level_line;
use crate::calc::damage::Enemy;
use crate::calc::offense::{BuildupScale, HandResult, PoiseDamage};
use crate::calc::setup::Env;

/// The pass of a skill that inflicts ailments, and where its breakdowns go.
#[derive(Clone, Copy)]
pub(in crate::calc) struct AilmentPass<'a> {
    /// `Main Hand` or `Off Hand` for an attack.
    pub label: Option<&'a str>,
    /// Prefix of the names of the breakdowns of the pass, such as `MainHand.`.
    pub prefix: &'a str,
    /// The values of the pass.
    pub hand: &'a HandResult,
}

impl AilmentPass<'_> {
    /// The name of the breakdown `name` of the pass.
    fn name(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }

    /// The first lines of a breakdown of the pass: the label of the hand of an attack.
    fn label_lines(&self) -> Vec<String> {
        self.label
            .map(|label| format!("{label}:"))
            .into_iter()
            .collect()
    }
}

/// The values of the skill that the ailment breakdowns of each pass use.
#[derive(Clone, Copy)]
pub(in crate::calc) struct AilmentSkill<'a> {
    pub env: &'a Env<'a>,
    pub enemy: &'a Enemy<'a>,
    /// Whether upstream's `ailmentMode` is `CRIT`.
    pub crits_only: bool,
    /// Ailment threshold of the enemy.
    pub threshold: f64,
    /// Whether the skill triggers when its user dies (`triggeredOnDeath`).
    pub triggered_on_death: bool,
    /// Whether poison comes from a gas cloud, which has no stack potential breakdown.
    pub gas_cloud_poison: bool,
    /// `globalOutput.HitSpeed or globalOutput.Speed`.
    pub speed: f64,
    /// `globalOutput.HitTime`.
    pub hit_time: Option<f64>,
    /// `globalOutput.MaximumShock` and `globalOutput.CurrentShock`.
    pub shock: (Option<f64>, f64),
    /// `globalOutput.MaximumChill` and `globalOutput.CurrentChill`.
    pub chill: (Option<f64>, f64),
    /// Expiration multiplier of debuffs on the enemy (`debuffDurationMult`).
    pub debuff_duration_mult: f64,
}

/// `breakdown[ailment.."Chance"]` and the source damage of `breakdown[ailment.."DPS"]` of one
/// application (`calcAilmentDamage`).
fn application(b: &mut Breakdowns, pass: &AilmentPass<'_>, ailment: &str, app: &Application) {
    let total = format!("Total base DPS per {ailment}:");
    let target = ApplicationTarget {
        chance: &pass.name(&format!("{ailment}Chance")),
        damage: &pass.name(&format!("{ailment}DPS")),
        label: pass.label,
        total: &total,
        crit_chance: pass.hand.crit_chance,
    };
    ailment::application(b, target, app);
}

/// `breakdown[ailment.."Buildup"]` of a poise ailment (`CalcOffence.lua:5938-5958`).
pub(in crate::calc) fn buildup(
    b: &mut Breakdowns,
    env: &Env,
    ailment: &str,
    poise: f64,
    damage: &PoiseDamage,
    buildup: BuildupScale,
) {
    let (hit, crit) = (damage.hit, damage.crit);
    b.set(
        format!("{ailment}Buildup"),
        vec![
            enemy_level_line(env),
            format!("Enemy poise: {}", num(poise)),
            String::new(),
            format!("Regular Hit {ailment} buildup"),
            format!("Min: {}%", f(hit.0 * buildup.hit, 1)),
            format!("Max: {}%", f(hit.1 * buildup.hit, 1)),
            format!("Avg: {}%", f(hit.2 * buildup.hit, 1)),
            String::new(),
            format!("Crit {ailment} buildup"),
            format!("Crit Min: {}%", f(crit.0 * buildup.crit, 1)),
            format!("Crit Max: {}%", f(crit.1 * buildup.crit, 1)),
            format!("Crit Avg: {}%", f(crit.2 * buildup.crit, 1)),
            String::new(),
            format!("Average {ailment} buildup"),
            format!("= {}%", f(damage.average_buildup(buildup), 1)),
        ],
    );
}
