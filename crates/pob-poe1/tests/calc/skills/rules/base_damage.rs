//! Base damage of skills that does not come from the gem level.

use serde_json::json;

use super::{base_mod, bundle_with, calculate, skill_data};
use crate::TestResult;
use crate::calc::fixtures::assert_close;

#[test]
fn a_corpse_explosion_adds_a_part_of_the_life_of_the_corpse() -> TestResult {
    let bundle = bundle_with("CorpseSpell", |skill| {
        skill["base_mods"] = json!(skill_data(&[
            ("explodeCorpse", json!(true)),
            ("corpseExplosionLifeMultiplier", json!(0.05)),
        ]));
    })?;
    // A monster of the test data has 100 life.
    let out = calculate(&bundle, "CorpseSpell", 1)?;
    assert_close(out.stat("FireHitAverage"), 15.0);
    Ok(())
}

#[test]
fn dark_pact_adds_a_part_of_the_life_as_chaos_damage() -> TestResult {
    let bundle = bundle_with("DarkPact", |skill| {
        skill["parts"] = json!(vec![json!({ "name": "", "flags": {} }); 2]);
        skill["base_mods"] = json!(skill_data(&[("lifeDealtAsChaos", json!(10))]));
    })?;
    let own_life = calculate(&bundle, "DarkPact", 1)?;
    assert_close(
        own_life.stat("ChaosMinBase"),
        own_life.stat("Life") * 10.0 / 100.0,
    );
    // Without a configured skeleton life, the skeleton adds no damage.
    let skeleton = calculate(&bundle, "DarkPact", 2)?;
    assert_eq!(skeleton.stat("ChaosMinBase"), 0.0);
    Ok(())
}

#[test]
fn sacrificed_life_is_added_chaos_damage() -> TestResult {
    let bundle = bundle_with("SacrificeSpell", |skill| {
        skill["base_mods"] = json!(skill_data(&[
            ("sacrificeLifePercent", json!(20)),
            ("sacrificeLifeAsChaos", json!(50)),
        ]));
    })?;
    let out = calculate(&bundle, "SacrificeSpell", 1)?;
    assert_close(
        out.stat("ChaosMinBase"),
        (out.stat("LifeUnreserved") * 0.1).floor(),
    );
    Ok(())
}

#[test]
fn final_repeat_sums_the_damage_of_all_repeats() -> TestResult {
    let bundle = bundle_with("RepeatSpell", |skill| {
        skill["base_mods"] = json!([
            base_mod("RepeatCount", "BASE", &json!(3)),
            base_mod("OnlyFinalRepeat", "FLAG", &json!(true)),
            base_mod("FinalRepeatSumsDamage", "FLAG", &json!(true)),
        ]);
    })?;
    let out = calculate(&bundle, "RepeatSpell", 1)?;
    assert_close(out.stat("FireHitAverage"), 40.0);
    // Only one of the four repeats hits.
    assert_close(out.stat("TotalDPS"), 10.0 * out.stat("Speed"));
    Ok(())
}

#[test]
fn chaos_damage_can_use_the_highest_resistance() -> TestResult {
    let bundle = bundle_with("HighestResistance", |skill| {
        let mut mods = skill_data(&[("ChaosMin", json!(10)), ("ChaosMax", json!(10))]);
        mods.push(base_mod(
            "ChaosDamageUsesHighestResistance",
            "FLAG",
            &json!(true),
        ));
        skill["base_mods"] = json!(mods);
    })?;
    // The cold resistance of 50% applies instead of the chaos resistance of 0%.
    let out = calculate(&bundle, "HighestResistance", 1)?;
    assert_close(out.stat("ChaosHitAverage"), 5.0);
    Ok(())
}
