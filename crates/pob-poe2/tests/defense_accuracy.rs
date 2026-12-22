//! Regression tests for the armor wordings and movement speed bonuses found on real builds.

mod common;

use common::eval_simple;
use pob_core::mod_db::{Mod, ModFlags, ModTag, ModType, ModValue};
use pob_poe2::mod_parser::ModParser;
use serde_json::json;

/// Parses a line that must read completely into exactly one mod.
fn single(line: &str) -> Result<Mod, String> {
    let data = pob_fixtures::shipped_bundle(pob_core::Game::Poe2)?;
    let trees = pob_fixtures::shipped_tree_names(pob_core::Game::Poe2)?;
    let result = ModParser::new(data, trees, pob_fixtures::cached_poe2_constants()).parse_mod(line);
    if let Some(rest) = result.unparsed_remainder {
        return Err(format!("unparsed rest of {line}: {rest}"));
    }
    let [only] = <[Mod; 1]>::try_from(result.mods).map_err(|m| format!("{line}: {m:?}"))?;
    Ok(only)
}

#[test]
fn defend_with_armor_sets_armor_defense_above_100_percent() -> Result<(), String> {
    let m = single("Defend with 120% of Armour while not on Low Energy Shield")?;
    assert_eq!(
        (m.name.as_str(), m.mod_type),
        ("ArmourDefense", ModType::Max)
    );
    assert_eq!(m.value, ModValue::Number(20.0));
    assert!(m.tags.contains(&ModTag::not_condition("LowEnergyShield")));
    Ok(())
}

#[test]
fn gain_defense_as_extra_defense_uses_the_gain_as_names() -> Result<(), String> {
    let m = single("Gain 8% of Evasion Rating as extra Armour")?;
    assert_eq!(m.name, "EvasionGainAsArmour");
    assert_eq!(m.value, ModValue::Number(8.0));
    Ok(())
}

#[test]
fn per_item_defense_on_equipped_slot_reads_the_slot_stat() -> Result<(), String> {
    let m = single("+1 to Evasion Rating per 1 Item Armour on Equipped Gloves")?;
    assert_eq!(m.name, "Evasion");
    assert!(
        m.tags
            .iter()
            .any(|t| matches!(t, ModTag::PerStat(p) if p.stat == "ArmourOnGloves"))
    );
    Ok(())
}

#[test]
fn non_channeling_skills_prefix_adds_a_negated_skill_type() -> Result<(), String> {
    let m = single(
        "Non-Channelling Skills have 3% increased Spell Critical Hit Chance per 100 maximum Mana",
    )?;
    assert_eq!(m.name, "CritChance");
    assert!(m.flags.contains(ModFlags::SPELL));
    assert!(
        m.tags
            .iter()
            .any(|t| matches!(t, ModTag::SkillType { neg: true, .. }))
    );
    assert!(!m.tags.contains(&ModTag::not_condition("Channelling")));
    assert!(
        m.tags
            .iter()
            .any(|t| matches!(t, ModTag::PerStat(p) if p.stat == "Mana" && p.div == Some(100.0)))
    );
    Ok(())
}

#[test]
fn sprinting_gives_50_percent_increased_movement_speed() -> Result<(), String> {
    let speed = |config: &str| -> Result<f64, String> {
        eval_simple(&json!([]), "", config)?
            .number("MovementSpeedMod")
            .ok_or_else(|| "missing MovementSpeedMod".to_owned())
    };
    let idle = speed("")?;
    let sprinting = speed(r#"<Input name="conditionSprinting" boolean="true"/>"#)?;
    assert!((sprinting - idle * 1.5).abs() < 1e-9, "{idle} {sprinting}");
    Ok(())
}

const WRAPPED_TREE: &str = r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],
"nodes":[{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0},
{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":2,"name":"Wrapped","kind":"notable","in_edges":[],"out_edges":[],"grant_passive_points":0,
"stats":["60% of your current Energy Shield is added to your Armour for",
"determining your Physical Damage Reduction from Armour"]}],
"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#;

#[test]
fn wrapped_tree_stat_lines_are_read_as_one_line() -> Result<(), String> {
    let tree = serde_json::from_str(WRAPPED_TREE).map_err(|e| e.to_string())?;
    let data = serde_json::from_value(pob_fixtures::complete_game_data(
        serde_json::json!({"game": "poe2", "upstream_commit": "t"}),
    ))
    .map_err(|e| e.to_string())?;
    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"2\"/></Tree><Skills/></PathOfBuilding2>";
    let doc = pob_core::build_xml::BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let constants = common::standard_constants()?;
    let parser = ModParser::from_tree(&data, &tree, &constants);
    let result = pob_poe2::calc::calculate_build(&doc, &tree, &data, &constants, &parser)
        .map_err(|e| e.to_string())?;
    let unparsed: Vec<_> = result
        .warnings
        .iter()
        .filter(|w| w.contains("unparsed"))
        .collect();
    assert!(unparsed.is_empty(), "{unparsed:?}");
    Ok(())
}
