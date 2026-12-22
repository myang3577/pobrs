//! Life reservation, life percentages, and armor conversion into life.

use serde_json::json;

use crate::{Gear, Spec, TestResult, constants, data, item, run};

use crate::calc::fixtures::{
    START_NODE, assert_close, constants_with_marauder, eval_main, mapping_entry, with_mods,
};

/// `ManaCancellableReservation` of a 50% mana reservation aura.
fn determination_cancelable(flagged: bool) -> Result<f64, Box<dyn std::error::Error>> {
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
fn base_life_and_mana_come_from_the_class_row_of_the_characters_table() -> TestResult {
    let pools = |life: u32, mana: u32| -> Result<(f64, f64), Box<dyn std::error::Error>> {
        let constants = constants_with_marauder(|marauder| {
            marauder.base_max_life = life;
            marauder.base_max_mana = mana;
        })?;
        let out = eval_main(&data()?, &constants, &Spec::default(), &[START_NODE])?;
        Ok((out.stat("Life"), out.stat("Mana")))
    };
    let (life, mana) = pools(38, 34)?;
    let (more_life, more_mana) = pools(138, 84)?;
    assert_close(more_life - life, 100.0);
    assert_close(more_mana - mana, 50.0);
    Ok(())
}

#[test]
fn uncancelable_skill_reservation_is_tracked() -> TestResult {
    assert_close(determination_cancelable(false)?, 100.0);
    assert_close(determination_cancelable(true)?, 50.0);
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
    let blood = ("Condition:AffectedByPetrifiedBlood", "FLAG", json!(true));
    let out = with_mods(std::slice::from_ref(&blood), &[])?;
    assert_close(out.stat("MissingUnreservedLifePercent"), 50.0);
    let over = with_mods(
        &[
            ("MissingUnreservedLifePercent", "OVERRIDE", json!(20.0)),
            blood,
        ],
        &[],
    )?;
    assert_eq!(over.stat("MissingUnreservedLifePercent"), 20.0);
    Ok(())
}

#[test]
fn life_taken_from_reservations_uses_the_cancelable_share() -> TestResult {
    let out = with_mods(&[("DamageInsteadReservesLife", "FLAG", json!(true))], &[])?;
    let share = out.stat("LifeCancellableReservation") / 100.0;
    assert_close(
        out.stat("LifeRecoverable"),
        (share * out.stat("Life")).max(1.0),
    );
    Ok(())
}

#[test]
fn armor_energy_shield_converts_to_life() -> TestResult {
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

#[test]
fn ryslatha_charge_generation_snapshots_before_active_life_flask_condition() -> TestResult {
    let mut bundle = data()?;
    crate::calc::skill_fixtures::add_divine_life_flask(&mut bundle)?;
    let ryslatha = bundle
        .pantheons
        .iter_mut()
        .find(|god| god.id == "Ryslatha")
        .and_then(|god| god.souls.first_mut())
        .ok_or("missing Ryslatha")?;
    ryslatha.lines = vec![
        "Life Flasks gain 3 Charges every 3 seconds if you haven't used a Life Flask Recently"
            .to_owned(),
    ];
    let bundle: pob_data_gen::game_data::GameDataBundle =
        serde_json::from_value(serde_json::to_value(&bundle)?)?;
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Divine Life Flask", &[]),
    }];
    let out = crate::calc::fixtures::eval_bundle(
        &Spec {
            gear: &gear,
            config: &[r#"<Input name="pantheonMinorGod" string="Ryslatha"/>"#],
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?;
    // Active life flask sets `UsingLifeFlask` after flask charge generation is snapshotted, so
    // Soul of Ryslatha's 3/3 = 1.0/s still counts toward `LifeFlaskChargeGen`.
    assert_close(out.stat("LifeFlaskChargeGen"), 1.0);
    Ok(())
}

#[test]
fn petrified_blood_ceils_cumulative_prevention_after_each_drain_step() -> TestResult {
    // 100 life, 40% prevented below half (50), 31-damage hits: per-step ceilings accumulate
    // 0 -> ceil(4.8)=5 -> ceil(5+12.4)=18 -> ceil(18+15.33)=34 (a single final ceil gives 33).
    let mods = [
        ("Life", "OVERRIDE", json!(100.0)),
        ("LifeLossBelowHalfPrevented", "BASE", json!(40.0)),
        ("LifeLossBelowHalfLost", "BASE", json!(73.0)),
    ];
    let config = [
        r#"<Input name="enemyDamageType" string="Physical"/>"#,
        r#"<Input name="enemyPhysicalHitDamage" number="31"/>"#,
        r#"<Input name="enemyCritChance" number="0"/>"#,
    ];
    let out = with_mods(&mods, &config)?;
    assert_close(out.stat("LifeBelowHalfLossLostOverTime"), 34.0);
    assert_close(out.stat("LifeLossLostMax"), 34.0 * 0.73 / 4.0);
    assert_close(
        out.stat("netLifeRecoupAndLossLostOverTimeMax"),
        -(34.0 * 0.73 / 4.0),
    );
    Ok(())
}

#[test]
fn vaal_arctic_armor_weakens_the_first_hits() -> TestResult {
    let plain = with_mods(&[], &[])?;
    let mods = [
        ("VaalArcticArmourMitigation", "MORE", json!(-50)),
        ("VaalArcticArmourMaxHits", "BASE", json!(3)),
    ];
    let out = with_mods(&mods, &[])?;
    let ratio = out.stat("FireMaximumHitTaken") / plain.stat("FireMaximumHitTaken");
    assert!((ratio - 2.0).abs() < 0.05, "{ratio}");
    Ok(())
}
