//! Animate Guardian: the items of its item set grant auras and enemy modifiers to the player.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1CalcOutput, calculate_build, group_active_skill_entries};
use serde_json::json;

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill};
use crate::{Node, TestResult, data, item, tree};

/// Item set 1 is empty. Item set 2 holds the body armor.
const BODY_ARMOR_IN_SECOND_SET: &str =
    "<ItemSet id=\"1\"/><ItemSet id=\"2\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet>";

fn guardian_data() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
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
            tags: json!([]),
        },
    )?;
    Ok(bundle)
}

fn guardian_build(
    group: &str,
    lines: &[&str],
    active_set: u32,
    sets: &str,
) -> Result<BuildDocument, Box<dyn std::error::Error>> {
    guardian_build_with_nodes(group, lines, active_set, sets, "")
}

/// Like `guardian_build`, with the passive tree nodes `nodes` allocated.
fn guardian_build_with_nodes(
    group: &str,
    lines: &[&str],
    active_set: u32,
    sets: &str,
    nodes: &str,
) -> Result<BuildDocument, Box<dyn std::error::Error>> {
    let xml = format!(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"{nodes}\"/></Tree>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">{group}</SkillSet></Skills>\
         <Items activeItemSet=\"{active_set}\"><Item id=\"1\">{}</Item>\
         {sets}</Items><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding>",
        item("Plate Vest", lines),
    );
    Ok(BuildDocument::parse(&xml)?)
}

/// The player wears `active_set`. Item 1 is a body armor with `lines`.
fn run_guardian_in_sets(
    gem_attrs: &str,
    lines: &[&str],
    active_set: u32,
    sets: &str,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let group = format!(
        r#"<Skill enabled="true"><Gem nameSpec="AnimateGuardian" skillId="AnimateGuardian"
            level="1" quality="0" count="1" {gem_attrs}/></Skill>"#
    );
    let bundle = serde_json::from_value(serde_json::to_value(guardian_data()?)?)?;
    Ok(calculate_build(
        &guardian_build(&group, lines, active_set, sets)?,
        &tree(&[START_NODE])?,
        &bundle,
        &crate::constants()?,
        crate::parser(),
    )?)
}

fn run_guardian(
    gem_attrs: &str,
    lines: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    run_guardian_in_sets(gem_attrs, lines, 1, BODY_ARMOR_IN_SECOND_SET)
}

const AURA: &[&str] = &["You and Nearby Allies have +25 to Maximum Life"];

#[test]
fn guardian_uses_the_active_skill_index_after_a_disabled_vaal_effect() -> TestResult {
    let mut bundle = guardian_data()?;
    let mut vaal = SkillSpec::spell("VaalTest", "test_buff", [1.0, 1.0], "TestBuff");
    vaal.types = &["Spell", "Vaal"];
    vaal.tags = json!([{"type": "GlobalEffect", "effectType": "Buff"}]);
    add_skill(&mut bundle, &vaal)?;
    let normal = SkillSpec::spell("TestSpell", "test_fire", [1.0, 1.0], "FireMin");
    add_skill(&mut bundle, &normal)?;
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.granted_effect_id == vaal.id)
        .ok_or("missing Vaal gem")?;
    gem.secondary_granted_effect_id = Some(normal.id.to_owned());
    let bundle = serde_json::from_value(serde_json::to_value(bundle)?)?;
    let group = r#"<Skill enabled="true" mainActiveSkill="3">
        <Gem nameSpec="VaalTest" enabled="true" enableGlobal1="false"/>
        <Gem nameSpec="AnimateGuardian" enabled="true" skillMinionItemSet="1"/>
        <Gem nameSpec="AnimateGuardian" enabled="true" skillMinionItemSet="2"/>
    </Skill>"#;
    let doc = guardian_build(group, AURA, 1, BODY_ARMOR_IN_SECOND_SET)?;
    assert_eq!(
        group_active_skill_entries(&bundle, &doc.skill_sets[0].groups[0])
            .iter()
            .map(|(_, skill)| skill.name.as_str())
            .collect::<Vec<_>>(),
        ["TestSpell", "AnimateGuardian", "AnimateGuardian"]
    );
    let tree = tree(&[START_NODE])?;
    let out = calculate_build(&doc, &tree, &bundle, &crate::constants()?, crate::parser())?;
    let baseline = guardian_build(group, &[], 1, BODY_ARMOR_IN_SECOND_SET)?;
    let baseline = calculate_build(
        &baseline,
        &tree,
        &bundle,
        &crate::constants()?,
        crate::parser(),
    )?;
    assert_eq!(out.stat("Life") - baseline.stat("Life"), 25.0);
    Ok(())
}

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
fn guardian_item_per_socket_color_auras_count_the_item_sockets() -> TestResult {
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

const GUARDIAN_IN_SET_2: &str =
    r#"<Gem nameSpec="AnimateGuardian" enabled="true" skillMinionItemSet="2"/>"#;

/// Life that the Guardian aura gives the player with `group` and the allocated `nodes`.
fn aura_gain(group: &str, nodes: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let bundle = serde_json::from_value(serde_json::to_value(guardian_data()?)?)?;
    let tree = tree(&[
        START_NODE,
        Node(2, "NoSpells", "notable", &["Your Spells are disabled"]),
    ])?;
    let life = |lines: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let doc = guardian_build_with_nodes(group, lines, 1, BODY_ARMOR_IN_SECOND_SET, nodes)?;
        Ok(
            calculate_build(&doc, &tree, &bundle, &crate::constants()?, crate::parser())?
                .stat("Life"),
        )
    };
    Ok(life(AURA)? - life(&[])?)
}

#[test]
fn guardian_in_a_disabled_main_group_still_grants_its_aura() -> TestResult {
    // `mainSocketGroup` is 1: the disabled main group is processed, a disabled other group is not.
    let main = format!(r#"<Skill enabled="false">{GUARDIAN_IN_SET_2}</Skill>"#);
    assert_eq!(aura_gain(&main, "")?, 25.0);
    let other =
        format!(r#"<Skill enabled="true"/><Skill enabled="false">{GUARDIAN_IN_SET_2}</Skill>"#);
    assert_eq!(aura_gain(&other, "")?, 0.0);
    Ok(())
}

#[test]
fn disabled_spells_disable_the_guardian_in_the_main_group() -> TestResult {
    let main = format!(r#"<Skill enabled="false">{GUARDIAN_IN_SET_2}</Skill>"#);
    assert_eq!(aura_gain(&main, "2")?, 0.0);
    let enabled = format!(r#"<Skill enabled="true">{GUARDIAN_IN_SET_2}</Skill>"#);
    assert_eq!(aura_gain(&enabled, "2")?, 0.0);
    Ok(())
}
