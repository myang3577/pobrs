//! Leech caps, regeneration, recharge, and recoup (`CalcDefence.lua` `calcs.defence`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{Breakdowns, MultiChain};

/// `breakdown.Max<Resource>LeechRate` (`CalcDefence.lua:1252-1275`).
pub(in crate::calc) fn leech_cap(b: &mut Breakdowns, resource: &str, pool: f64, percent: f64) {
    let (name, label) = match resource {
        "Life" => ("MaxLifeLeechRate", "life"),
        "Mana" => ("MaxManaLeechRate", "mana"),
        _ => ("MaxEnergyShieldLeechRate", "energy shield"),
    };
    b.set(
        name,
        vec![
            format!("{} ^8(maximum {label})", d(pool)),
            format!(
                "x {}% ^8(percentage of {label} to maximum leech rate)",
                d(percent)
            ),
            format!("= {}", f(pool * percent / 100.0, 1)),
        ],
    );
}

/// Regeneration of one resource and what changes it.
pub(in crate::calc) struct Regen {
    /// Name of the resource with spaces, such as `Energy Shield`.
    pub name: &'static str,
    pub base: f64,
    pub inc: f64,
    pub more: f64,
    pub rate_mod: f64,
    /// Regeneration per second.
    pub per_second: f64,
    pub unaffected: bool,
    pub degen: f64,
    pub recovery: f64,
    pub total: f64,
}

/// `breakdown[resource.."RegenRecovery"]` (`CalcDefence.lua:1342-1364`).
pub(in crate::calc) fn regen(b: &mut Breakdowns, key: &str, regen: &Regen) {
    let mut lines = Vec::new();
    MultiChain::new(Some((format!("{} ^8(base)", f(regen.base, 1)), regen.base)))
        .label(&format!("{} Regeneration:", regen.name))
        .factor(
            format!("{} ^8(increased/reduced)", f(1.0 + regen.inc / 100.0, 2)),
            1.0 + regen.inc / 100.0,
        )
        .factor(format!("{} ^8(more/less)", f(regen.more, 2)), regen.more)
        .factor(
            format!("{} ^8(recovery rate modifier)", f(regen.rate_mod, 2)),
            regen.rate_mod,
        )
        .total(format!("= {} ^8per second", f(regen.per_second, 1)))
        .write(&mut lines);
    if regen.unaffected {
        lines.push(format!("Unaffected by {} Regen", regen.name));
    }
    if regen.degen != 0.0 {
        let shown = if regen.unaffected {
            0.0
        } else {
            regen.per_second
        };
        lines.push(format!("- {} ^8(degen)", f(regen.degen, 1)));
        lines.push(format!("= {} ^8per second", f(shown - regen.degen, 1)));
    }
    if regen.recovery != 0.0 {
        lines.push(format!("+ {} ^8(recovery)", f(regen.recovery, 1)));
        lines.push(format!("= {} ^8per second", f(regen.total, 1)));
    }
    b.set(format!("{key}RegenRecovery"), lines);
}

/// `breakdown.LifeRecharge` or `breakdown.EnergyShieldRecharge` (`CalcDefence.lua:1377-1414`):
/// `(pool, base, inc, more)`, the rate modifier, and the recharge before and after it.
pub(in crate::calc) fn recharge(
    b: &mut Breakdowns,
    key: &str,
    (pool, base, inc, more): (f64, f64, f64, f64),
    (rate_mod, recharge, total): (f64, f64, f64),
) {
    let mut lines = Vec::new();
    MultiChain::new(Some((
        format!("{} ^8({}% per second)", f(pool * base, 1), d(base * 100.0)),
        pool * base,
    )))
    .label("Recharge rate:")
    .factor(
        format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
        1.0 + inc / 100.0,
    )
    .factor(format!("{} ^8(more/less)", f(more, 2)), more)
    .total(format!("= {} ^8per second", f(recharge, 1)))
    .write(&mut lines);
    MultiChain::new(Some((f(recharge, 1), recharge)))
        .label("Effective Recharge rate:")
        .factor(
            format!("{} ^8(recovery rate modifier)", f(rate_mod, 2)),
            rate_mod,
        )
        .total(format!("= {} ^8per second", f(total, 1)))
        .write(&mut lines);
    b.set(format!("{key}Recharge"), lines);
}

/// `breakdown.EnergyShieldRechargeDelay` and `breakdown.WardRechargeDelay`
/// (`CalcDefence.lua:1416-1424`, `1552-1560`), when the delay is not the base.
pub(in crate::calc) fn recharge_delay(
    b: &mut Breakdowns,
    name: &str,
    (base, faster, delay): (f64, f64, f64),
) {
    if !ne(delay, base) {
        return;
    }
    b.set(
        name,
        vec![
            format!("{}s ^8(base)", f(base, 2)),
            format!("/ {} ^8(faster start)", f(1.0 + faster / 100.0, 2)),
            format!("= {}s", f(delay, 2)),
        ],
    );
}

/// One recoup and what scales it.
pub(in crate::calc) struct Recoup {
    pub base: f64,
    pub inc: f64,
    pub more: f64,
    pub rate_mod: f64,
    pub value: f64,
    pub seconds: f64,
}

/// `breakdown[recoupType.."Recoup"]` and `breakdown[damageType..recoupType.."Recoup"]`
/// (`CalcDefence.lua:1457-1505`). `typed` is whether the recoup is of one damage type.
pub(in crate::calc) fn recoup(b: &mut Breakdowns, name: &str, recoup: &Recoup, typed: bool) {
    let mut lines = vec![format!("{}% ^8(base)", d(recoup.base))];
    if ne(recoup.inc, 1.0) {
        lines.push(format!("x {} (increased/reduced)", f(recoup.inc, 2)));
    }
    if ne(recoup.more, 1.0) {
        lines.push(format!("x {} (more/less)", f(recoup.more, 2)));
    }
    let over = format!("{}% over {} seconds", f(recoup.value, 1), d(recoup.seconds));
    if ne(recoup.rate_mod, 1.0) {
        lines.push(format!(
            "* {} ^8(recovery rate modifier)",
            f(recoup.rate_mod, 2)
        ));
        lines.push(format!("= {over}"));
    } else if typed {
        lines.push(format!("= {over}"));
    } else {
        lines.push(over);
    }
    b.set(name, lines);
}

/// `breakdown["PhysicalDamageMitigated"..resource.."PseudoRecoup"]` (`CalcDefence.lua:1532-1545`):
/// the base, the regeneration modifiers, the rate modifier, the amount, and the duration.
pub(in crate::calc) fn pseudo_recoup(
    b: &mut Breakdowns,
    name: &str,
    (base, inc, more, rate_mod): (f64, f64, f64, f64),
    (amount, duration): (f64, f64),
) {
    let mut lines = Vec::new();
    let regen = inc != 0.0 || ne(more, 1.0);
    if ne(rate_mod, 1.0) || regen {
        lines.push(format!("{}% ^8(base)", d(base)));
        if regen {
            let regen_mod = (1.0 + inc / 100.0) * more;
            lines.push(format!(
                "* {} ^8(regeneration rate modifier)",
                f(regen_mod, 2)
            ));
        }
        if ne(rate_mod, 1.0) {
            lines.push(format!("* {} ^8(recovery rate modifier)", f(rate_mod, 2)));
        }
    }
    lines.push(format!("= {}% over {} seconds", f(amount, 1), d(duration)));
    b.set(name, lines);
}
