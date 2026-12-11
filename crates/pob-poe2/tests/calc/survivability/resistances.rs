//! Defences that depend on a resistance, and resistance that gives another resistance.

use super::eval_mods;
use crate::common::builders::num;

#[test]
fn uncapped_resistance_can_increase_a_defence() -> Result<(), String> {
    // A quest gives 10% and the final act takes 60%.
    let mods = ["+100 to Armour", "+150% to Fire Resistance"];
    assert_eq!(num(&eval_mods(&mods)?, "Armour")?, 100.0);
    let line = "Armour is increased by Uncapped Fire Resistance";
    let out = eval_mods(&[mods[0], mods[1], line])?;
    assert_eq!(num(&out, "FireResist")?, 75.0);
    assert_eq!(num(&out, "FireResistTotal")?, 100.0);
    assert_eq!(num(&out, "Armour")?, 200.0);
    Ok(())
}

#[test]
fn fire_resistance_can_also_give_cold_and_lightning_resistance() -> Result<(), String> {
    // A quest gives another 10%.
    let fire = "+30% to Fire Resistance";
    let line = "Modifiers to Fire Resistance also grant Cold and Lightning Resistance at 50% of their value";
    let plain = eval_mods(&[fire])?;
    let out = eval_mods(&[fire, line])?;
    for stat in ["ColdResist", "LightningResist"] {
        assert_eq!(num(&out, stat)? - num(&plain, stat)?, 20.0, "{stat}");
    }
    assert_eq!(num(&out, "FireResist")?, num(&plain, "FireResist")?);
    Ok(())
}
