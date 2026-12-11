//! Explosions of corpses, which deal a part of the life of a monster of the enemy level.

use super::{skill_data, spell};
use crate::common::builders::num;
use crate::common::{gem_slot, standard_constants};
use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::{CalcOutput, calculate_build};
use serde_json::{Value, json};

/// Calculates `skill` against enemies with 2000 life.
fn eval(skill: &Value) -> Result<CalcOutput, String> {
    let mut constants = standard_constants()?;
    constants.monster_tables.life =
        serde_json::from_value(json!([2000.0])).map_err(|e| e.to_string())?;
    let tree = serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "groups": [], "nodes": [], "classes": [crate::common::builders::sorceress_class()]
    }))
    .map_err(|e| e.to_string())?;
    let tables = json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": [skill]
    });
    let data = serde_json::from_value(pob_fixtures::complete_game_data(tables))
        .map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Skills>{}</Skills></PathOfBuilding2>",
        gem_slot("ExplodeTest", false)
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(calculate_build(&doc, &tree, &data, &constants).output)
}

#[test]
fn explosion_adds_a_part_of_the_corpse_life_as_physical_damage() -> Result<(), String> {
    let mods = [
        skill_data("explodeCorpse", &json!(true)),
        skill_data("corpseExplosionLifeMultiplier", &json!(0.1)),
    ];
    let out = eval(&spell("ExplodeTest", &[], &mods))?;
    assert_eq!(num(&out, "PhysicalMinBase")?, 200.0);
    assert_eq!(num(&out, "PhysicalMaxBase")?, 200.0);
    assert_eq!(num(&out, "FireMinBase")?, 10.0);
    Ok(())
}

#[test]
fn explosion_has_the_damage_type_of_the_skill() -> Result<(), String> {
    let mods = [
        skill_data("explodeCorpse", &json!(true)),
        skill_data("corpseExplosionDamageType", &json!("Fire")),
        skill_data("corpseExplosionLifeMultiplier", &json!(0.05)),
    ];
    let out = eval(&spell("ExplodeTest", &[], &mods))?;
    assert_eq!(num(&out, "FireMinBase")?, 110.0);
    assert_eq!(num(&out, "PhysicalMinBase")?, 0.0);
    Ok(())
}
