//! Items with a pre-1.0 base get the 1.0 base name when a build loads or an item is entered, so
//! the saved text and the build planner file name the 1.0 base (`Item.lua` `baseName =
//! baseCandidates[1].name`, `BuildRaw`).

use pob_core::Game;
use serde_json::{Value, json};

use crate::{BuildPlannerSets, BuildPlannerText, BuildState, GameData, export_xml};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn base(name: &str, item_type: &str, tag: &str) -> Value {
    json!({"implicit_mod_types": [], "name": name, "item_type": item_type, "tags": [tag],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": false})
}

fn game_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let mut game_data = crate::tests::game_data(Game::Poe2)?;
    let data = pob_fixtures::complete_game_data(json!({"game": "poe2", "upstream_commit": "test",
        "skills": [], "gems": [],
        "bases": [base("Adorned Coat", "Body Armour", "body_armour"),
            base("Studded Boots", "Boots", "boots")],
        "renamed_bases": {"Armoured Vest": "Adorned Coat", "Steeltoe Boots": "Studded Boots"}}));
    game_data.data = serde_json::from_value(data)?;
    Ok(game_data)
}

const BUILD: &str = r#"<PathOfBuilding2><Build level="10" className="Sorceress"/>
<Tree activeSpec="1"><Spec treeVersion="0_5" classId="1" nodes=""/></Tree>
<Items activeItemSet="1"><Item id="1">Rarity: RARE
Doom Shell
Armoured Vest
Implicits: 0
+20 to maximum Life</Item>
<Item id="2">Rarity: MAGIC
Hale Steeltoe Boots of Fire
Implicits: 0
+20 to maximum Life</Item>
<ItemSet id="1"><Slot name="Body Armour" itemId="1"/><Slot name="Boots" itemId="2"/></ItemSet>
</Items></PathOfBuilding2>"#;

fn loaded() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data()?);
    state.import_build(BUILD)?;
    Ok(state)
}

#[test]
fn loaded_items_save_the_renamed_base() -> TestResult {
    let state = loaded()?;
    let doc = state.active_build().ok_or("no build")?;
    let texts: Vec<&str> = doc.items.iter().map(|item| item.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Rarity: RARE\nDoom Shell\nAdorned Coat\nImplicits: 0\n+20 to maximum Life",
            "Rarity: MAGIC\nHale Studded Boots of Fire\nImplicits: 0\n+20 to maximum Life",
        ]
    );
    let saved = export_xml(doc, state.game_data(Game::Poe2), Ok(None));
    assert!(saved.contains("Doom Shell\nAdorned Coat"), "{saved}");
    assert!(saved.contains("Hale Studded Boots of Fire"), "{saved}");
    assert!(!saved.contains("Armoured Vest") && !saved.contains("Steeltoe"));
    Ok(())
}

#[test]
fn build_planner_file_names_the_renamed_base() -> TestResult {
    let text = BuildPlannerText {
        name: "A".to_owned(),
        author: "B".to_owned(),
        description: String::new(),
        generated_item_text: true,
    };
    let sets = BuildPlannerSets {
        tree_spec: 1,
        skill_set: 1,
        item_set: 1,
    };
    let file: Value = serde_json::from_str(&loaded()?.build_planner_file(&text, sets)?)?;
    let headers: Vec<&str> = file["inventory_slots"]
        .as_array()
        .ok_or("no inventory slots")?
        .iter()
        .filter_map(|slot| slot["additional_text"].as_str()?.split("\n\n").next())
        .collect();
    assert_eq!(
        headers,
        [
            "<rgb(136, 136, 255)>{<b>{Hale Studded Boots of Fire}}",
            "<rgb(255, 255, 119)>{<b>{Doom Shell\nAdorned Coat}}",
        ]
    );
    Ok(())
}

#[test]
fn entered_items_get_the_renamed_base() -> TestResult {
    let mut state = loaded()?;
    let id = state.add_item("Rarity: RARE\nNew Shell\nSuperior Armoured Vest\nQuality: 20")?;
    state.equip_custom_item("Boots", "Rarity: NORMAL\nSteeltoe Boots")?;
    let doc = state.active_build().ok_or("no build")?;
    let text = |id: u32| doc.items.iter().find(|item| item.id == id).map(|i| &i.text);
    assert_eq!(
        text(id).map(String::as_str),
        Some("Rarity: RARE\nNew Shell\nAdorned Coat\nQuality: 20")
    );
    assert_eq!(
        text(id + 1).map(String::as_str),
        Some("Rarity: NORMAL\nStudded Boots")
    );
    Ok(())
}
