//! What a check box does to the build, in one short line: the change of the damage of the main
//! skill, or else the largest change of the effective hit pool or of a maximum hit.

use pob_build::{BuildState, CancelToken, PreviewStatDelta};
use pob_data_gen::game_data::ConfigOptionValue;
use pob_format::localize_number;

use crate::{BuildSession, SessionError};

/// The damage outputs of the main skill. The first one that changes counts.
const DAMAGE: &[&str] = &[
    "CombinedDPS",
    "Minion.CombinedDPS",
    "TotalDPS",
    "Minion.TotalDPS",
    "TotalDotDPS",
    "Minion.TotalDotDPS",
    "CombinedAvg",
    "AverageDamage",
    "Minion.AverageDamage",
];

/// The outputs of the hit pool with their names. The first one wins between equal changes.
const HIT_POOL: &[(&str, &str)] = &[
    ("TotalEHP", "hit pool"),
    ("PhysicalMaximumHitTaken", "physical max hit"),
    ("LightningMaximumHitTaken", "lightning max hit"),
    ("FireMaximumHitTaken", "fire max hit"),
    ("ColdMaximumHitTaken", "cold max hit"),
    ("ChaosMaximumHitTaken", "chaos max hit"),
];

/// The name that the sidebar gives to the lightning maximum hit while all elements have the same.
const ELEMENTAL_MAX_HIT: &str = "Elemental Max Hit";

/// The smallest change that a line shows, in percent.
const SMALLEST_PERCENT: f64 = 0.05;

/// What an option that is on gives to the build, or what it would give when it is off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionEffect {
    /// The change, for example `+4.8%`.
    pub change: String,
    /// The stat that changes, for example `damage`.
    pub stat: &'static str,
    /// Whether the change is an improvement.
    pub improved: bool,
}

/// A stat without the option and with it.
struct Contribution {
    off: f64,
    on: f64,
}

impl Contribution {
    fn percent(&self) -> f64 {
        if self.off == 0. {
            f64::INFINITY
        } else {
            (self.on / self.off - 1.) * 100.
        }
    }

    /// The change as text, or `None` when it is too small to show or has no number.
    fn text(&self) -> Option<String> {
        let percent = self.percent();
        if !self.on.is_finite() || !self.off.is_finite() || percent.abs() < SMALLEST_PERCENT {
            return None;
        }
        if percent.is_infinite() {
            return Some(format!("+{}", localize_number(&format!("{:.0}", self.on))));
        }
        let text = format!("{percent:+.1}");
        let text = text.strip_suffix(".0").unwrap_or(&text);
        Some(format!("{}%", localize_number(text)))
    }
}

/// The line of a check box from the stat changes of a click on it. `on` is whether the check box
/// is on now, so that the click turns it off. `None` when neither the damage nor the hit pool
/// changes.
#[must_use]
pub fn option_effect(deltas: &[PreviewStatDelta], on: bool) -> Option<OptionEffect> {
    let find = |stat: &str| {
        let delta = deltas.iter().find(|delta| delta.stat == stat)?;
        let (off, on) = if on {
            (delta.after, delta.before)
        } else {
            (delta.before, delta.after)
        };
        let contribution = Contribution { off, on };
        let change = contribution.text()?;
        Some((delta, contribution, change))
    };
    let effect = |stat, contribution: &Contribution, change| OptionEffect {
        change,
        stat,
        improved: contribution.on > contribution.off,
    };
    if let Some((_, contribution, change)) = DAMAGE.iter().find_map(|stat| find(stat)) {
        return Some(effect("damage", &contribution, change));
    }
    let mut largest: Option<(f64, OptionEffect)> = None;
    for (stat, name) in HIT_POOL {
        let Some((delta, contribution, change)) = find(stat) else {
            continue;
        };
        let size = contribution.percent().abs();
        if largest.as_ref().is_none_or(|(most, _)| size > *most) {
            let name = if delta.line.contains(ELEMENTAL_MAX_HIT) {
                "elemental max hit"
            } else {
                name
            };
            largest = Some((size, effect(name, &contribution, change)));
        }
    }
    largest.map(|(_, effect)| effect)
}

/// A check box whose effect to calculate.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EffectTarget {
    /// ID of the option.
    pub id: String,
    /// Whether the check box is on.
    pub on: bool,
}

/// A copy of the active build that calculates the effects of its options. An edit of the build
/// does not wait for these calculations.
pub struct EffectBuild(BuildState);

impl EffectBuild {
    /// The effects of `targets`, by position, until `cancel`. A failed calculation has no entry.
    #[must_use]
    pub fn effects(
        &self,
        targets: &[EffectTarget],
        cancel: &CancelToken,
    ) -> Vec<(EffectTarget, Option<OptionEffect>)> {
        targets
            .iter()
            .take_while(|_| !cancel.is_canceled())
            .filter_map(|target| {
                let value = ConfigOptionValue::Bool(!target.on);
                let deltas = self.0.preview_config_value(&target.id, value).ok()?;
                Some((target.clone(), option_effect(&deltas, target.on)))
            })
            .collect()
    }
}

impl BuildSession {
    /// Copies the active build for the calculation of the effects of its options.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is open.
    pub fn effect_build(&self) -> Result<EffectBuild, SessionError> {
        Ok(EffectBuild(self.lock()?.copy_active_build()?))
    }
}
