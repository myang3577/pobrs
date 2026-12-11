//! Damage over time that the modifiers of the character deal to it.

use super::eval_mods;
use crate::common::builders::num;

#[test]
fn damage_taken_per_second_lowers_the_net_recovery() -> Result<(), String> {
    let out = eval_mods(&["100 Chaos Damage taken per second"])?;
    assert_eq!(num(&out, "ChaosBuildDegen")?, 100.0);
    assert_eq!(num(&out, "TotalBuildDegen")?, 100.0);
    assert_eq!(
        num(&out, "NetLifeRegen")?,
        num(&out, "LifeRegenRecovery")? - 100.0
    );
    Ok(())
}

#[test]
fn resistance_lowers_the_damage_taken_per_second() -> Result<(), String> {
    let out = eval_mods(&[
        "100 Chaos Damage taken per second",
        "+25% to Chaos Resistance",
    ])?;
    assert_eq!(num(&out, "TotalBuildDegen")?, 75.0);
    Ok(())
}
