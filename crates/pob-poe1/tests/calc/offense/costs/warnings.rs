//! Cost warnings when the main skill costs more than the pool can pay (`Calcs.lua:425-443`).

use pob_core::CalcRequest;
use pob_poe1::calc::{Poe1GameData, calculate_request};

use crate::calc::fixtures::{ENERGY_SHIELD, START_NODE, eval_main, rusted_sword};
use crate::{Gear, Node, Spec, TestResult, build_xml, constants, data, tree};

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

/// The lists of the skills that cost more mana than the unreserved mana, in flat and in percent.
/// `TestStrike` and the skills `groups` cost `cost` mana.
fn mana_warning_lists(
    cost: f64,
    gear: &[Gear],
    groups: &str,
) -> Result<[Option<String>; 2], Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for skill in &mut bundle.skills {
        for level in &mut skill.levels {
            level.cost.insert("Mana".to_owned(), cost);
        }
    }
    let spec = Spec {
        gear,
        skill: true,
        groups,
        ..Spec::default()
    };
    let bundle = serde_json::from_value(serde_json::to_value(bundle)?)?;
    let game = Poe1GameData {
        tree: &tree(&[START_NODE])?,
        data: &bundle,
        constants: &constants()?,
        parser: crate::parser(),
    };
    let request = CalcRequest {
        lists: pob_core::CalcLists {
            unpayable_skills: true,
            ..pob_core::CalcLists::default()
        },
        ..CalcRequest::default()
    };
    let mut text = calculate_request(&build_xml(&spec)?, &game, &request)?
        .output
        .text;
    Ok([
        text.remove("ManaCostWarningList"),
        text.remove("ManaPercentCostPercentCostWarningList"),
    ])
}

fn gem_group(skill: &str, attributes: &str) -> String {
    format!(
        "<Skill enabled=\"true\" mainActiveSkill=\"1\" {attributes}><Gem nameSpec=\"{skill}\" \
         skillId=\"{skill}\" level=\"1\" quality=\"0\" enabled=\"true\"/></Skill>"
    )
}

#[test]
fn every_skill_with_a_high_cost_is_in_the_list() -> TestResult {
    let group = gem_group("TestStrike", "");
    let [flat, percent] = mana_warning_lists(10_000.0, &rusted_sword(), &group)?;
    assert_eq!(flat.as_deref(), Some("TestStrike, TestStrike"));
    assert_eq!(percent, None);
    Ok(())
}

#[test]
fn an_aura_can_pay_with_the_mana_that_it_reserves() -> TestResult {
    // Each aura reserves half of the mana, so the unreserved mana is negative.
    let auras = gem_group("Determination", "").repeat(3);
    let [flat, percent] = mana_warning_lists(0.0, &rusted_sword(), &auras)?;
    assert_eq!(flat.as_deref(), Some("TestStrike"));
    assert_eq!(
        percent.as_deref(),
        Some("TestStrike, Determination, Determination, Determination")
    );
    Ok(())
}

#[test]
fn a_skill_that_an_item_triggers_has_no_cost() -> TestResult {
    let [sword] = rusted_sword();
    let plate = Gear {
        slot: "Body Armour",
        text: "Rarity: RARE\nCurse Plate\nPlate Vest\nCurse Enemies with Determination on Hit"
            .to_owned(),
    };
    let source = "source=\"Item:2:Curse Plate, Plate Vest\" slot=\"Body Armour\"";
    let gear = [sword, plate];
    let lists =
        |attributes| mana_warning_lists(10_000.0, &gear, &gem_group("Determination", attributes));
    assert_eq!(lists("")?[0].as_deref(), Some("TestStrike, Determination"));
    assert_eq!(lists(source)?[0].as_deref(), Some("TestStrike"));
    Ok(())
}
