//! New builds from build planner files, on the small tree and data of the export tests.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use serde_json::{Value, json};

use crate::export::{gem_note, planner_test_data, slot_note};
use crate::{BuildError, BuildState, ImportTarget, OldVersion, PassiveAttribute};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The tree of the test data has no ascendancy.
const GUESSED_CLASS: &str =
    "The file has no ascendancy, so the class was guessed from the tree as Sorceress.";

/// A state with a `PoE` 1 build and the `PoE` 2 data.
fn state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(planner_test_data()?);
    state.new_build(Game::Poe1)?;
    Ok(state)
}

fn file(name: &str, slots: &Value) -> Value {
    json!({
        "name": name,
        "author": null,
        "passives": ["life1", "life2"],
        "skills": [{"id": "Metadata/Items/Gems/SkillGemSpark",
            "support_skills": ["Metadata/Items/Gems/SupportGemA"]}],
        "inventory_slots": slots,
    })
}

fn helmet(text: &str) -> Value {
    json!([{"inventory_id": "Helm1", "additional_text": text}])
}

/// The build and the warnings of the import of `input`.
fn import(input: &Value) -> Result<(BuildDocument, Vec<String>), Box<dyn std::error::Error>> {
    let mut state = state()?;
    let import = state.import_build(&input.to_string())?;
    let doc = state.active_build().ok_or("no build")?.clone();
    Ok((doc, import.warnings))
}

#[test]
fn a_planner_file_opens_as_a_new_build_with_its_tree_skills_and_items() -> TestResult {
    let mut planner = file(
        "Frost Mage",
        &helmet("Iron Hat\n1. +12 to maximum Life\n2. +30% to Fire Resistance"),
    );
    planner["author"] = json!("Someone");
    planner["description"] = json!("<b>{Stay} back");
    planner["passives"] = json!(["life1", {"id": "life2",
        "additional_text": "Allocate Intelligence"}]);
    let (doc, warnings) = import(&planner)?;
    assert_eq!(warnings, [GUESSED_CLASS]);
    assert_eq!(doc.game, Game::Poe2);
    assert_eq!(doc.meta.class_name.as_deref(), Some("Sorceress"));
    let spec = &doc.specs[0];
    assert_eq!(spec.title.as_deref(), Some("Frost Mage"));
    assert!([1, 2, 3].iter().all(|id| spec.nodes.contains(id)));
    assert_eq!(
        PassiveAttribute::chosen(spec, 3),
        Some(PassiveAttribute::Intelligence)
    );
    assert_eq!(doc.skill_sets[0].groups[0].gems.len(), 2);
    let slot = &doc.item_sets[0].slots[0];
    assert_eq!((slot.name.as_str(), slot.item_id), ("Helmet", 1));
    assert_eq!(slot_note(slot), None);
    let item = &doc.items[0].text;
    assert!(
        item.starts_with("Rarity: RARE\nNew Item\nIron Hat\n"),
        "{item}"
    );
    assert!(
        item.ends_with("\n+12 to maximum Life\n+30% to Fire Resistance"),
        "{item}"
    );
    assert_eq!(
        doc.notes.as_deref(),
        Some("Frost Mage\nAuthor: Someone\n\nStay back")
    );
    Ok(())
}

#[test]
fn the_files_of_one_build_are_its_loadouts() -> TestResult {
    let hat = helmet("Iron Hat\n+12 to maximum Life");
    let (doc, warnings) = import(&json!([
        file("Early - Boss - Frost Mage", &hat),
        file("Late - Frost Mage", &hat),
        file("Late - Frost Mage", &helmet("Life > Resistances")),
    ]))?;
    let titles = [
        doc.specs.iter().map(|spec| &spec.title).collect::<Vec<_>>(),
        doc.skill_sets.iter().map(|set| &set.title).collect(),
        doc.item_sets.iter().map(|set| &set.title).collect(),
    ];
    let expected = ["Early - Boss", "Late", "Late (2)"].map(|title| Some(title.to_owned()));
    for titles in titles {
        assert_eq!(titles, expected.iter().collect::<Vec<_>>());
    }
    assert_eq!(
        [doc.active_spec, doc.active_skill_set, doc.active_item_set],
        [3, 3, 3]
    );
    assert_eq!(doc.notes.as_deref(), Some("Frost Mage"));
    assert_eq!(doc.items.len(), 1);
    assert_eq!(doc.item_sets[1].slots[0].item_id, doc.items[0].id);
    assert_eq!(
        warnings,
        [
            GUESSED_CLASS,
            "The file has no attribute for 1 attribute passive(s). They give Strength.",
            "Late (2): No item was added for Helmet. See the slot notes.",
        ]
    );
    Ok(())
}

#[test]
fn a_loadout_name_loses_a_build_name_that_the_site_cut() -> TestResult {
    let cases: [(&[&str], &[&str], &str); 2] = [
        (
            &[
                "Endgame - [1.0] Frost Mage - Leveling",
                "Act 5-6 - [1.0] Frost Mage - Lev",
                "Early - Maps - [1.0] Frost",
            ],
            &["Endgame", "Act 5-6", "Early - Maps"],
            "[1.0] Frost Mage - Leveling",
        ),
        (
            &["Endgame - Frost Mage", "Fire Mage"],
            &["Endgame - Frost Mage", "Fire Mage"],
            "Endgame - Frost Mage",
        ),
    ];
    for (names, expected, build) in cases {
        let files: Vec<_> = names.iter().map(|name| file(name, &json!([]))).collect();
        let (doc, _) = import(&json!(files))?;
        let titles = doc.specs.iter().filter_map(|spec| spec.title.as_deref());
        assert_eq!(titles.collect::<Vec<_>>(), expected);
        assert_eq!(doc.notes.as_deref(), Some(build));
    }
    Ok(())
}

#[test]
fn the_loadout_with_the_most_passives_is_active() -> TestResult {
    let slots = json!([]);
    let mut campaign = file("Campaign", &slots);
    campaign["passives"] = json!(["life1"]);
    let (doc, _) = import(&json!([file("Endgame", &slots), campaign]))?;
    assert_eq!(
        [doc.active_spec, doc.active_skill_set, doc.active_item_set],
        [1, 1, 1]
    );
    Ok(())
}

#[test]
fn a_gem_gets_its_level_and_quality_or_its_note() -> TestResult {
    let gem = |text: Value| -> Result<_, Box<dyn std::error::Error>> {
        let mut planner = file("A", &json!([]));
        planner["skills"][0]["additional_text"] = text;
        let (doc, _) = import(&planner)?;
        let gem = &doc.skill_sets[0].groups[0].gems[0];
        Ok((gem.level, gem.quality, gem_note(gem).map(str::to_owned)))
    };
    let (level, quality, _) = gem(json!(null))?;
    assert_eq!(
        gem(json!("Level 12, 7% Quality"))?,
        (Some(12), Some(7), None)
    );
    assert_eq!(gem(json!("Level 3"))?, (Some(3), Some(0), None));
    for note in ["Level this first", "Level 3, then 5"] {
        let expected = (level, quality, Some(note.to_owned()));
        assert_eq!(gem(json!(note))?, expected);
    }
    Ok(())
}

#[test]
fn a_warning_is_only_about_what_the_build_does_not_have() -> TestResult {
    let hat = "Iron Hat\n+12 to maximum Life";
    let mut planner = file(
        "A",
        &json!([
            {"inventory_id": "Helm1", "additional_text": "Life > Resistances"},
            {"inventory_id": "Helm1", "additional_text": hat},
            {"inventory_id": "Helm1", "additional_text": "Or a crown"},
        ]),
    );
    // This attribute passive has no path to the class start.
    planner["passives"] = json!(["life2"]);
    let (doc, warnings) = import(&planner)?;
    let slot = &doc.item_sets[0].slots[0];
    assert_eq!(slot.item_id, 1);
    assert_eq!(slot_note(slot), Some("Life > Resistances\n\nOr a crown"));
    assert!(
        !warnings
            .iter()
            .any(|text| text.contains("Helmet") || text.contains("attribute passive")),
        "{warnings:?}"
    );
    Ok(())
}

#[test]
fn a_slot_keeps_the_text_that_its_item_does_not_have() -> TestResult {
    let text = "Iron Hat\n+12 to maximum Life\n+# to Strength\nSings 3 songs";
    let (doc, warnings) = import(&file("A", &helmet(text)))?;
    let slot = &doc.item_sets[0].slots[0];
    assert_eq!(slot.item_id, 1);
    assert_eq!(slot_note(slot), Some(text));
    let item = &doc.items[0].text;
    assert!(
        item.ends_with("\n+12 to maximum Life\nSings 3 songs"),
        "{item}"
    );
    assert!(
        warnings.contains(
            &"Some modifiers of Helmet weren't recognized. See the slot notes.".to_owned()
        )
    );

    let slots = json!([
        {"inventory_id": "Weapon1", "unique_name": "Not A Unique"},
        {"inventory_id": "Nowhere1", "additional_text": "Iron Hat"},
        {"inventory_id": "Charm1", "slot_x": 1, "additional_text": "Any charm"},
    ]);
    let (doc, warnings) = import(&file("A", &slots))?;
    let slots: Vec<_> = doc.item_sets[0]
        .slots
        .iter()
        .map(|slot| (slot.name.as_str(), slot.item_id, slot_note(slot)))
        .collect();
    assert_eq!(
        slots,
        [
            ("Weapon 1", 0, Some("Not A Unique")),
            ("Charm 2", 0, Some("Any charm")),
        ]
    );
    assert!(warnings.contains(&"1 unknown item slot(s) were skipped.".to_owned()));
    Ok(())
}

#[test]
fn a_planner_file_needs_the_game_data_and_content() -> TestResult {
    let planner = file("A", &json!([])).to_string();
    let mut unloaded = BuildState::new();
    assert!(matches!(
        unloaded.import_build(&planner),
        Err(BuildError::GameDataNotLoaded(Game::Poe2))
    ));
    let mut state = state()?;
    assert!(state.import_build(r#"{"name": "A"}"#).is_err());
    let link = "https://example.com/build";
    state.import_build_to(&planner, ImportTarget::New, Some(link), OldVersion::Ask)?;
    let doc = state.active_build().ok_or("no build")?;
    assert_eq!(doc.import_attribute("importLink"), Some(link));
    Ok(())
}
