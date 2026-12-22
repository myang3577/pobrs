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

/// A tree of a start node and two nodes, the gems Spark, Spell Totem and Support A, and the base
/// Iron Hat.
pub(crate) fn game_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let mut travel = node(3, "life2", "normal", &[]);
    travel["stats"] = json!(["+5 to any Attribute"]);
    let tree = json!({"mastery_effects": {}, "game": "poe2", "tree_version": "0_5",
        "upstream_commit": "test", "groups": [], "classes": [{"id": 1, "name": "Sorceress",
            "base_str": 7, "base_dex": 7, "base_int": 15, "start_node": 1, "ascendancies": []}],
        "attribute_options": [{"name": "Intelligence", "stats": ["+5 to Intelligence"], "unlocked_by": []}],
        "nodes": [node(1, "start", "class_start", &[2]), node(2, "life1", "normal", &[3]),
            travel]});
    let mut game_data = data_with_tree(Game::Poe2, tree)?;
    let data = pob_fixtures::complete_game_data(json!({"game": "poe2", "upstream_commit": "test",
        "skills": [skill("SparkPlayer", false, 20), skill("SpellTotemPlayer", false, 20),
            skill("SupportAPlayer", true, 1)],
        "gems": [gem("Metadata/Items/Gems/SkillGemSpark", "Spark", "SparkPlayer", false),
            gem("Metadata/Items/Gems/SkillGemSpellTotem", "Spell Totem", "SpellTotemPlayer", false),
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

#[test]
fn exports_the_selected_travel_attribute_when_the_node_has_no_note() -> TestResult {
    let xml = BUILD.replace(
        "<WeaponSet2",
        r#"<Overrides><AttributeOverride intNodes="3" dexNodes="2"/></Overrides><WeaponSet2"#,
    );
    let file = file(&xml, false)?;
    assert_eq!(file["passives"][1]["additional_text"], "Take {this} first");
    assert_eq!(
        file["passives"][2]["additional_text"],
        "Allocate Intelligence"
    );
    Ok(())
}

/// A build state with [`BUILD`] open on the tree of [`game_data`].
fn planner_state() -> Result<crate::BuildState, Box<dyn std::error::Error>> {
    let mut state = crate::BuildState::new();
    state.load_game_data(game_data()?);
    state.import_build(&BUILD.replace("<Spec ", r#"<Spec treeVersion="0_5" "#))?;
    Ok(state)
}

#[test]
fn imports_planner_trees_and_socket_groups_as_separate_undoable_sets() -> TestResult {
    use crate::PlannerImport;

    let mut state = planner_state()?;
    let mut planner = file(BUILD, false)?;
    planner["passives"][1]["additional_text"] = json!("<b>{Take this first}");
    planner["passives"][2]["additional_text"] = json!("Allocate Intelligence");
    planner["passives"]
        .as_array_mut()
        .ok_or("missing passives")?
        .push(json!("unknown_passive"));
    let text = planner.to_string();
    let warnings = state.import_planner_set(&text, PlannerImport::Tree)?;
    assert_eq!(warnings.len(), 2);
    assert!(warnings[1].contains("1 unknown passive"));
    let doc = state.active_build().ok_or("no build")?;
    assert_eq!(doc.active_spec, 2);
    assert_eq!(doc.specs[1].title.as_deref(), Some("A"));
    assert_eq!(doc.specs[1].weapon_sets[&2], [3]);
    assert_eq!(doc.specs[1].node_notes[&2], "Take this first");
    assert!(!doc.specs[1].node_notes.contains_key(&3));
    assert_eq!(
        crate::PassiveAttribute::chosen(&doc.specs[1], 3),
        Some(crate::PassiveAttribute::Intelligence),
    );
    assert_eq!(doc.active_skill_set, 1);

    let warnings = state.import_planner_set(&text, PlannerImport::Skills)?;
    assert_eq!(warnings, Vec::<String>::new());
    let doc = state.active_build().ok_or("no build")?;
    assert_eq!(doc.active_skill_set, 2);
    let group = &doc.skill_sets[1].groups[0];
    let names: Vec<_> = group
        .gems
        .iter()
        .map(|gem| gem.name_spec.as_str())
        .collect();
    assert_eq!(names, ["Spark", "Support A"]);
    state.undo()?;
    let doc = state.active_build().ok_or("no build")?;
    assert_eq!(doc.skill_sets.len(), 1);
    assert_eq!(doc.active_spec, 2);
    Ok(())
}

#[test]
fn a_planner_passive_listed_for_different_weapon_sets_is_in_both() -> TestResult {
    use crate::PlannerImport;

    let entry = |id: &str, set: Option<u32>| match set {
        Some(set) => json!({"id": id, "weapon_set": set}),
        None => json!({"id": id}),
    };
    let cases: [(&[Option<u32>], Option<u32>); 5] = [
        (&[Some(1), Some(1)], Some(1)),
        (&[Some(2)], Some(2)),
        (&[Some(1), Some(2)], None),
        (&[None, Some(1)], None),
        (&[Some(2), None], None),
    ];
    for (sets, expected) in cases {
        let mut state = planner_state()?;
        let mut passives = vec![entry("life1", None)];
        passives.extend(sets.iter().map(|&set| entry("life2", set)));
        let planner = json!({ "passives": passives }).to_string();
        state.import_planner_set(&planner, PlannerImport::Tree)?;
        let spec = &state.active_build().ok_or("no build")?.specs[1];
        assert_eq!(
            spec.nodes.iter().filter(|&&id| id == 3).count(),
            1,
            "{sets:?}"
        );
        let set = spec
            .weapon_sets
            .iter()
            .find(|(_, nodes)| nodes.contains(&3))
            .map(|(set, _)| *set);
        assert_eq!(set, expected, "{sets:?}");
    }
    Ok(())
}

#[test]
fn imports_planner_spells_socketed_in_a_meta_gem() -> TestResult {
    use crate::PlannerImport;

    let mut state = planner_state()?;
    let planner = json!({"skills": [
        {"id": "Metadata/Items/Gems/SkillGemSpellTotem", "support_skills": [
            "Metadata/Items/Gems/SkillGemSpark",
            {"id": "Metadata/Items/Gems/SupportGemA", "level_interval": [1, 100]},
            {"id": "Metadata/Items/Gems/SupportGemA", "level_interval": [1, 40]},
            "Metadata/Items/Gems/NotAGem",
        ]},
        {"id": "Metadata/Items/Gems/SkillGemSpark", "level_interval": [1, 30]},
        {"id": "Metadata/Items/Gems/SkillGemSpellTotem", "level_interval": [10, 100]},
    ]});
    let warnings = state.import_planner_set(&planner.to_string(), PlannerImport::Skills)?;
    assert_eq!(
        warnings,
        ["1 unknown gem(s) were skipped:\nMetadata/Items/Gems/NotAGem"]
    );
    let doc = state.active_build().ok_or("no build")?;
    let groups = &doc.skill_sets[1].groups;
    let names: Vec<Vec<_>> = groups
        .iter()
        .map(|group| {
            group
                .gems
                .iter()
                .map(|gem| gem.name_spec.as_str())
                .collect()
        })
        .collect();
    assert_eq!(
        names,
        [
            vec!["Spell Totem", "Spark", "Support A"],
            vec!["Spell Totem"]
        ]
    );
    Ok(())
}
