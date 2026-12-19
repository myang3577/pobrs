//! The content of a build planner file on a small build. `task parity` compares the files of the
//! `PoE` 2 corpus builds with those of upstream.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use serde_json::{Value, json};

use super::{BuildPlannerSets, BuildPlannerText, build_planner_file};
use crate::GameData;
use crate::tests::data_with_tree;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn node(id: u32, string_id: &str, kind: &str, out_edges: &[u32]) -> Value {
    json!({"mastery_effect_ids": [], "free_allocate": false, "unlock_nodes": [], "id": id,
        "name": string_id,
        "string_id": string_id, "kind": kind, "ascendancy_name": null, "class_start_index": null,
        "group_id": null, "orbit": null, "orbit_index": null, "out_edges": out_edges,
        "in_edges": [], "stats": [], "grant_passive_points": 0})
}

/// A skill with the levels 1 to `levels`, one empty stat set, and the defaults of
/// `complete_skill`.
fn skill(id: &str, is_support: bool, levels: u32) -> Value {
    let levels: Vec<Value> = (1..=levels)
        .map(|level| {
            json!({"level": level, "level_requirement": 1, "stat_interpolation": [],
            "cost": {}, "reservation": {}})
        })
        .collect();
    let stat_set = json!({"levels": [{"level": 1, "actor_level": 1.0, "values": [],
        "stat_interpolation": []}], "stat_map": {}, "constant_stats": [], "stat_keys": [],
        "base_flags": [], "label": null});
    json!({"id": id, "name": id, "is_support": is_support, "levels": levels,
        "stat_sets": [stat_set]})
}

fn gem(id: &str, name: &str, skill: &str, is_support: bool) -> Value {
    json!({"id": id, "name": name, "granted_effect_id": skill,
        "secondary_granted_effect_id": null, "additional_granted_effect_ids": [], "tags": [],
        "gem_family": null, "req_str": 0, "req_dex": 0, "req_int": 0, "natural_max_level": 20,
        "is_support": is_support})
}

/// A tree of a start node and two nodes, the gems Spark and Support A, and the base Iron Hat.
fn game_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let tree = json!({"mastery_effects": {}, "game": "poe2", "tree_version": "0_5",
        "upstream_commit": "test", "groups": [], "classes": [{"id": 1, "name": "Sorceress",
            "base_str": 7, "base_dex": 7, "base_int": 15, "start_node": 1, "ascendancies": []}],
        "nodes": [node(1, "start", "class_start", &[2]), node(2, "life1", "normal", &[3]),
            node(3, "life2", "normal", &[])]});
    let mut game_data = data_with_tree(Game::Poe2, tree)?;
    let data = pob_fixtures::complete_game_data(json!({"game": "poe2", "upstream_commit": "test",
        "skills": [skill("SparkPlayer", false, 20), skill("SupportAPlayer", true, 1)],
        "gems": [gem("Metadata/Items/Gems/SkillGemSpark", "Spark", "SparkPlayer", false),
            gem("Metadata/Items/Gems/SupportGemA", "Support A", "SupportAPlayer", true)],
        "bases": [{"implicit_mod_types": [], "name": "Iron Hat", "item_type": "Helmet",
            "tags": ["helmet"], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false}]}));
    game_data.data = serde_json::from_value(data)?;
    Ok(game_data)
}

const BUILD: &str = r#"<PathOfBuilding2><Build level="20" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1,2,3"><WeaponSet2 nodes="3"/>
  <Notes><Note nodeId="2">Take {this} first</Note></Notes></Spec></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" mainActiveSkill="1">
  <Gem nameSpec="Spark" skillId="SparkPlayer" gemId="Metadata/Items/Gems/SkillGemSpark" level="20" quality="0" enabled="true"/>
  <Gem nameSpec="Support A" skillId="SupportAPlayer" gemId="Metadata/Items/Gems/SupportGemA" level="1" quality="0" enabled="true"/>
</Skill></SkillSet></Skills>
<Items activeItemSet="1"><Item id="1">Rarity: MAGIC
Hale Iron Hat of Fire
Implicits: 0
+(10-20) to maximum Life
+(30-40)% to Fire Resistance</Item>
<ItemSet id="1"><Slot name="Helmet" itemId="1"/><Slot name="Gloves" itemId="0"/></ItemSet></Items>
</PathOfBuilding2>"#;

fn file(xml: &str, generated_item_text: bool) -> Result<Value, Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(xml)?;
    let text = BuildPlannerText {
        name: "A".to_owned(),
        author: "B".to_owned(),
        description: String::new(),
        generated_item_text,
    };
    let sets = BuildPlannerSets {
        tree_spec: 1,
        skill_set: 1,
        item_set: 1,
    };
    Ok(serde_json::from_str(&build_planner_file(
        &doc,
        &game_data()?,
        &text,
        sets,
    )?)?)
}

/// Allocated nodes keep their weapon set and the note of the author (`buildPassives`). A support
/// at level 1 without quality has no text (`gemAdditionalText`).
#[test]
fn nodes_have_their_weapon_set_and_note_and_skills_their_level() -> TestResult {
    let file = file(BUILD, true)?;
    assert_eq!(
        file["passives"],
        json!([{"id": "start", "weapon_set": 0},
            {"id": "life1", "weapon_set": 0, "additional_text": "Take {this} first"},
            {"id": "life2", "weapon_set": 2}])
    );
    assert_eq!(
        file["skills"],
        json!([{"id": "Metadata/Items/Gems/SkillGemSpark", "additional_text": "Level 20",
            "support_skills": ["Metadata/Items/Gems/SupportGemA"]}])
    );
    Ok(())
}

/// A slot without a note gets the text of its item, with the lines at the default roll
/// (`ItemAdditionalText`, `Item.lua:1367`). Without generated text, only slots with a note are in
/// the file.
#[test]
fn item_slots_have_their_note_or_the_generated_item_text() -> TestResult {
    let generated = file(BUILD, true)?;
    assert_eq!(
        generated["inventory_slots"],
        json!([{"inventory_id": "Helm1", "slot_x": 0, "additional_text":
            "<rgb(136, 136, 255)>{<b>{Hale Iron Hat of Fire}}\n\n\
             <rgb(136, 136, 255)>{+15 to maximum Life}\n\
             <rgb(136, 136, 255)>{+35% to Fire Resistance}"}])
    );
    let noted = BUILD.replace(
        r#"<Slot name="Gloves""#,
        r#"<Slot note="Any {gloves}" name="Gloves""#,
    );
    assert_eq!(
        file(&noted, false)?["inventory_slots"],
        json!([{"inventory_id": "Gloves1", "slot_x": 0, "additional_text": "Any {gloves}"}])
    );
    Ok(())
}

#[test]
fn exports_weapon_set3_slots_and_passives() -> TestResult {
    let xml = r#"<PathOfBuilding2>
        <Build level="50" className="Sorceress"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1,2,3"><WeaponSet3 nodes="3"/></Spec></Tree>
        <Items activeItemSet="1">
          <Item id="1">Rarity: NORMAL
Iron Hat</Item>
          <ItemSet id="1" weaponSet="3">
            <Slot name="Weapon 1 Set 3" itemId="1"/>
            <Slot name="Weapon 2 Set 3" itemId="0" note="Set 3 note"/>
          </ItemSet>
        </Items>
    </PathOfBuilding2>"#;
    let exported = file(xml, true)?;
    let slots = exported["inventory_slots"]
        .as_array()
        .ok_or("inventory_slots")?;
    assert!(slots.iter().any(|entry| entry["inventory_id"] == "Weapon3"));
    assert!(slots.iter().any(|entry| {
        entry["inventory_id"] == "Offhand3" && entry["additional_text"] == "Set 3 note"
    }));
    let passives = exported["passives"].as_array().ok_or("passives")?;
    let set3 = passives
        .iter()
        .find(|p| p["id"] == "life2")
        .ok_or("life2")?;
    assert_eq!(set3["weapon_set"], 3);
    Ok(())
}
