use pob_core::Game;
use pob_core::build_xml::RawItem;
use serde_json::json;

use crate::edit_tests::{doc, state_with};
use crate::tests::bundle_with_tree;
use crate::{
    AppError, AppState, ItemCraftPatch, TaggedModLine, evaluate_build, item_craft_state,
    passive_tree_annotations,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn craft_build(game: Game, text: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let (root, class, version) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", "3_30"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", "0_5"),
    };
    let xml = format!(
        r#"<{root}><Build level="40" className="{class}"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
        <Items activeItemSet="1"><Item id="1">{text}</Item>
        <ItemSet id="1"><Slot name="Amulet" itemId="1"/></ItemSet></Items></{root}>"#
    );
    let mut state = state_with(&xml)?;
    state.load_bundle(bundle_with_tree(game, json!({
        "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": [{"id": 1, "name": class, "start_node": 1, "ascendancies": [],
                     "base_str": 20, "base_dex": 10, "base_int": 10}],
        "groups": [],
        "nodes": [
            {"id": 1, "name": "Start", "kind": "class_start", "stats": [],
             "out_edges": [], "in_edges": [], "grant_passive_points": 0},
            {"id": 15, "name": "Heavy Buffer", "kind": "notable", "stats": ["+100 to maximum Life"],
             "out_edges": [], "in_edges": [], "grant_passive_points": 0},
        ],
    }))?);
    Ok(state)
}

fn tag(tag: &str, text: &str) -> TaggedModLine {
    TaggedModLine {
        tag: tag.to_owned(),
        text: text.to_owned(),
    }
}

fn raw(state: &AppState) -> Result<&RawItem, Box<dyn std::error::Error>> {
    doc(state)?
        .items
        .first()
        .ok_or_else(|| "missing item".into())
}

fn assert_anoint(state: &AppState, present: bool) -> TestResult {
    let build = doc(state)?;
    let bundle = state.bundle(build.game).ok_or("missing bundle")?;
    let annotations = passive_tree_annotations(build, bundle);
    let ids: Vec<_> = annotations
        .anointed_nodes
        .iter()
        .map(|node| node.node_id)
        .collect();
    assert_eq!(ids, if present { &[15][..] } else { &[] });
    Ok(())
}

fn life(state: &AppState) -> Result<f64, Box<dyn std::error::Error>> {
    let build = doc(state)?;
    let bundle = state.bundle(build.game).ok_or("missing bundle")?;
    evaluate_build(build, bundle)?
        .stat("Life")
        .ok_or_else(|| "missing life".into())
}

#[test]
fn poe1_craft_round_trip_updates_equipped_item_and_anoint() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nIron Beads\nGold Amulet\nItem Level: 60\nNote: Keep this\n         Implicits: 1\n+12 to Dexterity\n+(10-30) to maximum Life\n<ModRange id=\"2\" range=\"1\"/>",
    )?;
    let original = raw(&state)?.clone();
    let before = life(&state)?;
    state.update_item_craft(
        1,
        ItemCraftPatch {
            rarity: Some("unique".into()),
            name: Some("Silver Beads".into()),
            base_name: Some("Jade Amulet".into()),
            quality: Some(30),
            corrupted: Some(true),
            mirrored: Some(true),
            anoint: Some(Some("heavy buffer".into())),
            catalyst: Some(Some("fertile".into())),
            catalyst_quality: Some(20),
            influences: Some(vec!["Elder".into(), "Eater of Worlds".into()]),
            synthesised: Some(true),
            sockets: Some("r-g-b w a".into()),
            add_mod: Some(tag("implicit", "+5 to Intelligence")),
            ..ItemCraftPatch::default()
        },
    )?;
    let updated = raw(&state)?.clone();
    let metadata = item_craft_state(Game::Poe1, &updated);
    assert_eq!(metadata.rarity, "UNIQUE");
    assert_eq!(metadata.name, "Silver Beads");
    assert_eq!(metadata.base_name, "Jade Amulet");
    assert_eq!(metadata.quality, Some(30));
    assert!(metadata.corrupted && metadata.mirrored && metadata.synthesised);
    assert_eq!(metadata.catalyst.as_deref(), Some("Fertile"));
    assert_eq!(metadata.catalyst_quality, Some(20));
    assert_eq!(metadata.influences, ["Elder", "Eater of Worlds"]);
    assert_eq!(metadata.sockets, "R-G-B W A");
    assert_eq!(metadata.anoint.as_deref(), Some("Heavy Buffer"));
    assert!(updated.text.contains("Implicits: 3"));
    assert!(updated.text.contains("Note: Keep this"));
    assert_eq!(updated.mod_ranges[0].id, 4);
    assert_anoint(&state, true)?;
    assert!((life(&state)? - before - 100.0).abs() <= 1e-6);

    state.undo()?;
    assert_eq!(raw(&state)?, &original);
    assert_anoint(&state, false)?;
    state.redo()?;
    assert_eq!(raw(&state)?, &updated);
    assert_anoint(&state, true)?;
    state.update_item_craft(
        1,
        ItemCraftPatch {
            anoint: Some(None),
            catalyst: Some(None),
            influences: Some(Vec::new()),
            synthesised: Some(false),
            remove_mod_index: Some(0),
            add_mod: Some(tag("fractured", "+8 to Intelligence")),
            ..ItemCraftPatch::default()
        },
    )?;
    let raw = raw(&state)?;
    assert!(raw.text.contains("Implicits: 1"));
    assert_eq!(raw.mod_ranges[0].id, 2);
    assert!(raw.text.contains("{fractured}+8 to Intelligence"));
    let metadata = item_craft_state(Game::Poe1, raw);
    assert!(metadata.catalyst.is_none() && metadata.catalyst_quality.is_none());
    assert!(!metadata.synthesised && metadata.influences.is_empty());
    assert_anoint(&state, false)?;
    Ok(())
}

#[test]
fn poe2_craft_sets_sockets_and_instills_and_clears_flags() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: MAGIC\nJade Amulet\nItem Level: 60\nSockets: S\nSockets: J\nRune: Test Rune\n         Implicits: 1\n{rune}+15% to Fire Resistance\n+14 to maximum Life",
    )?;
    let before = raw(&state)?.clone();
    state.update_item_craft(
        1,
        ItemCraftPatch {
            rarity: Some("RARE".into()),
            name: Some("Storm Beads".into()),
            base_name: Some("Gold Amulet".into()),
            quality: Some(25),
            twice_corrupted: Some(true),
            mirrored: Some(true),
            sockets: Some("s s s".into()),
            anoint: Some(Some("Heavy Buffer".into())),
            add_mod: Some(tag("crafted", "+5 to Strength")),
            ..ItemCraftPatch::default()
        },
    )?;
    let after = raw(&state)?.clone();
    let metadata = item_craft_state(Game::Poe2, &after);
    assert_eq!(metadata.name, "Storm Beads");
    assert_eq!(metadata.base_name, "Gold Amulet");
    assert_eq!(metadata.quality, Some(25));
    assert!(metadata.corrupted && metadata.twice_corrupted && metadata.mirrored);
    assert!(after.text.contains("Sockets: S S S J\nRune: Test Rune"));
    assert!(after.text.contains("Implicits: 2"));
    assert!(
        !metadata
            .mods
            .iter()
            .any(|line| line.text.contains("Fire Resistance"))
    );
    assert_anoint(&state, true)?;

    let crafted = metadata
        .mods
        .iter()
        .position(|line| line.tag == "crafted")
        .ok_or("missing crafted line")?;
    state.update_item_craft(
        1,
        ItemCraftPatch {
            corrupted: Some(false),
            mirrored: Some(false),
            anoint: Some(None),
            remove_mod_index: Some(crafted),
            add_mod: Some(tag("explicit", "+5 to Dexterity")),
            ..ItemCraftPatch::default()
        },
    )?;
    let metadata = item_craft_state(Game::Poe2, raw(&state)?);
    assert!(!metadata.corrupted && !metadata.twice_corrupted && !metadata.mirrored);
    assert!(raw(&state)?.text.contains("Implicits: 1"));
    assert!(metadata.mods.contains(&tag("explicit", "+5 to Dexterity")));
    assert_anoint(&state, false)?;

    state.undo()?;
    assert_eq!(raw(&state)?, &after);
    state.undo()?;
    assert_eq!(raw(&state)?, &before);
    state.redo()?;
    assert_eq!(raw(&state)?, &after);
    Ok(())
}

#[test]
fn craft_adds_and_removes_first_mods_of_pool_item() -> TestResult {
    let mut state = craft_build(Game::Poe2, "Rarity: NORMAL\nJade Amulet")?;
    let id = state
        .add_item("Item Class: Amulets\nRarity: NORMAL\nGold Amulet\n--------\nItem Level: 70\n")?;
    state.update_item_craft(
        id,
        ItemCraftPatch {
            anoint: Some(Some("Heavy Buffer".into())),
            add_mod: Some(tag("explicit", "+15 to Dexterity")),
            ..ItemCraftPatch::default()
        },
    )?;
    let item = &doc(&state)?.items[1];
    assert!(
        item.text
            .contains("Implicits: 1\n{enchant}Allocates Heavy Buffer\n+15 to Dexterity")
    );
    assert_eq!(item.id, id);
    assert_anoint(&state, false)?;
    state.update_item_craft(
        id,
        ItemCraftPatch {
            remove_mod_index: Some(1),
            ..ItemCraftPatch::default()
        },
    )?;
    assert!(!doc(&state)?.items[1].text.contains("+15 to Dexterity"));
    Ok(())
}

#[test]
fn craft_rejects_invalid_patches_without_recording_edits() -> TestResult {
    let mut state = craft_build(Game::Poe1, "Rarity: RARE\nBeads\nGold Amulet")?;
    let before = raw(&state)?.clone();
    let patches = [
        ItemCraftPatch {
            name: Some("Injected\nCorrupted".into()),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            anoint: Some(Some("Unknown Node".into())),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            quality: Some(31),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            catalyst: Some(Some("Unknown".into())),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            sockets: Some("R--G".into()),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            twice_corrupted: Some(true),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            remove_mod_index: Some(0),
            ..ItemCraftPatch::default()
        },
    ];
    for patch in patches {
        assert!(matches!(
            state.update_item_craft(1, patch),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(raw(&state)?, &before);
        assert!(!state.can_undo());
    }
    Ok(())
}

#[test]
fn crafting_patch_json_distinguishes_omitted_and_null_fields() -> TestResult {
    let omitted: ItemCraftPatch = serde_json::from_value(json!({}))?;
    let clear: ItemCraftPatch = serde_json::from_value(json!({"anoint": null, "catalyst": null}))?;
    assert_eq!(omitted.anoint, None);
    assert_eq!(omitted.catalyst, None);
    assert_eq!(clear.anoint, Some(None));
    assert_eq!(clear.catalyst, Some(None));
    assert_eq!(serde_json::to_value(omitted)?.get("anoint"), None);
    assert_eq!(
        serde_json::to_value(clear)?.get("anoint"),
        Some(&serde_json::Value::Null)
    );
    Ok(())
}

#[test]
fn craft_removal_indexes_match_metadata_with_loaded_flask_bases() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: MAGIC\nGranite Flask\nImplicits: 0\n+1500 to Armour\n+5 to Strength",
    )?;
    let mut bundle = state.bundle(Game::Poe1).cloned().ok_or("missing bundle")?;
    bundle.data.bases = serde_json::from_value(json!([{
        "name": "Granite Flask", "item_type": "Flask", "req_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "tags": ["flask"],
        "flask": {"life": 0, "mana": 0, "duration": 5, "charges_used": 1, "charges_max": 5,
                  "buff": ["+1500 to Armour"]}
    }]))?;
    state.load_bundle(bundle);
    let metadata = item_craft_state(Game::Poe1, raw(&state)?);
    let index = metadata
        .mods
        .iter()
        .position(|line| line.text == "+5 to Strength")
        .ok_or("missing strength line")?;
    state.update_item_craft(
        1,
        ItemCraftPatch {
            remove_mod_index: Some(index),
            ..ItemCraftPatch::default()
        },
    )?;
    let text = &raw(&state)?.text;
    assert!(text.contains("+1500 to Armour"));
    assert!(!text.contains("+5 to Strength"));
    Ok(())
}
