//! Regression tests for `rev-phase4-wave5` `PoE` 1 findings (`#5`, `#7`), `ConvertArmourESToLife`,
//! charges, and ailment avoidance.

use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use super::wave3::buffs::mapping_entry;
use super::wave4_defence_cluster_fixes::eval_main;
use super::wave4_dot_ailment_fixes::add_dot_spell;
use crate::{Gear, Node, START, Spec, TestResult, constants, data, item, run, run_with_constants};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);
pub(super) const ZERO_RESIST: [&str; 2] = [
    r#"<Input name="enemyLightningResist" number="0"/>"#,
    r#"<Input name="enemyChaosResist" number="0"/>"#,
];

pub(super) fn dot_group(slot: &str, count: u32) -> String {
    format!(
        "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"{slot}\">\
         <Gem nameSpec=\"LightningDot\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"{count}\"/>\
         </Skill>"
    )
}

pub(super) fn dot_bundle()
-> Result<(GameDataBundle, GameConstantsBundle), Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let mut consts = constants()?;
    consts.skill_stat_map.insert(
        "test_dot_can_stack".to_owned(),
        mapping_entry("DotCanStack", "FLAG", &json!(true), 0, &json!([]))?,
    );
    add_dot_spell(
        &mut bundle,
        &mut consts,
        "LightningDot",
        &["Spell", "DamageOverTime", "Lightning"],
        "base_lightning_damage_to_deal_per_minute",
        &["test_dot_can_stack"],
    )?;
    Ok((bundle, consts))
}

fn full_dps(group: &str, nodes: &[u32], extra: &[Node]) -> Result<f64, Box<dyn std::error::Error>> {
    let (bundle, consts) = dot_bundle()?;
    let mut tree = vec![START_NODE];
    tree.extend(extra.iter().map(|n| Node(n.0, n.1, n.2, n.3)));
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes,
            groups: group,
            config: &ZERO_RESIST,
            ..Spec::default()
        },
        &tree,
    )?;
    Ok(out.stat("FullDPS"))
}

#[test]
fn review_7_lightning_skill_dot_is_calculated() -> TestResult {
    let (bundle, consts) = dot_bundle()?;
    let group = dot_group("", 1);
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: &group,
            config: &ZERO_RESIST,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // 6000 per minute = 100 per second.
    assert!((out.stat("TotalDot") - 100.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn review_5_stacking_dot_scales_with_gem_count() -> TestResult {
    assert!((full_dps(&dot_group("", 3), &[], &[])? - 300.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn review_5_inactive_weapon_swap_group_is_excluded() -> TestResult {
    assert!((full_dps(&dot_group("Weapon 1", 1), &[], &[])? - 100.0).abs() < 1e-6);
    assert_eq!(full_dps(&dot_group("Weapon 1 Swap", 1), &[], &[])?, 0.0);
    Ok(())
}

#[test]
fn review_5_full_dps_applies_the_cull_multiplier() -> TestResult {
    let cull = Node(
        2,
        "Cull",
        "notable",
        &["Kill Enemies that have 30% or lower Life when Hit by your Skills"],
    );
    let group = dot_group("", 1);
    let culled = full_dps(&group, &[2], &[cull])?;
    assert!((culled - 100.0 * 100.0 / 70.0).abs() < 1e-6);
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

#[test]
fn charges_follow_config_flags_overrides_and_limits() -> TestResult {
    let node = Node(
        2,
        "Charges",
        "notable",
        &[
            "+2 to Maximum Power Charges",
            "Maximum Endurance Charges is equal to Maximum Frenzy Charges",
        ],
    );
    let config = [
        r#"<Input name="usePowerCharges" boolean="true"/>"#,
        r#"<Input name="overridePowerCharges" number="2"/>"#,
        r#"<Input name="useFrenzyCharges" boolean="true"/>"#,
    ];
    let out = run_with_constants(
        &Spec {
            nodes: &[2],
            config: &config,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("PowerChargesMax"), 5.0);
    assert_eq!(out.stat("PowerCharges"), 2.0);
    assert_eq!(out.stat("FrenzyCharges"), 3.0);
    assert_eq!(out.stat("EnduranceCharges"), 0.0);
    assert_eq!(out.stat("EnduranceChargesMax"), 3.0);
    assert_eq!(out.stat("TotalCharges"), 5.0);
    assert_eq!(out.stat("SiphoningChargesMax"), 0.0);
    assert_eq!(out.stat("RemovablePowerCharges"), 2.0);
    assert_eq!(out.stat("BrineChargesMax"), 3.0);
    assert_eq!(out.stat("PowerChargesDuration"), 10.0);
    Ok(())
}

#[test]
fn ailment_avoidance_immunities_and_self_effects() -> TestResult {
    let node = Node(
        2,
        "Avoid",
        "notable",
        &[
            "Cannot be Poisoned",
            "30% chance to Avoid being Ignited",
            "+10% chance to Avoid Elemental Ailments",
            "25% chance to Avoid being Shocked",
        ],
    );
    let out = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("PoisonAvoidChance"), 100.0);
    assert_eq!(out.stat("IgniteAvoidChance"), 40.0);
    assert_eq!(out.stat("ShockAvoidChance"), 35.0);
    assert_eq!(out.stat("BleedAvoidChance"), 0.0);
    assert_eq!(out.stat("CurseAvoidChance"), 0.0);
    assert_eq!(out.stat("DebuffExpirationModifier"), 100.0);
    assert_eq!(out.stat("SelfIgniteDuration"), 100.0);
    assert_eq!(out.stat("SelfBleedDuration"), 100.0);
    assert_eq!(out.stat("CurseEffectOnSelf"), 100.0);
    assert_eq!(out.stat("ExposureEffectOnSelf"), 100.0);
    assert_eq!(out.stat("SelfShockEffect"), 100.0);
    assert_eq!(out.stat("ArmourDefense"), 0.0);
    assert_eq!(out.stat("LifeCancellableReservation"), 100.0);
    Ok(())
}
