//! Decay that the hits of the main skill inflict (`CalcOffence.lua:6324`).

use super::{NO_BOSS, eval_skill};
use crate::common::builders::num;
use crate::common::{eval_build_with_data, fire_spell};
use crate::skills::minions::summoned::minion_data;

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

#[test]
fn a_minion_inflicts_the_decay_of_the_player() -> Result<(), String> {
    // Upstream gives every skill the `SkillData` of the player, also the skill of a minion
    // (`CalcActiveSkill.lua:921-923`), and Full DPS adds the Decay DPS of each actor in its own
    // row (`Calcs.lua:169`, `:459-462`).
    let group = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;
    let config = format!(r#"{NO_BOSS}<Input name="customMods" string="{DECAY}"/>"#);
    let out = eval_build_with_data(&minion_data(), "", group, &config)?;
    assert_eq!(num(&out, "Minion.DecayDPS")?, 700.0);
    assert_eq!(num(&out, "Minion.TotalDotDPS")?, 700.0);
    let decay: Vec<_> = out
        .full_dps_parts
        .iter()
        .filter(|part| part.name.contains("DoT") || part.name.contains("Decay"))
        .map(|part| (part.name.as_str(), part.dps))
        .collect();
    assert_eq!(decay, [("Full Decay DPS", 1400.0)]);
    assert_eq!(num(&out, "FullDotDPS")?, 1400.0);
    Ok(())
}
