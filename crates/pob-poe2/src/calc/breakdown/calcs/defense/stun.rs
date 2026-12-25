//! Stun threshold, ailment threshold, stun avoidance, and stun durations (`CalcDefence.lua`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::defense::stun_avoid_note;
use pob_core::breakdown::lua_format::{d, f, g, ne};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// Additional threshold granted as a percentage of Energy Shield (or Mana with Indomitable Will).
pub(in crate::calc) struct ThresholdPoolBonus {
    pub percent: f64,
    pub pool: f64,
    pub pool_name: &'static str,
    pub added: f64,
}

impl ThresholdPoolBonus {
    fn line(&self) -> Option<String> {
        ne(self.percent, 0.0).then(|| {
            format!(
                "+ {} ^8({}% of {} {}, rounded down)",
                d(self.added),
                g(self.percent),
                g(self.pool),
                self.pool_name,
            )
        })
    }
}

/// Values of `breakdown.AilmentThreshold` (`CalcDefence.lua:2021-2046`).
pub(in crate::calc) struct AilmentThreshold {
    pub from_life: f64,
    pub chaos_inoculation: bool,
    pub other_base: f64,
    pub pool_bonus: ThresholdPoolBonus,
    pub inc: f64,
    pub more: f64,
    pub total: f64,
}

/// `breakdown.AilmentThreshold` (`CalcDefence.lua:2029-2046`).
pub(in crate::calc) fn ailment_threshold(b: &mut Breakdowns, values: &AilmentThreshold) {
    let source = if values.chaos_inoculation {
        "Life before Chaos Inoculation"
    } else {
        "Life"
    };
    let mut lines = vec![format!("{} ^8(base from {source})", g(values.from_life))];
    if ne(values.other_base, 0.0) {
        let sign = if values.other_base > 0.0 { "+" } else { "" };
        lines.push(format!(
            "{sign}{} ^8(from other modifiers)",
            g(values.other_base)
        ));
    }
    if let Some(line) = values.pool_bonus.line() {
        lines.push(line);
    }
    if ne(values.inc, 1.0) {
        lines.push(format!("x {} ^8(increased/reduced)", f(values.inc, 2)));
    }
    if ne(values.more, 1.0) {
        lines.push(format!("x {} ^8(more/less)", f(values.more, 2)));
    }
    lines.push(format!("= {}", f(values.total, 2)));
    b.set("AilmentThreshold", lines);
}

/// The base of the stun threshold.
pub(in crate::calc) struct ThresholdBase {
    pub value: f64,
    /// The pool that the base comes from, such as `Life`.
    pub source: String,
    pub pool_bonus: ThresholdPoolBonus,
}

/// `breakdown.StunThreshold` and `breakdown.StunAvoidChance` (`CalcDefence.lua:2835-2856`).
/// `inc` and `more` are the multipliers of the threshold.
pub(in crate::calc) fn threshold(
    b: &mut Breakdowns,
    db: &dyn ModStore,
    base: &ThresholdBase,
    (inc, more, total): (f64, f64, f64),
) {
    let mut lines = vec![format!("{} ^8(base from {})", d(base.value), base.source)];
    for source in ["Tree", "Item", "Skill"] {
        let cfg = EvalConfig {
            source: Some(source.to_owned()),
            ..EvalConfig::default()
        };
        let value = db.sum(ModType::Base, &["StunThreshold"], &cfg);
        if value > 0.0 {
            lines.push(format!("+ {} ^8(base from {source})", d(value)));
        }
    }
    if let Some(line) = base.pool_bonus.line() {
        lines.push(line);
    }
    if ne(inc, 1.0) {
        lines.push(format!("* {} ^8(increased threshold)", f(inc, 2)));
    }
    if ne(more, 1.0) {
        lines.push(format!("* {} ^8(more threshold)", f(more, 2)));
    }
    if ne(inc, 1.0) || ne(more, 1.0) {
        lines.push(format!("= {}", d(total)));
    }
    b.set("StunThreshold", lines);
    stun_avoid_note(b);
}

/// Values of the stun and block durations.
pub(in crate::calc) struct Durations {
    pub base: f64,
    /// Duration multiplier.
    pub duration: f64,
    pub stun_recovery: f64,
    pub block_recovery: f64,
    pub stun: f64,
    pub block: f64,
}

/// `breakdown.StunDuration` and `breakdown.BlockDuration` (`CalcDefence.lua:2770-2808`). `None`
/// when the actor cannot be stunned.
pub(in crate::calc) fn durations(b: &mut Breakdowns, durations: Option<&Durations>) {
    let Some(values) = durations else {
        b.set("StunDuration", vec!["Cannot be Stunned".to_owned()]);
        b.set("BlockDuration", vec!["Cannot be Stunned".to_owned()]);
        return;
    };
    let mut stun = vec![format!("{}s ^8(base)", f(values.base, 2))];
    if ne(values.duration, 1.0) {
        stun.push(format!(
            "* {} ^8(increased duration)",
            f(values.duration, 2)
        ));
    }
    let mut block = stun.clone();
    if ne(values.stun_recovery, 1.0) {
        stun.push(format!(
            "/ {} ^8(increased/reduced recovery)",
            f(values.stun_recovery, 2)
        ));
    }
    if ne(values.block_recovery, 1.0) {
        block.push(format!(
            "/ {} ^8(increased/reduced block recovery)",
            f(values.block_recovery, 2)
        ));
    }
    for (lines, value) in [(&mut stun, values.stun), (&mut block, values.block)] {
        lines.push("rounded up to nearest server tick".to_owned());
        lines.push(format!("= {}s", f(value, 2)));
    }
    b.set("StunDuration", stun);
    b.set("BlockDuration", block);
}
