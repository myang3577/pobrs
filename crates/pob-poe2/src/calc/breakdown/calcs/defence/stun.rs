//! Stun threshold, stun avoidance, and stun durations (`CalcDefence.lua:2712-2834`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::defence::stun_avoid_note;
use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// The base of the stun threshold.
pub(in crate::calc) struct ThresholdBase {
    pub value: f64,
    /// The pool that the base comes from, such as `Life`.
    pub source: String,
}

/// `breakdown.StunThreshold` and `breakdown.StunAvoidChance` (`CalcDefence.lua:2747-2768`).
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
