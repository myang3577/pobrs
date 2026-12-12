//! The output table of each weapon pass of an attack (`output.MainHand` and `output.OffHand`), and
//! the stats that `combineStat` combines from them.

use serde_json::json;

use crate::common::builders::{
    DUAL_MACE_ITEMS, eval_fixture, mapped_skill, num, tree_and_constants, weapon_base,
};
use crate::common::gem_slot;
use pob_poe2::calc::CalcOutput;

/// An attack with a main hand of 1 and an off hand of 3 attacks per second, and `mods`.
fn dual_wield(mods: &str) -> Result<CalcOutput, String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let skill = mapped_skill(
        "DualStrike",
        None,
        &["Attack", "Melee"],
        &["attack", "hit", "melee"],
        &json!([]),
        &json!({}),
    );
    let bases = json!([
        weapon_base("Slow Mace", "One Hand Mace", 50.0, 50.0, 1.0, None),
        weapon_base("Fast Mace", "One Hand Mace", 50.0, 50.0, 3.0, None)
    ]);
    let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
    eval_fixture(
        &tree,
        &constants,
        (&json!([]), &bases, &json!([skill])),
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

/// Each weapon has its own stored damage, ailment chances, and hit effects.
#[test]
fn each_weapon_has_its_damage_and_ailment_stats() -> Result<(), String> {
    let out = dual_wield("")?;
    let main = num(&out, "MainHand.PhysicalStoredHitAvg")?;
    assert!(main > 0.0);
    assert_eq!(num(&out, "OffHand.PhysicalStoredHitAvg")?, main);
    for hand in ["MainHand", "OffHand"] {
        assert_eq!(num(&out, &format!("{hand}.ScaledDamageEffect"))?, 1.0);
        assert_eq!(num(&out, &format!("{hand}.FreezeDurationMod"))?, 1.0);
        assert!(
            out.number(&format!("{hand}.chillMinimumThreshold"))
                .is_some()
        );
        assert!(out.number(&format!("{hand}.TotalDPS")).is_some());
    }
    Ok(())
}
