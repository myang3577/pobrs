//! The output table of each weapon pass of an attack (`output.MainHand` and `output.OffHand`), and
//! the stats that `combineStat` combines from them.

use serde_json::json;

use crate::common::builders::{
    DUAL_MACE_ITEMS, dual_mace_data, eval_fixture, num, tree_and_constants,
};
use crate::common::gem_slot;
use pob_poe2::calc::CalcOutput;

/// An attack with a main hand of 1 and an off hand of 3 attacks per second, and `mods`.
fn dual_wield(mods: &str) -> Result<CalcOutput, String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let (bases, skills) = dual_mace_data();
    let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
    eval_fixture(
        &tree,
        &constants,
        (&json!([]), &bases, &skills),
        DUAL_MACE_ITEMS,
        &gem_slot("DualStrike", false),
        &config,
    )
}

/// Each weapon has its own speed and time. The attack has the harmonic mean
/// (`combineStat("Speed", "HARMONICMEAN")`).
#[test]
fn each_weapon_has_its_own_speed() -> Result<(), String> {
    let out = dual_wield("")?;
    assert!((num(&out, "MainHand.Speed")? - 1.0).abs() < 1e-9);
    assert!((num(&out, "OffHand.Speed")? - 3.0).abs() < 1e-9);
    assert!((num(&out, "OffHand.Time")? - 1.0 / 3.0).abs() < 1e-9);
    assert!((num(&out, "Speed")? - 1.5).abs() < 1e-9);
    // The normal speed branch writes the repeats and the cast rate of each weapon.
    assert_eq!(num(&out, "MainHand.Repeats")?, 1.0);
    assert!((num(&out, "OffHand.CastRate")? - 3.0).abs() < 1e-9);
    assert_eq!(out.number("MainHand.TriggerTime"), None);
    Ok(())
}

/// Gain on hit of each weapon uses the hit rate of the attack, and the attack has the mean
/// (`combineStat(stat, "DPS")`, `CalcOffence.lua:4775`).
#[test]
fn each_weapon_has_its_own_gain_on_hit() -> Result<(), String> {
    let out = dual_wield("Gain 10 Life per enemy hit with attacks")?;
    let hit_rate = num(&out, "MainHand.HitChance")? / 100.0 * num(&out, "Speed")?;
    assert_eq!(num(&out, "MainHand.LifeOnHit")?, 10.0);
    assert_eq!(num(&out, "OffHand.LifeOnHit")?, 10.0);
    assert!((num(&out, "MainHand.LifeOnHitRate")? - 10.0 * hit_rate).abs() < 1e-9);
    let mean = f64::midpoint(
        num(&out, "MainHand.LifeOnHitRate")?,
        num(&out, "OffHand.LifeOnHitRate")?,
    );
    assert!((num(&out, "LifeOnHitRate")? - mean).abs() < 1e-9);
    Ok(())
}

/// Each weapon has the leech instances of half of the hits of an attack that alternates the
/// weapons (`CalcOffence.lua:4718-4724`).
#[test]
fn each_weapon_has_its_own_leech() -> Result<(), String> {
    let out = dual_wield("10% of Physical Attack Damage Leeched as Life")?;
    let duration = num(&out, "MainHand.LifeLeechDuration")?;
    assert!(duration > 0.0);
    let hand_hit_rate = num(&out, "MainHand.HitChance")? / 100.0 * num(&out, "Speed")? / 2.0;
    let instances = num(&out, "MainHand.LifeLeechInstances")?;
    assert!((instances - duration * hand_hit_rate).abs() < 1e-9);
    assert!(num(&out, "OffHand.LifeLeechAmountHitAvg")? > 0.0);
    assert_eq!(num(&out, "MainHand.LifeLeechInstantProportion")?, 0.0);
    Ok(())
}

/// Each weapon has its own stored damage, ailment chances, and hit effects, while per-hand and
/// combined `TotalDPS` use the combined harmonic-mean hit rate (`CalcOffence.lua:4812`).
#[test]
fn each_weapon_has_its_damage_and_ailment_stats() -> Result<(), String> {
    let out = dual_wield("")?;
    let main = num(&out, "MainHand.PhysicalStoredHitAvg")?;
    assert!(main > 0.0);
    assert_eq!(num(&out, "OffHand.PhysicalStoredHitAvg")?, main);
    let combined_speed = num(&out, "Speed")?;
    assert!((combined_speed - 1.5).abs() < 1e-9);
    for hand in ["MainHand", "OffHand"] {
        assert_eq!(num(&out, &format!("{hand}.ScaledDamageEffect"))?, 1.0);
        assert_eq!(num(&out, &format!("{hand}.FreezeDurationMod"))?, 1.0);
        assert!(
            out.number(&format!("{hand}.chillMinimumThreshold"))
                .is_some()
        );
        let avg_dmg = num(&out, &format!("{hand}.AverageDamage"))?;
        let hand_dps = num(&out, &format!("{hand}.TotalDPS"))?;
        assert!(
            (hand_dps - avg_dmg * combined_speed).abs() < 1e-9,
            "{hand}.TotalDPS = {hand_dps}, expected {}",
            avg_dmg * combined_speed
        );
    }
    let expected_total = f64::midpoint(
        num(&out, "MainHand.TotalDPS")?,
        num(&out, "OffHand.TotalDPS")?,
    );
    let total_dps = num(&out, "TotalDPS")?;
    assert!(
        (total_dps - expected_total).abs() < 1e-9,
        "TotalDPS = {total_dps}, expected {expected_total}"
    );
    Ok(())
}

/// Damaging ailment stacks and per-hand ailment DPS use the combined hit rate
/// (`CalcOffence.lua:5602-5607`), not each weapon's individual speed.
#[test]
fn dual_wield_ailment_dps_uses_combined_speed() -> Result<(), String> {
    let out = dual_wield("10% chance to inflict Bleeding on Hit")?;
    let combined_speed = num(&out, "Speed")?;
    assert!((combined_speed - 1.5).abs() < 1e-9);
    let hit_chance = num(&out, "MainHand.HitChance")? / 100.0;
    let duration = num(&out, "BleedDuration")?;
    let expected_stacks = hit_chance * 0.1 * duration * combined_speed;
    assert!(expected_stacks < 1.0, "expected partial stack uptime");
    assert!(
        (num(&out, "BleedStackPotential")? - expected_stacks).abs() < 1e-9,
        "BleedStackPotential = {}, expected {expected_stacks}",
        num(&out, "BleedStackPotential")?
    );
    let main_bleed = num(&out, "MainHand.BleedDPS")?;
    let off_bleed = num(&out, "OffHand.BleedDPS")?;
    let total_bleed = num(&out, "BleedDPS")?;
    assert!(main_bleed > 0.0);
    assert!(
        (main_bleed - off_bleed).abs() < 1e-9,
        "MainHand.BleedDPS ({main_bleed}) should equal OffHand.BleedDPS ({off_bleed})"
    );
    assert!((total_bleed - main_bleed).abs() < 1e-9);
    Ok(())
}

/// A weapon pass of a skill that is not a Slam has no Aftershock chance, and the attack has the
/// average of both, which is 0 (`combineStat("AftershockChance", "AVERAGE")`).
#[test]
fn attack_that_cannot_cause_aftershocks_averages_no_chance() -> Result<(), String> {
    let out = dual_wield("")?;
    assert_eq!(out.number("MainHand.AftershockChance"), None);
    assert_eq!(num(&out, "AftershockChance")?, 0.0);
    assert_eq!(num(&out, "AftershockEffect")?, 1.0);
    Ok(())
}

/// Each weapon has its own chill chance, which the attack does not combine
/// (`CalcOffence.lua:6466-6473`).
#[test]
fn chill_chance_stays_in_the_weapon_tables() -> Result<(), String> {
    let out = dual_wield("Adds 1000 to 2000 Cold Damage to Attacks")?;
    assert_eq!(num(&out, "MainHand.ChillChance")?, 100.0);
    assert_eq!(num(&out, "OffHand.ChillChance")?, 100.0);
    assert_eq!(out.number("ChillChance"), None);
    assert!(num(&out, "ChillDuration")? > 0.0);
    Ok(())
}
