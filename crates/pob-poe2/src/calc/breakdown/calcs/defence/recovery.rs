//! Regeneration, recharge, and recoup (`CalcDefence.lua:1679-1876`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{Breakdowns, MultiChain};

/// Values of the regeneration of one resource.
pub(in crate::calc) struct Regen {
    pub base: f64,
    pub inc: f64,
    pub more: f64,
    /// Regeneration per second, rounded.
    pub rate: f64,
    pub unaffected: bool,
    pub degen: f64,
    pub recovery: f64,
    pub overflow: f64,
    /// Total recovery per second.
    pub total: f64,
    /// Whether Zealot's Oath applies the life regeneration to energy shield.
    pub zealots_oath: bool,
}

/// The name of a resource with spaces, as upstream's lists write it.
fn display_name(resource: &str) -> &str {
    if resource == "EnergyShield" {
        "Energy Shield"
    } else {
        resource
    }
}

/// `breakdown[resource.."RegenRecovery"]` (`CalcDefence.lua:1728-1756`).
pub(in crate::calc) fn regen(b: &mut Breakdowns, resource: &str, regen: &Regen) {
    let name = display_name(resource);
    let mut lines = Vec::new();
    MultiChain::new(Some((format!("{} ^8(base)", f(regen.base, 1)), regen.base)))
        .label(&format!("{name} Regeneration:"))
        .factor(
            format!("{} ^8(increased/reduced)", f(1.0 + regen.inc / 100.0, 2)),
            1.0 + regen.inc / 100.0,
        )
        .factor(format!("{} ^8(more/less)", f(regen.more, 2)), regen.more)
        .total(format!("= {} ^8per second", f(regen.rate, 1)))
        .write(&mut lines);
    if regen.unaffected {
        lines.push(format!("Unaffected by {name} Regen"));
    }
    let applied = if regen.unaffected { 0.0 } else { regen.rate };
    if regen.degen != 0.0 {
        lines.push(format!("- {} ^8(degen)", f(regen.degen, 1)));
        lines.push(format!("= {} ^8per second", f(applied - regen.degen, 1)));
    }
    if regen.recovery != 0.0 {
        lines.push(format!("+ {} ^8(recovery)", f(regen.recovery, 1)));
        lines.push(format!(
            "= {} ^8per second",
            f(regen.total - regen.overflow, 1)
        ));
    }
    if regen.overflow != 0.0 {
        lines.push(format!("+ {} ^8(overflow recovery)", f(regen.overflow, 1)));
        lines.push(format!("= {} ^8per second", f(regen.total, 1)));
    }
    if resource == "Life" && regen.zealots_oath {
        lines.push("Excess recovery applied to Energy Shield".to_owned());
    }
    b.set(format!("{resource}RegenRecovery"), lines);
}

/// Values of the recharge of energy shield, or of life.
pub(in crate::calc) struct Recharge {
    /// The pool that recharges.
    pub pool: f64,
    /// Part of the pool per second (`data.misc.EnergyShieldRechargeBase`).
    pub base_rate: f64,
    pub inc: f64,
    pub more: f64,
    pub recovery_rate: f64,
    /// Recharge per second, rounded.
    pub total: f64,
}

/// `breakdown.EnergyShieldRecharge` and `breakdown.LifeRecharge` (`CalcDefence.lua:1766-1803`).
pub(in crate::calc) fn recharge(b: &mut Breakdowns, name: &str, recharge: &Recharge) {
    let base = recharge.pool * recharge.base_rate;
    let rate = base * (1.0 + recharge.inc / 100.0) * recharge.more;
    let mut lines = Vec::new();
    let base_text = format!(
        "{} ^8({}% per second)",
        f(base, 1),
        f(recharge.base_rate * 100.0, 1)
    );
    MultiChain::new(Some((base_text, base)))
        .label("Recharge rate:")
        .factor(
            format!("{} ^8(increased/reduced)", f(1.0 + recharge.inc / 100.0, 2)),
            1.0 + recharge.inc / 100.0,
        )
        .factor(
            format!("{} ^8(more/less)", f(recharge.more, 2)),
            recharge.more,
        )
        .total(format!("= {} ^8per second", f(rate, 1)))
        .write(&mut lines);
    MultiChain::new(Some((f(rate, 1), rate)))
        .label("Effective Recharge rate:")
        .factor(
            format!(
                "{} ^8(recovery rate modifier)",
                f(recharge.recovery_rate, 2)
            ),
            recharge.recovery_rate,
        )
        .total(format!("= {} ^8per second", f(recharge.total, 1)))
        .write(&mut lines);
    b.set(name, lines);
}

/// `breakdown.EnergyShieldRechargeDelay` (`CalcDefence.lua:1806-1815`): the base delay, the
/// faster start divisor, and the delay.
pub(in crate::calc) fn recharge_delay(b: &mut Breakdowns, base: f64, faster: f64, delay: f64) {
    if ne(delay, base) {
        b.set(
            "EnergyShieldRechargeDelay",
            vec![
                format!("{}s ^8(base)", f(base, 2)),
                format!("/ {} ^8(faster start)", f(faster, 2)),
                format!("= {}s", f(delay, 2)),
            ],
        );
    }
}

/// `breakdown[damageType..recoupType.."Recoup"]` (`calcRecoup`, `CalcDefence.lua:773-787`).
/// `seconds` is the duration of the recoup.
pub(in crate::calc) fn recoup(
    b: &mut Breakdowns,
    name: String,
    (base, rate_mod, value): (f64, f64, f64),
    seconds: f64,
) {
    let lines = if ne(rate_mod, 1.0) {
        vec![
            format!("{}% ^8(base)", d(base)),
            format!("* {} ^8(recovery rate modifier)", f(rate_mod, 2)),
            format!("= {}% over {} seconds", f(value, 1), d(seconds)),
        ]
    } else {
        vec![format!("{}% over {} seconds", d(value), d(seconds))]
    };
    b.set(name, lines);
}

/// `breakdown["PhysicalDamageMitigated"..resource.."PseudoRecoup"]` (`CalcDefence.lua:1858-1868`).
/// `regen_mod` is the regeneration rate modifier, with the increased and more modifiers.
pub(in crate::calc) fn pseudo_recoup(
    b: &mut Breakdowns,
    resource: &str,
    (base, regen_mod, rate_mod): (f64, (f64, f64), f64),
    (value, duration): (f64, f64),
) {
    let (inc, more) = regen_mod;
    let mut lines = Vec::new();
    if ne(rate_mod, 1.0) || inc != 0.0 || ne(more, 1.0) {
        lines.push(format!("{}% ^8(base)", d(base)));
        if inc != 0.0 || ne(more, 1.0) {
            lines.push(format!(
                "* {} ^8(regeneration rate modifier)",
                f((1.0 + inc / 100.0) * more, 2)
            ));
        }
        if ne(rate_mod, 1.0) {
            lines.push(format!("* {} ^8(recovery rate modifier)", f(rate_mod, 2)));
        }
    }
    lines.push(format!("= {}% over {} seconds", f(value, 1), d(duration)));
    b.set(
        format!("PhysicalDamageMitigated{resource}PseudoRecoup"),
        lines,
    );
}

/// `breakdown.EffectiveMovementSpeedMod` (`CalcDefence.lua:1899-1906`).
pub(in crate::calc) fn movement_speed(b: &mut Breakdowns, speed: f64, action: f64, total: f64) {
    let mut lines = Vec::new();
    MultiChain::new(None)
        .factor(
            format!("{} ^8(movement speed modifier)", f(speed, 3)),
            speed,
        )
        .factor(
            format!("{} ^8(action speed modifier)", f(action, 2)),
            action,
        )
        .total(format!(
            "= {} ^8(effective movement speed modifier)",
            f(total, 3)
        ))
        .write(&mut lines);
    b.set("EffectiveMovementSpeedMod", lines);
}
