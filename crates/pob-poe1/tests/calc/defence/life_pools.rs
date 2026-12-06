//! Life reservation, life percentages, and armour conversion into life.

use serde_json::json;

use crate::{Gear, Spec, TestResult, constants, data, item, run};

use crate::calc::fixtures::{START_NODE, assert_close, eval_main, mapping_entry, with_mods};

/// `ManaCancellableReservation` of a 50% mana reservation aura.
fn determination_cancellable(flagged: bool) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let det = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Determination")
        .ok_or("missing Determination")?;
    if flagged {
        det.stat_sets[0].stat_map.insert(
            "base_physical_damage_reduction_rating".to_owned(),
            mapping_entry(
                "HasUncancellableReservation",
                "FLAG",
                &json!(true),
                0,
                &json!([]),
            )?,
        );
    }
    let out = eval_main(
        &bundle,
        &constants()?,
        &Spec {
            groups: r#"<Skill enabled="true" slot=""><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/></Skill>"#,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    Ok(out.stat("ManaCancellableReservation"))
}

#[test]
fn uncancellable_skill_reservation_is_tracked() -> TestResult {
    assert_close(determination_cancellable(false)?, 100.0);
    assert_close(determination_cancellable(true)?, 50.0);
    Ok(())
}

#[test]
fn low_and_full_life_percentages_read_base_modifiers() -> TestResult {
    let default = with_mods(&[], &[])?;
    assert_eq!(default.stat("LowLifePercentage"), 50.0);
    assert_eq!(default.stat("FullLifePercentage"), 100.0);
    let mods = [
        ("LowLifePercentage", "BASE", json!(0.35)),
        ("FullLifePercentage", "BASE", json!(0.9)),
    ];
    let low = r#"<Input name="conditionLowLife" boolean="true"/>"#;
    let out = with_mods(&mods, &[low])?;
    assert_close(out.stat("LowLifePercentage"), 35.0);
    assert_close(out.stat("FullLifePercentage"), 90.0);
    // The recoverable life while on low life uses the threshold and not a fixed half.
    assert_close(out.stat("LifeRecoverable"), out.stat("Life") * 0.35);
    assert_eq!(out.flags.get("CappingLife"), Some(&true));
    assert!(!default.flags.contains_key("CappingLife"));
    Ok(())
}

#[test]
fn reservation_below_the_low_life_threshold_sets_no_cap_flag() -> TestResult {
    let out = with_mods(
        &[("ExtraLifeReserved", "BASE", json!(60.0))],
        &[r#"<Input name="conditionLowLife" boolean="true"/>"#],
    )?;
    assert_close(out.stat("LifeRecoverable"), out.stat("LifeUnreserved"));
    assert!(!out.flags.contains_key("CappingLife"));
    Ok(())
}

#[test]
fn petrified_blood_sets_the_missing_unreserved_life() -> TestResult {
    let plain = with_mods(&[], &[])?;
    assert_eq!(plain.stat("MissingUnreservedLifePercent"), 0.0);
    let blood = r#"<Input name="conditionAffectedByPetrifiedBlood" boolean="true"/>"#;
    let out = with_mods(&[], &[blood])?;
    assert_close(out.stat("MissingUnreservedLifePercent"), 50.0);
    let over = with_mods(
        &[("MissingUnreservedLifePercent", "OVERRIDE", json!(20.0))],
        &[blood],
    )?;
    assert_eq!(over.stat("MissingUnreservedLifePercent"), 20.0);
    Ok(())
}

#[test]
fn life_taken_from_reservations_uses_the_cancellable_share() -> TestResult {
    let out = with_mods(&[("DamageInsteadReservesLife", "FLAG", json!(true))], &[])?;
    let share = out.stat("LifeCancellableReservation") / 100.0;
    assert_close(
        out.stat("LifeRecoverable"),
        (share * out.stat("Life")).max(1.0),
    );
    Ok(())
}

#[test]
fn armour_energy_shield_converts_to_life() -> TestResult {
    let gear = [Gear {
        slot: "Body Armour",
        text: item(
            "Plate Vest",
            &[
                "+50 to maximum Energy Shield",
                "Gain maximum Life instead of maximum Energy Shield from equipped Armour Items",
            ],
        ),
    }];
    let plain = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &["+50 to maximum Energy Shield"]),
    }];
    let base = run(
        &Spec {
            gear: &plain,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    let converted = run(
        &Spec {
            gear: &gear,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert!(base.stat("EnergyShield") > 0.0);
    assert_eq!(converted.stat("EnergyShield"), 0.0);
    assert!(converted.stat("Life") > base.stat("Life"));
    Ok(())
}
