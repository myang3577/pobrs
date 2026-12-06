//! `FullDPS` aggregation across stacking dots, cull, and weapon sets.

use super::{ZERO_RESIST, dot_bundle, dot_group};
use crate::calc::fixtures::{START_NODE, eval_main};
use crate::{Node, Spec, TestResult};

#[test]
fn lightning_skill_dot_is_calculated() -> TestResult {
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
fn stacking_dot_scales_with_gem_count() -> TestResult {
    assert!((full_dps(&dot_group("", 3), &[], &[])? - 300.0).abs() < 1e-6);
    Ok(())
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
fn full_dps_applies_the_cull_multiplier() -> TestResult {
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
fn inactive_weapon_swap_group_is_excluded_from_dps() -> TestResult {
    assert!((full_dps(&dot_group("Weapon 1", 1), &[], &[])? - 100.0).abs() < 1e-6);
    assert_eq!(full_dps(&dot_group("Weapon 1 Swap", 1), &[], &[])?, 0.0);
    Ok(())
}

#[test]
fn group_count_zero_contributes_zero_full_dps() -> TestResult {
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" \
                 groupCount=\"0\" slot=\"\">\
                 <Gem nameSpec=\"LightningDot\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"3\"/>\
                 </Skill>";
    assert_eq!(full_dps(group, &[], &[])?, 0.0);
    Ok(())
}

#[test]
fn gem_count_zero_contributes_zero_full_dps() -> TestResult {
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
                 <Gem nameSpec=\"LightningDot\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"0\"/>\
                 </Skill>";
    assert_eq!(full_dps(group, &[], &[])?, 0.0);
    Ok(())
}

#[test]
fn full_dps_rounds_cached_and_runtime_more_multipliers_separately() -> TestResult {
    let (bundle, consts) = dot_bundle()?;
    let group = dot_group("", 1);
    let more_node = Node(
        2,
        "MoreDamage",
        "notable",
        &[
            "20% more Damage",
            "10% more Damage",
            "22% more Damage",
            "+4 to Maximum Frenzy Charges",
        ],
    );
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: &group,
            config: &[
                r#"<Input name="enemyLightningResist" number="0"/>"#,
                r#"<Input name="useFrenzyCharges" boolean="true"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE, more_node],
    )?;
    // Base 100 DPS, 7 Frenzy Charges (28% MORE in setup-cached layer) and 20%/10%/22% MORE in tree:
    // MAIN rounds all player MORE together: round2(1.28 * 1.20 * 1.10 * 1.22) = 2.06 -> 206.0.
    // Full DPS splits cached vs runtime: round2(1.20 * 1.10 * 1.22) * 1.28 = 1.61 * 1.28 = 2.0608.
    assert!((out.stat("CombinedDPS") - 206.0).abs() < 1e-6);
    assert!((out.stat("FullDotDPS") - 206.08).abs() < 1e-6);
    assert!((out.stat("FullDPS") - 206.08).abs() < 1e-6);
    Ok(())
}
