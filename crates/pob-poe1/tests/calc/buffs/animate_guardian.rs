//! Animate Guardian: the items of its item set grant auras and enemy modifiers to the player.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1CalcOutput, calculate_build_with_constants};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill};
use crate::{TestResult, data, item, tree};

/// Item set 1 is empty. Item set 2 holds the body armour.
const BODY_ARMOUR_IN_SECOND_SET: &str =
    "<ItemSet id=\"1\"/><ItemSet id=\"2\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet>";

/// Marauder with an Animate Guardian gem and the item `sets`. Item 1 is a body armour with
/// `lines`. The player wears the item set `active_set`.
fn run_guardian_in_sets(
    gem_attrs: &str,
    lines: &[&str],
    active_set: u32,
    sets: &str,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            id: "AnimateGuardian",
            is_support: false,
            types: &["Spell", "Minion"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "test_guardian_stat",
            vals: [0.0, 0.0],
            mod_name: "TestGuardianStat",
            mod_type: "BASE",
            mod_val: serde_json::Value::Null,
            kw_flags: 0,
            tags: serde_json::json!([]),
        },
    )?;
    // The skill lookup index is built when the bundle is deserialised.
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    let xml = format!(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" slot=\"\">\
         <Gem nameSpec=\"AnimateGuardian\" skillId=\"AnimateGuardian\" level=\"1\" quality=\"0\" \
         {gem_attrs} count=\"1\"/></Skill></SkillSet></Skills>\
         <Items activeItemSet=\"{active_set}\"><Item id=\"1\">{}</Item>\
         {sets}</Items><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding>",
        item("Plate Vest", lines),
    );
    Ok(calculate_build_with_constants(
        &BuildDocument::parse(&xml)?,
        &tree(&[START_NODE])?,
        &bundle,
        None,
    )?)
}

fn run_guardian(
    gem_attrs: &str,
    lines: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    run_guardian_in_sets(gem_attrs, lines, 1, BODY_ARMOUR_IN_SECOND_SET)
}

const AURA: &[&str] = &["You and Nearby Allies have +25 to Maximum Life"];

fn life(gem_attrs: &str, lines: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    Ok(run_guardian(gem_attrs, lines)?.stat("Life"))
}

#[test]
fn guardian_item_set_aura_applies_to_the_player() -> TestResult {
    let base = life("enabled=\"true\" skillMinionItemSet=\"2\"", &[])?;
    let aura = life("enabled=\"true\" skillMinionItemSet=\"2\"", AURA)?;
    assert_eq!(aura - base, 25.0);
    Ok(())
}

#[test]
fn guardian_without_item_set_uses_the_first_item_set() -> TestResult {
    let base = life("enabled=\"true\"", &[])?;
    let aura = life("enabled=\"true\"", AURA)?;
    assert_eq!(aura, base);
    Ok(())
}

#[test]
fn disabled_guardian_grants_no_aura() -> TestResult {
    let base = life("enabled=\"false\" skillMinionItemSet=\"2\"", &[])?;
    let aura = life("enabled=\"false\" skillMinionItemSet=\"2\"", AURA)?;
    assert_eq!(aura, base);
    Ok(())
}

#[test]
fn guardian_aura_for_allies_only_still_applies_to_the_player() -> TestResult {
    let allies = &["Nearby Allies have +25 to Maximum Life"];
    let base = life("enabled=\"true\" skillMinionItemSet=\"2\"", &[])?;
    let aura = life("enabled=\"true\" skillMinionItemSet=\"2\"", allies)?;
    assert_eq!(aura - base, 25.0);
    Ok(())
}

#[test]
fn guardian_with_missing_item_set_falls_back_to_the_first_item_set() -> TestResult {
    // The player wears the empty item set 2, so only the Guardian can use the item.
    let sets = "<ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet>\
                <ItemSet id=\"2\"/>";
    let attrs = "enabled=\"true\" skillMinionItemSet=\"9\"";
    let base = run_guardian_in_sets(attrs, &[], 2, sets)?.stat("Life");
    let aura = run_guardian_in_sets(attrs, AURA, 2, sets)?.stat("Life");
    assert_eq!(aura - base, 25.0);
    Ok(())
}

#[test]
fn guardian_item_per_socket_colour_auras_count_the_item_sockets() -> TestResult {
    let gem = "enabled=\"true\" skillMinionItemSet=\"2\"";
    let base = life(gem, &["Sockets: B-B R"])?;
    let per_blue = life(
        gem,
        &[
            "Sockets: B-B R",
            "You and Nearby Allies have +10 to Maximum Life per Blue Socket",
        ],
    )?;
    assert_eq!(per_blue - base, 20.0);
    Ok(())
}
