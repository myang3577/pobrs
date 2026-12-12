//! Life, mana, and resistances (`CalcPerform.lua` `doActorLifeMana`, `CalcDefence.lua`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{f, g, ne, num};

/// A pool from its base, increased, and more modifiers.
pub(in crate::calc) struct Pool {
    pub base: f64,
    pub inc: f64,
    pub more: f64,
    /// Percent of the pool that converts to another.
    pub conversion: f64,
    pub override_value: Option<f64>,
    pub total: f64,
}

/// `breakdown.Life` (`CalcPerform.lua:95-110`).
pub(in crate::calc) fn life(b: &mut Breakdowns, pool: &Pool) {
    if pool.inc == 0.0
        && !ne(pool.more, 1.0)
        && pool.conversion == 0.0
        && pool.override_value.is_none()
    {
        return;
    }
    let mut lines = scaled(pool);
    if let Some(value) = pool.override_value {
        lines.push(format!("= {} ^8(life override)", g(value)));
    }
    lines.push(format!("= {}", g(pool.total)));
    b.set("Life", lines);
}

/// `breakdown.Mana` (`CalcPerform.lua:117-133`).
pub(in crate::calc) fn mana(b: &mut Breakdowns, pool: &Pool) {
    if pool.inc == 0.0 && !ne(pool.more, 1.0) && pool.conversion == 0.0 {
        return;
    }
    let mut lines = scaled(pool);
    if pool.conversion != 0.0 {
        lines.push(format!(
            "x {} ^8(converted to Armour)",
            f(1.0 - pool.conversion / 100.0, 2)
        ));
    }
    lines.push(format!("= {}", g(pool.total)));
    b.set("Mana", lines);
}

fn scaled(pool: &Pool) -> Vec<String> {
    let mut lines = vec![format!("{} ^8(base)", g(pool.base))];
    if pool.inc != 0.0 {
        lines.push(format!(
            "x {} ^8(increased/reduced)",
            f(1.0 + pool.inc / 100.0, 2)
        ));
    }
    if ne(pool.more, 1.0) {
        lines.push(format!("x {} ^8(more/less)", f(pool.more, 2)));
    }
    lines
}

/// `breakdown[elem.."Resist"]` and `breakdown["Totem"..elem.."Resist"]`
/// (`CalcDefence.lua:637-647`).
pub(in crate::calc) fn resist(b: &mut Breakdowns, name: &str, (min, max, total): (f64, f64, f64)) {
    b.set(
        name,
        vec![
            format!("Min: {}%", num(min)),
            format!("Max: {}%", num(max)),
            format!("Total: {}%", num(total)),
        ],
    );
}
