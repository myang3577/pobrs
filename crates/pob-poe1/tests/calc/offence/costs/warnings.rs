//! Cost warnings when the main skill costs more than the pool can pay (`Calcs.lua:425-443`).

use pob_core::CalcRequest;
use pob_poe1::calc::{Poe1GameData, calculate_request};

use crate::calc::fixtures::{ENERGY_SHIELD, START_NODE, eval_main, rusted_sword};
use crate::{Node, Spec, TestResult, build_xml, constants, data, tree};

const ELDRITCH_BATTERY: Node = Node(
    3,
    "Eldritch Battery",
    "keystone",
    &["Energy Shield protects Mana instead of Life"],
);

fn strike_with_mana_cost(
    cost: f64,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    strike_with_nodes(cost, &[])
}

/// `TestStrike` with a mana cost and nodes (`2`: 1000 energy shield, `3`: Eldritch Battery).
fn strike_with_nodes(
    cost: f64,
    nodes: &[u32],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    skill.levels[0].cost.insert("Mana".to_owned(), cost);
    let gear = rusted_sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes,
        ..Spec::default()
    };
    eval_main(
        &bundle,
        &constants()?,
        &spec,
        &[START_NODE, ENERGY_SHIELD, ELDRITCH_BATTERY],
    )
}

#[test]
fn mana_cost_above_unreserved_mana_sets_the_warning() -> TestResult {
    let expensive = strike_with_mana_cost(10_000.0)?;
    assert!(expensive.stat("ManaCost") > expensive.stat("ManaUnreserved"));
    assert_eq!(expensive.flags.get("ManaCostWarning"), Some(&true));

    let cheap = strike_with_mana_cost(1.0)?;
    assert!(cheap.stat("ManaCost") > 0.0);
    assert_eq!(cheap.flags.get("ManaCostWarning"), None);
    assert_eq!(cheap.flags.get("LifeCostWarning"), None);
    Ok(())
}

#[test]
fn eldritch_battery_adds_energy_shield_to_the_mana_pool() -> TestResult {
    let mana = strike_with_nodes(1.0, &[2])?.stat("ManaUnreserved");
    let cost = mana + 500.0;
    let without = strike_with_nodes(cost, &[2])?;
    assert!(without.stat("ManaCost") > without.stat("ManaUnreserved"));
    assert!(without.stat("ManaCost") < without.stat("ManaUnreserved") + 1000.0);
    assert_eq!(without.flags.get("ManaCostWarning"), Some(&true));

    let with = strike_with_nodes(cost, &[2, 3])?;
    assert_eq!(with.flags.get("EnergyShieldProtectsMana"), Some(&true));
    assert_eq!(with.flags.get("ManaCostWarning"), None);
    Ok(())
}

#[test]
fn every_skill_with_a_high_cost_is_in_the_list() -> TestResult {
    let mut bundle = data()?;
    for skill in &mut bundle.skills {
        for level in &mut skill.levels {
            level.cost.insert("Mana".to_owned(), 10_000.0);
        }
    }
    let gear = rusted_sword();
    let group = r#"<Skill enabled="true" mainActiveSkill="1"><Gem nameSpec="Test Strike" skillId="TestStrike" level="1" quality="0" enabled="true"/></Skill>"#;
    let spec = Spec {
        gear: &gear,
        skill: true,
        groups: group,
        ..Spec::default()
    };
    let bundle = serde_json::from_value(serde_json::to_value(bundle)?)?;
    let game = Poe1GameData {
        tree: &tree(&[START_NODE])?,
        data: &bundle,
        constants: &constants()?,
    };
    let request = CalcRequest {
        lists_unpayable_skills: true,
        ..CalcRequest::default()
    };
    let out = calculate_request(&build_xml(&spec)?, &game, &request)?.output;
    let list = out.text.get("ManaCostWarningList").map(String::as_str);
    assert_eq!(list, Some("TestStrike, TestStrike"));
    Ok(())
}
