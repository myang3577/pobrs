//! Block chance replaced by a tree or item mod while holding a shield.

use crate::common::{SHIELD_ITEMS, eval_build, gem_slot, global_mod_skill, shield_bases};
use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::{Poe2GameData, stat_breakdown};
use serde_json::json;

const REPLACE_LINE: &str =
    "Gain 35% Base Chance to Block from Equipped Shield instead of the Shield's value";

fn custom_mods(line: &str) -> String {
    format!(r#"<Input name="customMods" string="{line}"/>"#)
}

#[test]
fn replace_shield_block_applies_only_with_a_shield_and_keeps_shield_value_output()
-> Result<(), String> {
    let config = custom_mods(REPLACE_LINE);
    let none = json!([]);
    let with_shield = eval_build(&none, &shield_bases(), SHIELD_ITEMS, "", &config)?;
    assert_eq!(with_shield.number("BlockChance"), Some(35.0));
    assert_eq!(with_shield.number("ShieldBlockChance"), Some(26.0));

    let plain = eval_build(&none, &shield_bases(), SHIELD_ITEMS, "", "")?;
    assert_eq!(plain.number("BlockChance"), Some(26.0));

    let no_shield = eval_build(&none, &shield_bases(), "", "", &config)?;
    assert_eq!(no_shield.number("BlockChance"), Some(0.0));
    Ok(())
}

#[test]
fn inherited_spell_block_uses_the_shield_and_attack_cap() -> Result<(), Box<dyn std::error::Error>>
{
    let mut inherit = global_mod_skill(
        "InheritAttackBlock",
        &["Spell"],
        ("inherit_block", 1.0),
        ("SpellBlockChanceIsBlockChance", "FLAG"),
        ("Buff", "Inherit Attack Block"),
    );
    inherit["stat_sets"][0]["stat_map"]["inherit_block"]["mods"][0]["value"] = json!(true);
    let mut data = serde_json::to_value(crate::data()?)?;
    data["skills"] = json!([inherit]);
    data["bases"] = shield_bases();
    let config = custom_mods("+40% to Block Chance&#10;+5% to maximum Block Chance");
    let items = SHIELD_ITEMS
        .trim_start_matches("<Items activeItemSet=\"1\">")
        .trim_end_matches("</Items>");
    let mut doc = crate::build(1, "1", "", items, &config)?;
    let skills = gem_slot("InheritAttackBlock", true);
    doc.skill_sets = BuildDocument::parse(&format!(
        "<PathOfBuilding2><Build/><Skills>{skills}</Skills></PathOfBuilding2>"
    ))?
    .skill_sets;
    let tree = crate::tree()?;
    let data = serde_json::from_value(data)?;
    let constants = crate::constants()?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let input = Poe2GameData::new(&tree, &data, &constants, &parser);
    let attack = stat_breakdown(&doc, &input, CalcMode::Effective, "BlockChance")?
        .ok_or("missing attack block")?;
    let spell = stat_breakdown(&doc, &input, CalcMode::Effective, "SpellBlockChance")?
        .ok_or("missing spell block")?;
    assert_eq!(attack.final_value.to_bits(), 55.0f64.to_bits());
    assert_eq!(spell.final_value.to_bits(), attack.final_value.to_bits());
    assert_eq!(spell.entries, attack.entries);
    assert!(
        spell
            .entries
            .iter()
            .any(|row| row.source.starts_with("Item:") && row.mod_name == "BlockChance")
    );
    assert_eq!(
        spell
            .components
            .iter()
            .find(|row| row.label == "Attack block cap")
            .map(|row| row.value),
        Some(55.0),
    );
    Ok(())
}

#[test]
fn ordinary_block_applies_to_blockable_spell_hits_and_cap() -> Result<(), String> {
    let none = json!([]);
    let base_only = eval_build(&none, &none, "", "", &custom_mods("+20% to Block chance"))?;
    assert_eq!(base_only.number("EffectiveBlockChance"), Some(20.0));
    assert_eq!(base_only.number("EffectiveSpellBlockChance"), Some(20.0));
    assert_eq!(base_only.number("EffectiveAverageBlockChance"), Some(20.0));

    let with_spell = eval_build(
        &none,
        &none,
        "",
        "",
        &custom_mods("+20% to Block chance&#10;+10% Spell Block Chance"),
    )?;
    assert_eq!(with_spell.number("EffectiveSpellBlockChance"), Some(30.0));
    assert_eq!(with_spell.number("EffectiveAverageBlockChance"), Some(25.0));

    let capped = eval_build(
        &none,
        &none,
        "",
        "",
        &custom_mods("+70% to Block chance&#10;+10% to maximum Block Chance"),
    )?;
    assert_eq!(capped.number("SpellBlockChanceMax"), Some(60.0));
    assert_eq!(capped.number("EffectiveSpellBlockChance"), Some(60.0));
    assert_eq!(capped.number("SpellBlockChanceOverCap"), Some(0.0));
    Ok(())
}
