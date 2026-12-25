//! The minimum and the `OVERRIDE` of the Spirit pool, the zero-Spirit guard, and the Spirit of
//! equipment.

use pob_core::mod_db::{ModQuery, ModType};
use pob_core::{CalcMode, CalcRequest};
use pob_poe2::calc::{Poe2GameData, calculate_request, stat_breakdown};
use serde_json::json;

use crate::common::eval_build;
use crate::items::equipment_and_skill_gates::plain_base;
use crate::{build, constants, data, num, run, tree};

fn spirit(nodes: &str, config: &str) -> Result<f64, String> {
    Ok(num(&run(&build(1, nodes, "", "", config)?)?, "Spirit"))
}

#[test]
fn spirit_has_no_minimum_of_one() -> Result<(), String> {
    // Unlike Life and Mana, the pool can be 0 (`CalcDefence.lua:96-97`).
    assert_eq!(spirit("1", "")?, 0.0);
    assert_eq!(spirit("1,8", "")?, 30.0);
    let no_spirit = r#"<Input name="customMods" string="You have no Spirit"/>"#;
    assert_eq!(spirit("1,8", no_spirit)?, 0.0);
    assert_eq!(spirit("1", no_spirit)?, 0.0);
    Ok(())
}

#[test]
fn a_passive_can_forbid_the_spirit_of_equipment() -> Result<(), String> {
    let items = r#"<Item id="1">Rarity: NORMAL
Test Robe
Spirit: 40
Implicits: 0</Item><ItemSet id="1"><Slot name="Body Armour" itemId="1"/></ItemSet>"#;
    let spirit = |nodes: &str, config: &str| -> Result<f64, String> {
        Ok(num(&run(&build(1, nodes, "", items, config)?)?, "Spirit"))
    };
    assert_eq!(spirit("1,8", "")?, 70.0);
    // Only an allocated passive forbids it (`CalcSetup.lua:1739`).
    assert_eq!(spirit("1,8,18", "")?, 30.0);
    let custom = r#"<Input name="customMods" string="Cannot gain Spirit from Equipment"/>"#;
    assert_eq!(spirit("1,8", custom)?, 70.0);
    Ok(())
}

#[test]
fn the_spirit_of_an_item_is_base_spirit_from_gear() -> Result<(), String> {
    let items = r#"<Item id="1">Rarity: NORMAL
Test Robe
Spirit: 40
Implicits: 0</Item><Item id="2">Rarity: NORMAL
Test Ring
Implicits: 0
+10 to Spirit</Item><ItemSet id="1"><Slot name="Body Armour" itemId="1"/>
<Slot name="Ring 1" itemId="2"/></ItemSet>"#;
    let doc = build(1, "1", "", items, "")?;
    let (tree, data, constants) = (tree()?, data()?, constants()?);
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);
    let gear = ModQuery {
        names: vec!["Spirit".to_owned()],
        is_list: false,
        mod_type: Some(ModType::Base),
        cfg: None,
        enemy: false,
        actor: None,
        source: Some("Item".to_owned()),
    };
    let request = CalcRequest {
        queries: &[&gear],
        ..CalcRequest::default()
    };
    let result = calculate_request(&doc, &game, &request).map_err(|e| e.to_string())?;
    assert_eq!(result.mods[0].total, 50.0);
    assert_eq!(num(&result.output, "Spirit"), 50.0);
    let breakdown = stat_breakdown(&doc, &game, CalcMode::Effective, "Spirit")
        .map_err(|e| e.to_string())?
        .ok_or("missing Spirit breakdown")?;
    assert!(
        breakdown
            .entries
            .iter()
            .any(|e| e.source == "Item:Test Robe" && (e.value - 40.0).abs() < 1e-9),
        "expected Item:Test Robe in breakdown: {:?}",
        breakdown.entries
    );
    Ok(())
}

#[test]
fn has_no_spirit_clears_base_spirit_of_item() -> Result<(), String> {
    let mut sceptre = plain_base("Omen Sceptre", "Sceptre");
    sceptre["spirit"] = json!(100.0);
    let bases = json!([sceptre]);
    let with_spirit = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nTest Sceptre\nOmen Sceptre\nImplicits: 0\n+10 to Strength</Item>\
        <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    let no_spirit = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nTest Sceptre\nOmen Sceptre\nImplicits: 0\nHas no Spirit</Item>\
        <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    let base_out = eval_build(&json!([]), &bases, with_spirit, "", "")?;
    let zero_out = eval_build(&json!([]), &bases, no_spirit, "", "")?;
    assert_eq!(num(&base_out, "Spirit") - num(&zero_out, "Spirit"), 100.0);
    Ok(())
}

#[test]
fn enduring_legacy_reserves_per_supported_banner_and_zeroes_their_own_spirit() -> Result<(), String>
{
    let mut sceptre = plain_base("Omen Sceptre", "Sceptre");
    sceptre["spirit"] = json!(200.0);
    let skill = |id: &str,
                 name: &str,
                 types: &[&str],
                 res: serde_json::Value,
                 set: serde_json::Value| {
        json!({
            "id": id, "name": name, "is_support": false, "cast_time": 1.0,
            "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
            "quality_stats": [], "alt_quality_stats": [],
            "skill_types": types, "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
            "levels": [{ "level": 1, "level_requirement": 1, "stat_interpolation": [], "cost": {}, "reservation": res }],
            "stat_sets": [set],
        })
    };
    let empty_set = || {
        json!({
            "label": null, "base_flags": [], "stat_keys": [], "constant_stats": [],
            "stat_map": {}, "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        })
    };
    let legacy_set = json!({
        "label": null, "base_flags": [], "stat_keys": [],
        "constant_stats": [{ "key": "enduring_legacy_base_spirit_reservation_per_socketed_banner", "value": 45.0 }],
        "stat_map": {
            "enduring_legacy_base_spirit_reservation_per_socketed_banner": {
                "base": null, "div": null, "groups": [], "mult": null, "skill_flag": null, "value": null,
                "mods": [{ "name": "SkillData", "mod_type": "LIST", "value": { "key": "enduringLegacyReservationFlatSpirit" }, "flags": 0, "keyword_flags": 0, "tags": [] }]
            }
        },
        "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
    });
    let support = json!({
        "id": "SupportEnduringLegacyReservationPlayer",
        "name": "SupportEnduringLegacyReservationPlayer",
        "is_support": true, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "quality_stats": [], "alt_quality_stats": [],
        "skill_types": [], "require_skill_types": ["Banner"], "add_skill_types": [], "exclude_skill_types": ["Triggered"],
        "levels": [{ "level": 1, "level_requirement": 1, "stat_interpolation": [], "cost": {}, "reservation": {} }],
        "stat_sets": [empty_set()],
    });
    let gem = |id: &str, name: &str, extra: &[&str]| {
        json!({
            "id": format!("G/{id}"), "name": name, "granted_effect_id": id,
            "is_support": false, "natural_max_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0,
            "additional_granted_effect_ids": extra, "secondary_granted_effect_id": null, "tags": []
        })
    };
    let tables = json!({
        "bases": [sceptre],
        "gems": [
            gem("EnduringLegacyReservationPlayer", "Enduring Legacy", &["SupportEnduringLegacyReservationPlayer"]),
            gem("WarBannerReservationPlayer", "War Banner", &[]),
            gem("DreadBannerReservationPlayer", "Dread Banner", &[]),
            gem("HeraldOfIcePlayer", "Herald of Ice", &[]),
        ],
        "skills": [
            skill("EnduringLegacyReservationPlayer", "Enduring Legacy", &["HasReservation", "Meta"], json!({}), legacy_set),
            skill("WarBannerReservationPlayer", "War Banner", &["HasReservation", "Banner"], json!({ "spiritReservationFlat": 30.0 }), empty_set()),
            skill("DreadBannerReservationPlayer", "Dread Banner", &["HasReservation", "Banner"], json!({ "spiritReservationFlat": 30.0 }), empty_set()),
            skill("HeraldOfIcePlayer", "Herald of Ice", &["HasReservation", "Herald"], json!({ "spiritReservationFlat": 25.0 }), empty_set()),
            support,
        ],
    });
    let items = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: NORMAL\nOmen Sceptre</Item>\
        <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    // Group 1 links Enduring Legacy with War Banner (45 Spirit, banner's 30 zeroed) and Herald of
    // Ice (25 Spirit, unsupported). Group 2 has an unlinked Dread Banner (keeps its 30 Spirit).
    let skills = "<Skill mainActiveSkill=\"1\" enabled=\"true\">\
            <Gem nameSpec=\"Enduring Legacy\" skillId=\"EnduringLegacyReservationPlayer\" level=\"1\" enabled=\"true\"/>\
            <Gem nameSpec=\"War Banner\" skillId=\"WarBannerReservationPlayer\" level=\"1\" enabled=\"true\"/>\
            <Gem nameSpec=\"Herald of Ice\" skillId=\"HeraldOfIcePlayer\" level=\"1\" enabled=\"true\"/>\
        </Skill>\
        <Skill mainActiveSkill=\"1\" enabled=\"true\">\
            <Gem nameSpec=\"Dread Banner\" skillId=\"DreadBannerReservationPlayer\" level=\"1\" enabled=\"true\"/>\
        </Skill>";
    let out = crate::common::calcs_output(&tables, items, skills, "")?;
    assert_eq!(out.number("SpiritReserved"), Some(100.0));
    Ok(())
}
