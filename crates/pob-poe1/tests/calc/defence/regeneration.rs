//! Recovery, recharge, stun duration, debuff expiry, and recovery caps.

use serde_json::{Value, json};

use crate::{Gear, Node, START, Spec, TestResult, data, item, run, run_with_constants};

use crate::calc::fixtures::{
    ENERGY_SHIELD, START_NODE, assert_close, assert_ratio, run_with_mods, with_mods,
};

#[test]
fn energy_shield_recovery_cap_is_clamped_by_energy_shield() -> TestResult {
    let start = Node(START, "Marauder", "class_start", &[]);
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &[]),
    }];
    let high_armour = Node(
        2,
        "DivineShield",
        "keystone",
        &[
            "Cannot recover Energy Shield to above Armour",
            "+1000 to Armour",
            "+200 to maximum Energy Shield",
        ],
    );
    let out = run_with_constants(
        &Spec {
            gear: &gear,
            nodes: &[2],
            ..Spec::default()
        },
        &[start, high_armour],
    )?;
    assert_eq!(out.stat("Armour"), 1100.0);
    assert_eq!(out.stat("EnergyShield"), 202.0);
    assert_eq!(out.stat("EnergyShieldRecoveryCap"), 202.0);

    let low_armour = Node(
        3,
        "DivineShieldLow",
        "keystone",
        &[
            "Cannot recover Energy Shield to above Armour",
            "+200 to maximum Energy Shield",
        ],
    );
    let capped = run_with_constants(
        &Spec {
            gear: &gear,
            nodes: &[3],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), low_armour],
    )?;
    assert_eq!(capped.stat("EnergyShieldRecoveryCap"), 100.0);
    Ok(())
}

#[test]
fn pious_path_skips_transfer_when_source_recovery_rate_is_zero() -> TestResult {
    let pious = Node(
        2,
        "Pious",
        "notable",
        &[
            "Physical Damage Mitigated by Armour is Recouped as Life",
            "Life Regeneration is applied to Energy Shield instead",
            "100% reduced Life Recovery rate",
            "+1000 to Armour",
            "+100 to maximum Energy Shield",
        ],
    );
    // Verify finite ES recoup output when source life recovery rate is 0.
    let out = run_with_constants(
        &Spec {
            nodes: &[2],
            config: &[
                r#"<Input name="customMods" string="Life Regeneration applies to Energy Shield instead&#10;100% reduced Life Recovery rate&#10;10% of Damage Taken Recouped as Life&#10;Physical Damage Mitigated by Hits grants 10% Life Recoup"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE, pious],
    )?;
    assert!(out.stat("EnergyShieldRecoupRecoveryMax").is_finite());
    assert!(out.stat("EnergyShieldRecoupRecoveryAvg").is_finite());
    Ok(())
}

#[test]
fn recharge_delays_survive_a_full_faster_reduction() -> TestResult {
    let run_faster = |percent: f64| {
        run_with_mods(
            data()?,
            &[
                ("EnergyShieldRechargeFaster", "INC", json!(percent)),
                ("WardRechargeFaster", "INC", json!(percent)),
            ],
            &Spec {
                nodes: &[2],
                ..Spec::default()
            },
            &[START_NODE, ENERGY_SHIELD],
        )
    };
    let faster = run_faster(100.0)?;
    assert_eq!(faster.stat("EnergyShieldRechargeDelay"), 1.0);
    assert_eq!(faster.stat("WardRechargeDelay"), 1.0);
    let never = run_faster(-100.0)?;
    assert!(!never.stats.contains_key("EnergyShieldRechargeDelay"));
    assert!(!never.stats.contains_key("WardRechargeDelay"));
    Ok(())
}

#[test]
fn stun_duration_survives_zero_stun_recovery() -> TestResult {
    let normal = with_mods(&[], &[])?;
    assert!(normal.stat("StunDuration") > 0.0);
    let out = with_mods(&[("StunRecovery", "INC", json!(-100.0))], &[])?;
    assert!(!out.stats.contains_key("StunDuration"));
    assert!(!out.stats.contains_key("BlockDuration"));
    Ok(())
}

#[test]
fn regeneration_conversions_scale_the_source_increases() -> TestResult {
    let run_recharge = |mods: &[(&str, &str, Value)]| {
        run_with_mods(
            data()?,
            mods,
            &Spec {
                nodes: &[2],
                ..Spec::default()
            },
            &[START_NODE, ENERGY_SHIELD],
        )
    };
    let plain = run_recharge(&[("ManaRegen", "INC", json!(100.0))])?;
    let converted = run_recharge(&[
        ("ManaRegen", "INC", json!(100.0)),
        ("ManaRegenAppliesToEnergyShieldRecharge", "MAX", json!(50.0)),
    ])?;
    // 100% increased mana regeneration at 50% value is 50% increased recharge.
    assert_ratio(
        converted.stat("EnergyShieldRecharge"),
        plain.stat("EnergyShieldRecharge"),
        1.5,
    );
    Ok(())
}

#[test]
fn regeneration_conversions_see_nearby_rare_enemies() -> TestResult {
    let node = Node(
        3,
        "Recharge",
        "notable",
        &[
            "100% increased Mana Regeneration Rate while a Rare or Unique Enemy is Nearby",
            "Increases and Reductions to Mana Regeneration Rate also apply to Energy Shield Recharge Rate at 50% of their value",
        ],
    );
    let base = r#"<Input name="enemyIsBoss" string="None"/>"#;
    let nearby = r#"<Input name="multiplierNearbyRareOrUniqueEnemies" number="1"/>"#;
    let spec = Spec {
        nodes: &[2, 3],
        config: &[base],
        ..Spec::default()
    };
    let nodes = &[START_NODE, ENERGY_SHIELD, node];
    let plain = run(&spec, nodes)?;
    let converted = run(
        &Spec {
            config: &[base, nearby],
            ..spec
        },
        nodes,
    )?;
    assert_ratio(
        converted.stat("EnergyShieldRecharge"),
        plain.stat("EnergyShieldRecharge"),
        1.5,
    );
    Ok(())
}

#[test]
fn armour_scales_energy_shield_recharge() -> TestResult {
    let run_recharge = |extra: &[(&str, &str, Value)]| {
        let mut mods = vec![("Armour", "INC", json!(100.0))];
        mods.extend_from_slice(extra);
        run_with_mods(
            data()?,
            &mods,
            &Spec {
                nodes: &[2],
                ..Spec::default()
            },
            &[START_NODE, ENERGY_SHIELD],
        )
    };
    let plain = run_recharge(&[])?;
    let converted = run_recharge(&[
        ("ArmourAppliesToEnergyShieldRecharge", "FLAG", json!(true)),
        (
            "ImprovedArmourAppliesToEnergyShieldRecharge",
            "MAX",
            json!(20.0),
        ),
    ])?;
    assert_ratio(
        converted.stat("EnergyShieldRecharge"),
        plain.stat("EnergyShieldRecharge"),
        1.2,
    );
    Ok(())
}

#[test]
fn negative_debuff_expiration_keeps_durations_finite() -> TestResult {
    let node = Node(
        2,
        "Frozen",
        "notable",
        &["Debuffs on you expire 100% slower"],
    );
    let out = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    for (name, value) in &out.stats {
        assert!(value.is_finite(), "{name} is not finite");
    }
    Ok(())
}

#[test]
fn debuff_expiration_scales_durations() -> TestResult {
    let node = Node(2, "Slow", "notable", &["Debuffs on you expire 50% faster"]);
    let out = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_close(out.stat("DebuffExpirationRate"), 50.0);
    assert_close(out.stat("DebuffExpirationModifier"), 10_000.0 / 150.0);
    Ok(())
}

fn eval_node_with_config(
    node: Node,
    config: &[&str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    run_with_constants(
        &Spec {
            nodes: &[node.0],
            config,
            ..Spec::default()
        },
        &[START_NODE, node],
    )
}

#[test]
fn energy_shield_regeneration_can_depend_on_a_unique_enemy() -> TestResult {
    const NEARBY_REGEN: Node = Node(
        2,
        "Nearby Regen",
        "notable",
        &[
            "+1000 to maximum Energy Shield",
            "Regenerate 150 Energy Shield per second while a Rare or Unique Enemy is Nearby",
        ],
    );
    for (tier, regen) in [("Pinnacle", 150.0), ("None", 0.0)] {
        let config = format!(r#"<Input name="enemyIsBoss" string="{tier}"/>"#);
        assert_close(
            eval_node_with_config(NEARBY_REGEN, &[&config])?.stat("EnergyShieldRegen"),
            regen,
        );
    }
    // Setting `multiplierNearbyRareOrUniqueEnemies >= 1` activates the nearby condition even when
    // `enemyIsBoss` is `"None"`.
    let nearby_only = eval_node_with_config(
        NEARBY_REGEN,
        &[
            r#"<Input name="enemyIsBoss" string="None"/>"#,
            r#"<Input name="multiplierNearbyRareOrUniqueEnemies" number="1"/>"#,
        ],
    )?;
    assert_close(nearby_only.stat("EnergyShieldRegen"), 150.0);
    Ok(())
}

#[test]
fn recovery_rates_see_enemy_conditions() -> TestResult {
    const NEARBY_RATE: Node = Node(
        2,
        "Nearby Recovery Rate",
        "notable",
        &["20% increased Life Recovery rate while a Rare or Unique Enemy is Nearby"],
    );
    let inactive = eval_node_with_config(
        NEARBY_RATE,
        &[r#"<Input name="enemyIsBoss" string="None"/>"#],
    )?;
    assert_close(inactive.stat("LifeRecoveryRateMod"), 1.0);

    let active = eval_node_with_config(
        NEARBY_RATE,
        &[
            r#"<Input name="enemyIsBoss" string="None"/>"#,
            r#"<Input name="multiplierNearbyRareOrUniqueEnemies" number="1"/>"#,
        ],
    )?;
    assert_close(active.stat("LifeRecoveryRateMod"), 1.2);
    Ok(())
}
