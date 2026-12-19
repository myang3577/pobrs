//! Non-damaging ailments: chill, freeze, shock, scorch, brittle, and sap
//! (`CalcOffence.lua:5382-5564`).

use pob_core::breakdown::ailment::{self, AilmentDuration, EffectTable};
use pob_core::breakdown::lua_format::{d, f};
use pob_core::breakdown::{Breakdowns, MultiChain};

/// `breakdown.DotChill`: the effect of the chill of a chilling area.
pub(in crate::calc) fn dot_chill(
    b: &mut Breakdowns,
    cap: f64,
    (inc, more): (f64, f64),
    effect: f64,
) {
    let mut lines = Vec::new();
    MultiChain::new(None)
        .label(&format!("Effect of Chill: ^8(capped at {}%)", d(cap)))
        .factor(
            format!(
                "{} ^8(increased/reduced effect of chill)",
                f(1.0 + inc / 100.0, 2)
            ),
            1.0 + inc / 100.0,
        )
        .factor(
            format!("{} ^8(more/less effect of chill)", f(more, 2)),
            more,
        )
        .total(format!("= {}%", f(effect, 0)))
        .write(&mut lines);
    b.set("DotChill", lines);
}

/// The lines of the ailment threshold of freeze after the source damage of
/// `breakdown.FreezeDPS`.
pub(in crate::calc) fn freeze(b: &mut Breakdowns, threshold: f64) {
    let lines = &mut b.entry("FreezeDPS").lines;
    lines.push(format!(
        "For freeze to apply for the minimum of 0.3 seconds, target must have no more than {} \
         Ailment Threshold.",
        f(threshold, 0)
    ));
    lines.push(
        "^8(Ailment Threshold is about equal to Life except on bosses where it is about half of \
         their life)"
            .to_owned(),
    );
}

/// The table of the effect of a non-damaging ailment of `breakdown[ailment.."DPS"]`.
pub(in crate::calc) fn effect_table(b: &mut Breakdowns, mut table: EffectTable<'_>) {
    table.footer = Some(format!(
        "^8(ailment threshold is about equal to life, except on bosses that have specific \
         ailment thresholds)\n(the above table shows that when the enemy has X ailment \
         threshold, you ^8{} for Y)",
        table.ailment.to_lowercase()
    ));
    let name = format!("{}DPS", table.ailment);
    ailment::set_effect_table(b, &name, ailment::effect_table(&table));
}

/// `breakdown[ailment.."Duration"]` of a non-damaging ailment.
pub(in crate::calc) fn duration(b: &mut Breakdowns, ailment: &str, steps: &AilmentDuration<'_>) {
    b.set(
        format!("{ailment}Duration"),
        ailment::ailment_duration(steps),
    );
}
