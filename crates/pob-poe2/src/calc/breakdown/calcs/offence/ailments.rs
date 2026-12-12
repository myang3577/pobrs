//! Ailments and poise buildups (`CalcOffence.lua:5317-6500`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{f, num};

use super::enemy_level_line;
use crate::calc::offence::PoiseDamage;
use crate::calc::setup::Env;

/// `breakdown[ailment.."Buildup"]` of a poise ailment (`CalcOffence.lua:5938-5958`).
pub(in crate::calc) fn buildup(
    b: &mut Breakdowns,
    env: &Env,
    ailment: &str,
    poise: f64,
    damage: &PoiseDamage,
    buildup: f64,
) {
    let (hit, crit) = (damage.hit, damage.crit);
    b.set(
        format!("{ailment}Buildup"),
        vec![
            enemy_level_line(env),
            format!("Enemy poise: {}", num(poise)),
            String::new(),
            format!("Regular Hit {ailment} buildup"),
            format!("Min: {}%", f(hit.0 * buildup, 1)),
            format!("Max: {}%", f(hit.1 * buildup, 1)),
            format!("Avg: {}%", f(hit.2 * buildup, 1)),
            String::new(),
            format!("Crit {ailment} buildup"),
            format!("Crit Min: {}%", f(crit.0 * buildup, 1)),
            format!("Crit Max: {}%", f(crit.1 * buildup, 1)),
            format!("Crit Avg: {}%", f(crit.2 * buildup, 1)),
            String::new(),
            format!("Average {ailment} buildup"),
            format!("= {}%", f(damage.average * buildup, 1)),
        ],
    );
}
