//! `FullDPS` aggregation across stacking dots, cull, and weapon sets.

use super::{ZERO_RESIST, dot_bundle, dot_group};
use crate::calc::fixtures::{START_NODE, eval_main, mapping_entry};
use pob_core::CalcMode;
use serde_json::{Value, json};

use crate::{Node, Spec, TestResult, build_xml, tree};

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
    let both = |second: &str| format!("{}{}", dot_group("Weapon 1", 1), dot_group(second, 1));
    assert!((full_dps(&both("Weapon 1"), &[], &[])? - 200.0).abs() < 1e-6);
    assert!((full_dps(&both("Weapon 1 Swap"), &[], &[])? - 100.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn the_main_group_counts_in_the_inactive_weapon_set() -> TestResult {
    // Upstream creates the skills of the main group in any weapon set (`CalcSetup.lua:1825`).
    assert!((full_dps(&dot_group("Weapon 1 Swap", 1), &[], &[])? - 100.0).abs() < 1e-6);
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

    // Frenzy Charges also add cast speed, which scales damage over time that stacks.
    let rate = out.stat("Speed") * out.stat("Duration");
    assert!((out.stat("CombinedDPS") / rate - 206.0).abs() < 1e-6);
    assert!((out.stat("FullDotDPS") / rate - 206.08).abs() < 1e-6);
    assert!((out.stat("FullDPS") / rate - 206.08).abs() < 1e-6);
    Ok(())
}

#[test]
fn full_dps_rows_keep_group_indices_and_apply_count_and_cull() -> TestResult {
    use pob_poe1::calc::{Poe1GameData, calculate_build, stat_breakdown};

    let cull = Node(
        2,
        "Cull",
        "notable",
        &["Kill Enemies that have 30% or lower Life when Hit by your Skills"],
    );
    let (data, constants) = dot_bundle()?;
    let data = serde_json::from_value(serde_json::to_value(data)?)?;
    let tree = tree(&[START_NODE, cull])?;
    let primary = dot_group("", 1).replace("<Skill ", "<Skill label=\"Primary DoT\" ");
    let groups = format!(
        "{primary}{}{}",
        dot_group("Weapon 1 Swap", 7),
        dot_group("", 3)
    );
    let build = build_xml(&Spec {
        groups: &groups,
        nodes: &[2],
        config: &ZERO_RESIST,
        ..Spec::default()
    })?;
    let out = calculate_build(&build, &tree, &data, &constants, crate::parser())?;
    let [first, last] = out.full_dps_skills.as_slice() else {
        return Err("expected both included skills".into());
    };
    assert_eq!((first.group_index, last.group_index), (0, 2));
    assert_eq!(first.group_label, "Primary DoT");
    assert_eq!(last.skill_name, "LightningDot");
    assert_eq!((first.count, last.count), (1.0, 3.0));
    assert_eq!((first.dot_dps, last.dot_dps), (100.0, 300.0));
    assert_eq!((first.hit_dps, last.hit_dps), (0.0, 0.0));
    assert!((first.combined_dps + last.combined_dps - out.stat("FullDPS")).abs() < 1e-6);
    assert!((first.share_percent - 25.0).abs() < 1e-6);
    assert!((last.share_percent - 75.0).abs() < 1e-6);
    let input = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        parser: crate::parser(),
    };
    let breakdown =
        stat_breakdown(&build, &input, CalcMode::Effective, "FullDPS")?.ok_or("FullDPS")?;
    let values: Vec<_> = breakdown
        .components
        .iter()
        .map(|component| component.value)
        .collect();
    assert_eq!(values, [first.combined_dps, last.combined_dps]);
    Ok(())
}

/// Full DPS of the damage over time skill as a totem skill, with the `TestStrike` group or the
/// totem group as the main group.
fn totem_full_dps(totem_is_main: bool) -> Result<f64, Box<dyn std::error::Error>> {
    const EXTRA_TOTEMS: &str = "number_of_additional_totems_allowed";
    let (mut bundle, mut consts) = dot_bundle()?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "LightningDot")
        .ok_or("missing LightningDot")?;
    skill.skill_types.push("SummonsTotem".to_owned());
    let set = &mut skill.stat_sets[0];
    set.base_flags.push("totem".to_owned());
    set.constant_stats = serde_json::from_value(json!([{"key": EXTRA_TOTEMS, "value": 2.0}]))?;
    let limit = mapping_entry("ActiveTotemLimit", "BASE", &Value::Null, 0, &json!([]))?;
    consts.skill_stat_map.insert(EXTRA_TOTEMS.to_owned(), limit);
    let node = Node(
        2,
        "Totems",
        "notable",
        &["Each Totem applies 1% increased Damage taken to Enemies near it"],
    );
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: &dot_group("", 1),
            config: &ZERO_RESIST,
            skill: !totem_is_main,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    Ok(out.stat("FullDPS"))
}

#[test]
fn full_dps_uses_the_totems_of_each_skill() -> TestResult {
    // Upstream calculates each skill of Full DPS as the main skill (`Calcs.lua:180-181`). On the
    // real build `2vz5a2ZMyfcl`, it gives 18,306,839.6 Full DPS with the totem skill or Steelskin
    // as the main skill.
    assert!((totem_full_dps(true)? - 103.0).abs() < 1e-6);
    assert!((totem_full_dps(false)? - 103.0).abs() < 1e-6);
    Ok(())
}
