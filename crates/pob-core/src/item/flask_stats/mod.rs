//! The effective stats of a flask: what the modifiers of the build make of its recovery, charges,
//! and uptime (`ItemsTabClass:AddItemStatDifferences`). Each game sums its own modifiers into
//! [`FlaskSums`].

use super::consumable::{
    EffectiveStats, FlaskData, FlaskResource, StatLine, fixed, signed_whole, whole,
};
use crate::mod_db::{EvalConfig, ModStore};

/// Names of the recovery rates of life, mana, and energy shield in the outputs.
const RECOVERY_RATES: [&str; 3] = [
    "LifeRecoveryRateMod",
    "ManaRecoveryRateMod",
    "EnergyShieldRecoveryRateMod",
];

/// The recovery rates of life, mana, and energy shield of the outputs that `stat` reads. A
/// missing rate is 1.
#[must_use]
pub fn recovery_rates(stat: impl Fn(&str) -> Option<f64>) -> [f64; 3] {
    RECOVERY_RATES.map(|name| stat(name).unwrap_or(1.0))
}

/// The flags of `names` that the modifiers of `db` set, without a context.
#[must_use]
pub fn set_flags<S: ModStore + ?Sized>(db: &S, names: &[&'static str]) -> Vec<&'static str> {
    let cfg = EvalConfig::default();
    names
        .iter()
        .copied()
        .filter(|name| db.flag(&[name], &cfg))
        .collect()
}

/// Player sums of life or mana recovery of flasks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecoverySums {
    /// `INC` of the recovery.
    pub inc: f64,
    /// `MORE` factor of the recovery.
    pub more: f64,
    /// `INC` of the recovery rate of this resource.
    pub rate_inc: f64,
    /// `MORE` factor of the recovery rate of this resource.
    pub rate_more: f64,
    /// `BASE` of the instant recovery percent.
    pub instant: f64,
    /// Recovery rate of the resource (`LifeRecoveryRateMod`, `ManaRecoveryRateMod`).
    pub rate_mod: f64,
    /// Whether the recovery also goes to the other pool: energy shield for life
    /// (`LifeFlaskAppliesToEnergyShield`), life for mana (`ManaFlaskAppliesToLife`).
    pub applies_to_other: bool,
    /// Whether the effect stays at full life or mana (`LifeFlaskEffectNotRemoved`).
    pub effect_not_removed: bool,
}

impl Default for RecoverySums {
    fn default() -> Self {
        Self {
            inc: 0.0,
            more: 1.0,
            rate_inc: 0.0,
            rate_more: 1.0,
            instant: 0.0,
            rate_mod: 1.0,
            applies_to_other: false,
            effect_not_removed: false,
        }
    }
}

/// How the uptime counts generated charges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeTicks {
    /// Charges come every second.
    Continuous,
    /// Generated charges come each 3 seconds, and charges per empty flask each 5 seconds
    /// (`PoE` 1).
    Ticked,
}

/// Player sums that the effective stats of one flask read.
#[derive(Debug, Clone, PartialEq)]
pub struct FlaskSums {
    /// `INC` of the flask duration.
    pub duration_inc: f64,
    /// `INC` of the flask effect, with the effect that this kind of flask gets.
    pub effect_inc: f64,
    /// `INC` of the recovery rate of flasks.
    pub rate_inc: f64,
    /// Life recovery.
    pub life: RecoverySums,
    /// Mana recovery.
    pub mana: RecoverySums,
    /// `MORE` factor of life recovery on low life.
    pub life_more_low_life: f64,
    /// Whether life flasks do not apply (`LifeFlaskDoesNotApply`, `PoE` 2).
    pub life_does_not_apply: bool,
    /// Recovery rate of energy shield (`EnergyShieldRecoveryRateMod`).
    pub energy_shield_rate_mod: f64,
    /// Whether the life of the build is full (`conditionFullLife`).
    pub full_life: bool,
    /// `INC` of the charges used.
    pub charges_used_inc: f64,
    /// `INC` of the charges gained.
    pub charges_gained_inc: f64,
    /// `BASE` of the charges generated each second.
    pub charges_generated: f64,
    /// `BASE` of the charges generated each second for each empty flask slot, times the empty
    /// flask slots.
    pub charges_per_empty_flask: f64,
    /// `BASE` of the charges generated on Ward break.
    pub charges_on_ward_break: f64,
    /// `BASE` of the chance not to consume charges.
    pub chance_not_to_consume: f64,
    /// How the uptime counts generated charges.
    pub ticks: ChargeTicks,
}

/// The recovery lines of one resource, and its duration. Upstream sets the duration to zero when
/// the recovery is only instant.
struct Recovery {
    lines: Vec<StatLine>,
    duration: f64,
}

/// `Life recovered: ...` or `Mana recovered: ...` without the additional life of the flask.
fn plain_recovery(name: &str, (inst, grad, dur): (f64, f64, f64), changed: bool) -> Recovery {
    let text = if inst > 0.0 && grad > 0.0 {
        format!(
            "^8{name} recovered: ^7{} ^8(^7{}^8 instantly, plus ^7{} ^8over^7 {}s^8)",
            whole(inst + grad),
            whole(inst),
            whole(grad),
            fixed(dur, 2)
        )
    } else if !changed {
        return Recovery {
            lines: Vec::new(),
            duration: dur,
        };
    } else if inst > 0.0 {
        let text = format!("^8{name} recovered: ^7{} ^8instantly", whole(inst));
        return Recovery {
            lines: vec![StatLine::markup(&text)],
            duration: 0.0,
        };
    } else if grad > 0.0 {
        format!(
            "^8{name} recovered: ^7{} ^8over ^7{}s",
            whole(grad),
            fixed(dur, 2)
        )
    } else {
        String::new()
    };
    Recovery {
        lines: (!text.is_empty())
            .then(|| StatLine::markup(&text))
            .into_iter()
            .collect(),
        duration: dur,
    }
}

/// Life recovery with the additional life of the flask (`LocalLifeFlaskAdditionalLifeRecovery`).
fn additional_recovery((inst, grad, dur): (f64, f64, f64), total: f64) -> Recovery {
    let additional_grad = dur / 10.0 * total;
    let leftover_dur = 10.0 - dur;
    let leftover = total - additional_grad;
    let (text, duration) = if inst > 0.0 && grad > 0.0 {
        let text = format!(
            "^8Life recovered: ^7{} ^8(^7{}^8 instantly, plus ^7{} ^8over^7 {}s^8, and an additional ^7{} ^8over subsequent ^7{}s^8)",
            whole(inst + grad + total),
            whole(inst),
            whole(grad + additional_grad),
            fixed(dur, 2),
            whole(leftover),
            fixed(leftover_dur, 2)
        );
        (text, dur)
    } else if inst > 0.0 {
        let text = format!(
            "^8Life recovered: ^7{} ^8(^7{}^8 instantly, and an additional ^7{} ^8over ^7{}s^8)",
            whole(inst + total),
            whole(inst),
            whole(total),
            fixed(10.0, 2)
        );
        (text, 0.0)
    } else {
        let text = format!(
            "^8Life recovered: ^7{} ^8(^7{} ^8over ^7{}s^8, and an additional ^7{} ^8over subsequent ^7{}s^8)",
            whole(grad + total),
            whole(grad + additional_grad),
            fixed(dur, 2),
            whole(leftover),
            fixed(leftover_dur, 2)
        );
        (text, dur)
    };
    Recovery {
        lines: vec![StatLine::markup(&text)],
        duration,
    }
}

/// The amount of a resource that the flask recovers at once and over time, and the duration.
fn amounts(
    resource: FlaskResource,
    sums: &RecoverySums,
    instant_perc: f64,
    (effect, duration, low_life): (f64, f64, f64),
) -> (f64, f64) {
    let scale = (1.0 + sums.inc / 100.0) * sums.more * (1.0 + effect / 100.0) * low_life;
    let inst = resource.base * instant_perc / 100.0 * scale;
    let base = resource.base * (1.0 - instant_perc / 100.0) * scale * (1.0 + duration / 100.0);
    (inst, base)
}

impl FlaskSums {
    fn duration_of(&self, data: &FlaskData, sums: &RecoverySums) -> f64 {
        data.duration * (1.0 + self.duration_inc / 100.0)
            / (1.0 + self.rate_inc / 100.0)
            / (1.0 + sums.rate_inc / 100.0)
            / sums.rate_more
    }

    fn life_lines(&self, data: &FlaskData, life: FlaskResource) -> Recovery {
        let sums = &self.life;
        let instant_perc = data.instant_perc + sums.instant;
        let low_life = if self.life_more_low_life > 1.0 {
            (self.life_more_low_life - 1.0) / (1.0 + self.effect_inc / 100.0) + 1.0
        } else {
            1.0
        };
        let factors = (self.effect_inc, self.duration_inc, low_life);
        let (inst, base) = amounts(life, sums, instant_perc, factors);
        let grad = base * sums.rate_mod;
        let dur = self.duration_of(data, sums);
        let mut recovery = if self.life_does_not_apply {
            Recovery {
                lines: Vec::new(),
                duration: dur,
            }
        } else if data.life_additional > 0.0 && !self.full_life {
            let total = data.life_additional / 100.0 * life.base * sums.rate_mod;
            additional_recovery((inst, grad, dur), total)
        } else {
            let changed = (inst + grad - life.base).abs() > f64::EPSILON
                || (inst == 0.0 && (dur - data.duration).abs() > f64::EPSILON);
            plain_recovery("Life", (inst, grad, dur), changed)
        };
        if sums.applies_to_other {
            let es = base * self.energy_shield_rate_mod;
            let dur = recovery.duration;
            let text = if inst > 0.0 && es > 0.0 {
                format!(
                    "^8Energy Shield recovered: ^7{} ^8(^7{}^8 instantly, plus ^7{} ^8over^7 {}s^8)",
                    whole(inst + es),
                    whole(inst),
                    whole(es),
                    fixed(dur, 2)
                )
            } else if inst > 0.0 {
                format!("^8Energy Shield recovered: ^7{} ^8instantly", whole(inst))
            } else if es > 0.0 {
                format!(
                    "^8Energy Shield recovered: ^7{} ^8over ^7{}s",
                    whole(es),
                    fixed(dur, 2)
                )
            } else {
                String::new()
            };
            recovery
                .lines
                .extend((!text.is_empty()).then(|| StatLine::markup(&text)));
        }
        recovery
    }

    fn mana_lines(&self, data: &FlaskData, mana: FlaskResource) -> Recovery {
        let sums = &self.mana;
        let instant_perc = data.instant_perc + sums.instant;
        let factors = (self.effect_inc, self.duration_inc, 1.0);
        let (inst, base) = amounts(mana, sums, instant_perc, factors);
        let grad = base * sums.rate_mod;
        let dur = self.duration_of(data, sums);
        let changed = (inst + grad - mana.base).abs() > f64::EPSILON
            || (inst == 0.0 && (dur - data.duration).abs() > f64::EPSILON);
        let mut recovery = plain_recovery("Mana", (inst, grad, dur), changed);
        let life = base * self.life.rate_mod;
        if sums.applies_to_other && life > 0.0 {
            let text = format!(
                "^8Life recovered: ^7{} ^8over ^7{}s",
                whole(life),
                fixed(recovery.duration, 2)
            );
            recovery.lines.push(StatLine::markup(&text));
        }
        recovery
    }

    /// The effective stats of the flask `data`.
    #[must_use]
    pub fn stats(&self, data: &FlaskData) -> EffectiveStats {
        let mut lines = Vec::new();
        let life = data.life.map(|life| self.life_lines(data, life));
        let mana = data.mana.map(|mana| self.mana_lines(data, mana));
        let life_duration = life.as_ref().map_or(0.0, |life| life.duration);
        let mana_duration = mana.as_ref().map_or(0.0, |mana| mana.duration);
        lines.extend(life.into_iter().chain(mana).flat_map(|r| r.lines));
        let duration = data.duration * (1.0 + self.duration_inc / 100.0);
        if data.life.is_none() && data.mana.is_none() && self.duration_inc != 0.0 {
            let text = format!("^8Flask effect duration: ^7{}0s", fixed(duration, 1));
            lines.push(StatLine::markup(&text));
        }
        let effect = 1.0 + (data.effect_inc + self.effect_inc) / 100.0;
        if (effect - 1.0).abs() > f64::EPSILON {
            let text = format!(
                "^8Flask effect modifier: ^7{}%",
                signed_whole(effect * 100.0 - 100.0)
            );
            lines.push(StatLine::markup(&text));
        }
        let charges_used = data.charges_used * (1.0 + self.charges_used_inc / 100.0);
        if self.charges_used_inc != 0.0 {
            let used = charges_used.floor();
            let text = format!(
                "^8Charges used: ^7{} ^8of ^7{} ^8(^7{} ^8uses)",
                whole(used),
                whole(data.charges_max),
                whole((data.charges_max / used).floor())
            );
            lines.push(StatLine::markup(&text));
        }
        lines.extend(self.charge_lines(data));
        let not_removed = |resource: Option<FlaskResource>, player: bool| {
            resource.is_some_and(|resource| resource.effect_not_removed || player)
        };
        let uptime_duration = if not_removed(data.life, self.life.effect_not_removed) {
            Some(life_duration)
        } else if not_removed(data.mana, self.mana.effect_not_removed) {
            Some(mana_duration)
        } else if data.life.is_none() && data.mana.is_none() {
            Some(duration)
        } else {
            None
        };
        if let Some(uptime_duration) = uptime_duration.filter(|d| *d > 0.0)
            && charges_used > 0.0
        {
            lines.push(self.uptime(data, charges_used, uptime_duration));
        }
        EffectiveStats {
            heading: "Effective flask stats:".to_owned(),
            lines,
        }
    }

    fn gain_mod(&self, data: &FlaskData) -> f64 {
        data.gain_mod * (1.0 + (data.gain_inc + self.charges_gained_inc) / 100.0)
    }

    fn charge_lines(&self, data: &FlaskData) -> Vec<StatLine> {
        let mut lines = Vec::new();
        let gain = self.gain_mod(data);
        if (gain - 1.0).abs() > f64::EPSILON {
            let text = format!(
                "^8Charge gain modifier: ^7{}%",
                signed_whole(gain * 100.0 - 100.0)
            );
            lines.push(StatLine::markup(&text));
        }
        let total = (data.gain_base + self.charges_generated + self.charges_per_empty_flask) * gain;
        if total > 0.0 {
            let text = format!("^8Charges generated: ^7{}^8 per second", fixed(total, 2));
            lines.push(StatLine::markup(&text));
        }
        let ward_break = self.charges_on_ward_break * gain;
        if ward_break > 0.0 {
            let text = format!(
                "^8Charges generated on Ward Break: ^7{}",
                fixed(ward_break, 2)
            );
            lines.push(StatLine::markup(&text));
        }
        let chance = self.chance_not_to_consume.min(100.0);
        if chance != 0.0 {
            let text = format!("^8Chance to not consume charges: ^7{}%", whole(chance));
            lines.push(StatLine::markup(&text));
        }
        lines
    }

    fn uptime(&self, data: &FlaskData, used: f64, duration: f64) -> StatLine {
        let gain = self.gain_mod(data);
        let generated = (data.gain_base + self.charges_generated) * gain;
        let per_flask = self.charges_per_empty_flask * gain;
        let minimum = match self.ticks {
            ChargeTicks::Continuous => (generated + per_flask) * duration,
            ChargeTicks::Ticked => {
                let per3 = duration - duration % 3.0;
                let per5 = duration - duration % 5.0;
                per3 * generated + per5 * per_flask
            }
        };
        let chance = self.chance_not_to_consume.min(100.0);
        let minimum = (minimum / used * 100.0).min(100.0);
        if minimum < 100.0 && chance < 100.0 {
            let average = (generated + per_flask) * duration;
            let average_used = used * (100.0 - chance) / 100.0;
            let average = (average / average_used * 100.0).min(100.0);
            StatLine::markup(&format!(
                "^8Flask uptime: ^7{}%^8 average, ^7{}%^8 minimum",
                whole(average),
                whole(minimum)
            ))
        } else {
            StatLine::markup("^8Flask uptime: ^7100%^8")
        }
    }
}

#[cfg(test)]
mod tests;
