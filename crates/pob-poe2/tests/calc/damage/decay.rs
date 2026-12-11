//! Decay that the hits of the main skill inflict (`CalcOffence.lua:6324`).

use super::eval_skill;
use crate::common::builders::num;
use crate::common::fire_spell;

const DECAY: &str = "Your Hits inflict Decay, dealing 700 Chaos Damage per second for 8 seconds";

#[test]
fn decay_adds_chaos_damage_over_time() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let plain = eval_skill(&bolt, &[], "")?;
    let out = eval_skill(&bolt, &[DECAY], "")?;
    assert_eq!(num(&out, "DecayDPS")?, 700.0);
    assert_eq!(num(&out, "DecayDuration")?, 8.0);
    let gain = num(&out, "TotalDotDPS")? - num(&plain, "TotalDotDPS")?;
    assert!((gain - 700.0).abs() < 1e-9, "gain {gain}");
    Ok(())
}

#[test]
fn chaos_damage_and_resistance_change_decay() -> Result<(), String> {
    let mods = [DECAY, "50% increased Chaos Damage"];
    let resist = r#"<Input name="enemyChaosResist" number="20"/>"#;
    let out = eval_skill(&fire_spell("Bolt", 100.0, 100.0), &mods, resist)?;
    assert_eq!(num(&out, "DecayEffMult")?, 0.8);
    assert_eq!(num(&out, "DecayDPS")?.round(), 840.0);
    Ok(())
}

#[test]
fn the_highest_decay_applies() -> Result<(), String> {
    let lower = DECAY.replace("700", "300");
    let out = eval_skill(&fire_spell("Bolt", 100.0, 100.0), &[DECAY, &lower], "")?;
    assert_eq!(num(&out, "DecayDPS")?, 700.0);
    Ok(())
}
