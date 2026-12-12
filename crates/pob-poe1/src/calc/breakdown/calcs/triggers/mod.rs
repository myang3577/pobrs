//! Breakdowns of the rates of triggered skills (`CalcTriggers.lua`).

pub(in crate::calc) mod rate_cap;
pub(in crate::calc) mod skill_rate;
pub(in crate::calc) mod source_rate;

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{f, ne};

/// What a trigger shows in its breakdowns, besides its values (`config` of `configTable`).
#[derive(Default)]
pub(in crate::calc) struct TriggerText {
    /// `config.triggerName`, when it is not the name of the support gem or of the skill.
    pub trigger_name: Option<String>,
    /// `config.sourceName`: the name of the source instead of the name of the skill.
    pub source_name: Option<&'static str>,
    /// `config.useCastRate`.
    pub use_cast_rate: bool,
    /// `config.assumingEveryHitKills`.
    pub every_hit_kills: bool,
    /// `skillData.sourceRateIsFinal`: the effective source rate has no total line.
    pub final_source_rate: bool,
    /// `breakdown.TriggerRateCap` that the trigger writes itself.
    pub rate_cap: Option<Vec<String>>,
    /// `breakdown.SkillTriggerRate` that the trigger writes itself.
    pub skill_rate: Option<Vec<String>>,
    /// The activation of Arcanist Brand, which gives the source rate.
    pub brand: Option<BrandActivation>,
}

/// The activation rate of Arcanist Brand.
pub(in crate::calc) struct BrandActivation {
    /// `skillData.repeatFrequency`.
    pub repeat_frequency: f64,
    /// More and increased activation frequency, as factors.
    pub more: f64,
    pub inc: f64,
    /// Brands attached to the enemy.
    pub attached: f64,
}

/// Extra increase of cooldown recovery or cast speed, in percent, that removes `over` from the
/// cooldown `affected`, of which modifiers already removed `reduced` (`extraIncreaseNeeded`).
fn extra_increase(affected: f64, (over, reduced): (f64, f64), recovery: f64) -> Option<f64> {
    (over < affected).then(|| {
        let needed = affected / (affected - over - reduced);
        ((needed - 1.0) * 100.0).ceil() - (recovery - 1.0) * 100.0
    })
}

/// `breakdown.AddedCastTime` (`processAddedCastTime`): the cast time that a skill adds to the
/// cooldown of its trigger, with the increased and more cast speed as factors.
pub(in crate::calc) fn added_cast_time(
    b: &mut Breakdowns,
    (name, base): (&str, f64),
    (inc, more): (f64, f64),
    time: f64,
) {
    b.set(
        "AddedCastTime",
        vec![
            format!("{} ^8(base cast time of {name})", f(base, 2)),
            format!("{} ^8(increased/reduced)", f(inc, 2)),
            format!("{} ^8(more/less)", f(more, 2)),
            format!("= {} ^8cast time", f(time, 2)),
        ],
    );
}

/// `breakdown.CWDTThreshold`, when modifiers change the damage that triggers Cast when Damage
/// Taken.
pub(in crate::calc) fn cwdt_threshold(b: &mut Breakdowns, base: f64, factor: f64) {
    let threshold = base * factor;
    if ne(threshold, base) {
        b.set(
            "CWDTThreshold",
            vec![
                format!("{} ^8(base threshold)", f(base, 2)),
                format!("x {} ^8(threshold modifier)", f(factor, 2)),
                format!("= {}", f(threshold, 2)),
            ],
        );
    }
}

/// `breakdown.TriggerRateCap` of Unseen Strike, which The Hidden Blade triggers.
pub(in crate::calc) fn hidden_blade(rate: f64) -> Vec<String> {
    vec![
        format!(
            "{} ^8(Unseen Strike from The Hidden Blade has no cooldown but is still triggered)",
            f(rate, 2)
        ),
        format!("= {}", f(rate, 2)),
    ]
}

/// `breakdown.TriggerRateCap` of Bursting Toad, which triggers at an interval.
pub(in crate::calc) fn hextoad(interval: f64) -> Vec<String> {
    vec![
        format!("1 / {} ^8(Hextoad trigger interval)", f(interval, 2)),
        format!("= {}", f(1.0 / interval, 2)),
    ]
}

/// `breakdown.SkillTriggerRate` of Shattershard, which uses its duration as its cooldown.
pub(in crate::calc) fn shattershard(duration: f64, rate: f64) -> Vec<String> {
    vec![
        "Shattershard uses duration as pseudo cooldown".to_owned(),
        format!("1 / {} ^8(Shattershard duration)", f(duration, 2)),
        format!("= {} ^8per second", f(rate, 2)),
    ]
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, cwdt_threshold};

    #[test]
    fn cwdt_threshold_shows_the_modifier_when_it_changes_the_threshold() {
        let mut b = Breakdowns::default();
        cwdt_threshold(&mut b, 1980.0, 1.0);
        assert!(b.get("CWDTThreshold").is_none());
        cwdt_threshold(&mut b, 1980.0, 0.95);
        let lines = b.get("CWDTThreshold").map(|x| x.lines.clone());
        assert_eq!(
            lines.unwrap_or_default(),
            [
                "1980.00 ^8(base threshold)",
                "x 0.95 ^8(threshold modifier)",
                "= 1881.00",
            ]
        );
    }
}
