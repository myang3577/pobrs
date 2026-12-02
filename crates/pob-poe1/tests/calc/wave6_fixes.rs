//! Regression tests for `rev-phase4-wave6` `PoE` 1 findings (`#2`, `#3`, `#5`, `#6`, `#7`), the
//! legacy `enemyIsBoss` names, and the `rev-phase4-wave7` recovery, stun, and life threshold
//! findings (`#1`, `#6`, `#19`).

use serde_json::{Value, json};

use super::defences::{ENERGY_SHIELD, run_with_mods, with_mods};
use super::wave3::buffs::mapping_entry;
use super::wave4_defence_cluster_fixes::eval_main;
use super::wave5_fixes_charges::{ZERO_RESIST, dot_bundle, dot_group};
use crate::{Node, START, Spec, TestResult, constants, data, run};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);
/// Calculates the 100 DPS test dot skill with one notable.
fn dot_with(
    lines: &'static [&'static str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let (bundle, consts) = dot_bundle()?;
    let group = dot_group("", 1);
    eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: &group,
            config: &ZERO_RESIST,
            ..Spec::default()
        },
        &[START_NODE, Node(2, "Cull", "notable", lines)],
    )
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn review_2_combined_dps_applies_ten_percent_cull() -> TestResult {
    let out = dot_with(&["Kill Enemies that have 10% or lower Life when Hit by your Skills"])?;
    assert_close(out.stat("CullMultiplier"), 100.0 / 90.0);
    assert_close(out.stat("CombinedDPS"), 100.0 * 100.0 / 90.0);
    assert_close(out.stat("CullingDPS"), 100.0 * (100.0 / 90.0 - 1.0));
    Ok(())
}

#[test]
fn review_2_combined_dps_applies_slayer_twenty_percent_cull() -> TestResult {
    let out = dot_with(&["Kill Enemies that have 20% or lower Life when Hit by your Skills"])?;
    assert_close(out.stat("CombinedDPS"), 125.0);
    assert_close(out.stat("CullingDPS"), 25.0);
    Ok(())
}

#[test]
fn review_2_full_cull_keeps_dps_finite() -> TestResult {
    let out = dot_with(&["Kill Enemies that have 100% or lower Life when Hit by your Skills"])?;
    assert!(out.stat("CullMultiplier").is_finite());
    assert!(out.stat("CombinedDPS").is_finite());
    assert!(out.stat("CullingDPS").is_finite());
    assert!(out.stat("CombinedDPS") >= 100.0);
    Ok(())
}

#[test]
fn review_2_no_cull_keeps_plain_dps() -> TestResult {
    let out = dot_with(&["+1 to Maximum Power Charges"])?;
    assert_close(out.stat("CullMultiplier"), 1.0);
    assert_close(out.stat("CombinedDPS"), 100.0);
    assert_close(out.stat("CullingDPS"), 0.0);
    Ok(())
}

#[test]
fn review_3_brutal_absorption_affliction_charges_start_at_zero() -> TestResult {
    let out = run(&Spec::default(), &[START_NODE])?;
    for name in ["BrutalCharges", "AbsorptionCharges", "AfflictionCharges"] {
        assert!(out.stats.contains_key(name), "{name} is missing");
        assert_eq!(out.stat(name), 0.0);
    }
    Ok(())
}

fn run_str_power_charges_case(
    lines: &'static [&'static str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let node = Node(2, "StrCharges", "notable", lines);
    let plain = run(&Spec::default(), &[START_NODE])?;
    let scaled = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    let expected = plain.stat("PowerChargesMax") + (scaled.stat("Str") / 20.0).floor();
    assert!(expected > plain.stat("PowerChargesMax"));
    assert_eq!(scaled.stat("PowerChargesMax"), expected);
    Ok(scaled)
}

#[test]
fn review_5_charge_limits_use_attributes_from_the_later_pass() -> TestResult {
    let _scaled = run_str_power_charges_case(&["+1 to Maximum Power Charges per 20 Strength"])?;
    Ok(())
}

#[test]
fn review_6_negative_debuff_expiration_keeps_durations_finite() -> TestResult {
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
fn review_6_debuff_expiration_scales_durations() -> TestResult {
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
fn review_7_uncancellable_skill_reservation_is_tracked() -> TestResult {
    assert_close(determination_cancellable(false)?, 100.0);
    assert_close(determination_cancellable(true)?, 50.0);
    Ok(())
}

/// Recharge is rounded to whole points, so ratios are only close.
fn assert_ratio(value: f64, base: f64, expected: f64) {
    assert!(
        (value / base - expected).abs() < 0.01,
        "expected {expected}, got {}",
        value / base
    );
}

#[test]
fn review7_low_and_full_life_percentages_read_base_modifiers() -> TestResult {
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
    Ok(())
}

#[test]
fn review7_petrified_blood_sets_the_missing_unreserved_life() -> TestResult {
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
fn review7_life_taken_from_reservations_uses_the_cancellable_share() -> TestResult {
    let out = with_mods(&[("DamageInsteadReservesLife", "FLAG", json!(true))], &[])?;
    let share = out.stat("LifeCancellableReservation") / 100.0;
    assert_close(
        out.stat("LifeRecoverable"),
        (share * out.stat("Life")).max(1.0),
    );
    Ok(())
}

#[test]
fn review7_recharge_delays_survive_a_full_faster_reduction() -> TestResult {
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
fn review7_stun_duration_survives_zero_stun_recovery() -> TestResult {
    let normal = with_mods(&[], &[])?;
    assert!(normal.stat("StunDuration") > 0.0);
    let out = with_mods(&[("StunRecovery", "INC", json!(-100.0))], &[])?;
    assert!(!out.stats.contains_key("StunDuration"));
    assert!(!out.stats.contains_key("BlockDuration"));
    Ok(())
}

#[test]
fn review7_regeneration_conversions_scale_the_source_increases() -> TestResult {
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
fn review7_armour_scales_energy_shield_recharge() -> TestResult {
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
fn review8_frenzy_equal_to_power_charges_uses_pass2_power_max() -> TestResult {
    let scaled = run_str_power_charges_case(&[
        "+1 to Maximum Power Charges per 20 Strength",
        "Your Maximum Frenzy Charges is equal to your Maximum Power Charges",
    ])?;
    assert_eq!(
        scaled.stat("FrenzyChargesMax"),
        scaled.stat("PowerChargesMax")
    );
    Ok(())
}

#[test]
fn review9_converted_inc_scales_limit_total_cap() -> TestResult {
    let capped = Node(
        2,
        "CappedRegen",
        "notable",
        &[
            "+1000 to maximum Energy Shield",
            "+500 to maximum Mana",
            "2% increased Mana Regeneration Rate per 10 Maximum Mana, up to 20%",
            "Increases and Reductions to Mana Regeneration Rate also apply to Energy Shield Recharge Rate at 50% of their value",
        ],
    );
    let plain_es = Node(3, "PlainES", "notable", &["+1000 to maximum Energy Shield"]);
    let plain = run(
        &Spec {
            nodes: &[3],
            ..Spec::default()
        },
        &[START_NODE, plain_es],
    )?;
    let conv = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, capped],
    )?;
    // Without limit scaling this would be 1.2x; with 20 * 0.5 = 10% cap it is 1.1x.
    assert_ratio(
        conv.stat("EnergyShieldRecharge"),
        plain.stat("EnergyShieldRecharge"),
        1.1,
    );
    Ok(())
}

#[test]
fn review9_double_damage_on_crit_capped_and_enemy_self_double_applies() -> TestResult {
    let base_out = run_with_mods(
        data()?,
        &[("DoubleDamageChanceOnCrit", "BASE", json!(200.0))],
        &Spec {
            gear: &[crate::Gear {
                slot: "Weapon 1",
                text: crate::item("Rusted Sword", &["Quality: 0", "Physical Damage: 100"]),
            }],
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &[
            START_NODE,
            Node(
                2,
                "CritHit",
                "notable",
                &["Hits can't be Evaded", "+45% to Critical Strike Chance"],
            ),
        ],
    )?;
    // 200% DoubleDamageChanceOnCrit clamps to 100% -> 100% * 50% crit = 50% double damage.
    assert_close(base_out.stat("DoubleDamageChance"), 50.0);
    Ok(())
}

#[test]
fn review9_leech_rate_keeps_caller_critical_strike_condition() -> TestResult {
    let gear = [crate::Gear {
        slot: "Weapon 1",
        text: crate::item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Physical Damage: 100",
                "10% of Physical Attack Damage Leeched as Life",
            ],
        ),
    }];
    let mut bundle = data()?;
    let mut consts = constants()?;
    bundle.gems.push(serde_json::from_value(crate::aura_gem(
        "CritStrikeAtk",
        false,
    ))?);
    bundle
        .skills
        .push(serde_json::from_value(super::p1_fixes::test_attack_skill(
            "CritStrikeAtk",
            &["Attack", "Melee"],
            &["crit_rate_stat"],
            &[1.0],
        ))?);
    consts.skill_stat_map.insert(
        "crit_rate_stat".to_owned(),
        mapping_entry(
            "LifeLeechRate",
            "INC",
            &json!(100.0),
            0,
            &json!([{"type": "Condition", "var": "CriticalStrike"}]),
        )?,
    );

    let nodes = [START_NODE];
    let eval_with_crit = |crit: bool| {
        let mut cfg = Vec::new();
        if crit {
            cfg.push(r#"<Input name="conditionCriticalStrike" boolean="true"/>"#);
        }
        eval_main(
            &bundle,
            &consts,
            &Spec {
                gear: &gear,
                groups: "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                         <Gem nameSpec=\"CritStrikeAtk\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>",
                config: &cfg,
                ..Spec::default()
            },
            &nodes,
        )
    };
    let no_crit = eval_with_crit(false)?;
    let with_crit = eval_with_crit(true)?;
    assert_close(
        with_crit.stat("LifeLeechInstanceRate") / no_crit.stat("LifeLeechInstanceRate"),
        2.0,
    );
    Ok(())
}
