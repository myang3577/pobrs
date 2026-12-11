//! Chances to deal double and triple damage.

use super::{eval_skill, spell};
use crate::common::builders::num;
use crate::skills::skill_base_mods::base_mod;

#[test]
fn double_and_triple_damage_multiply_the_hit() -> Result<(), String> {
    let average = |mods: &[serde_json::Value]| -> Result<f64, String> {
        num(
            &eval_skill(&spell("SpellTest", &[], mods))?,
            "AverageDamage",
        )
    };
    let plain = average(&[])?;
    let double = base_mod("DoubleDamageChance", "BASE", 50.0);
    let triple = base_mod("TripleDamageChance", "BASE", 20.0);
    let with_double = average(std::slice::from_ref(&double))?;
    assert!((with_double / plain - 1.5).abs() < 1e-9);
    // Triple damage replaces double damage in a fifth of the hits.
    let with_both = average(&[double, triple])?;
    assert!((with_both / plain - 1.8).abs() < 1e-9);
    Ok(())
}
