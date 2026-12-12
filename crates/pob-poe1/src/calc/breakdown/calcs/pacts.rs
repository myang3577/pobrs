//! Breakdowns of the uptime of the pacts that empower spells (`CalcOffence.lua:2920-2960`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::f;

/// The values of the uptime of one pact.
pub(in crate::calc) struct PactUptime {
    /// Spells that one use of the pact empowers.
    pub count: f64,
    /// Casts per second that are not repeats.
    pub use_rate: f64,
    pub cooldown: f64,
    pub cast_time: f64,
    pub stored_uses: f64,
    /// Uptime, in percent.
    pub uptime: f64,
}

/// `breakdown[pactKey.."UpTimeRatio"]`, such as `BeidatUpTimeRatio`.
pub(in crate::calc) fn uptime(b: &mut Breakdowns, key: &str, pact: &PactUptime) {
    b.set(
        format!("{key}UpTimeRatio"),
        vec![
            format!("({} ^8(number of Empowered)", f(pact.count, 2)),
            format!(
                "/ {}) ^8(non-repeated casts per second)",
                f(pact.use_rate, 2)
            ),
            format!("/ ({} ^8(pact cooldown)", f(pact.cooldown, 2)),
            format!("+ {}) ^8(pact cast time)", f(pact.cast_time, 2)),
            format!("* {} ^8(stored uses)", f(pact.stored_uses, 2)),
            format!("= {}%", f(pact.uptime, 2)),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, PactUptime, uptime};

    #[test]
    fn pact_uptime_gives_upstream_text() {
        let mut b = Breakdowns::default();
        let pact = PactUptime {
            count: 8.0,
            use_rate: 2.2,
            cooldown: 4.03,
            cast_time: 0.5,
            stored_uses: 1.0,
            uptime: 80.29,
        };
        uptime(&mut b, "Beidat", &pact);
        let lines = b.get("BeidatUpTimeRatio").map(|x| x.lines.clone());
        assert_eq!(
            lines.unwrap_or_default(),
            [
                "(8.00 ^8(number of Empowered)",
                "/ 2.20) ^8(non-repeated casts per second)",
                "/ (4.03 ^8(pact cooldown)",
                "+ 0.50) ^8(pact cast time)",
                "* 1.00 ^8(stored uses)",
                "= 80.29%",
            ]
        );
    }
}
