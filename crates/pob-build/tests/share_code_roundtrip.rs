//! Integration tests verifying `export_build_share_code` -> `import_build` -> `evaluate_build`
//! parity for both Path of Exile 1 and Path of Exile 2.

use std::sync::Arc;

use pob_build::{BuildError, BuildState, ClassChange, GameData, decode_tree_url, evaluate_build};
use pob_core::Game;
use pob_core::build_xml::{CalculatedResults, lua_tostring};
use pob_data_gen::tree::PassiveTreeData;
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn node_entry(
    id: u32,
    name: &str,
    kind: &str,
    edges: (&[u32], &[u32]),
    stats: &[&str],
) -> serde_json::Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id,
        "name": name,
        "kind": kind,
        "ascendancy_name": null,
        "class_start_index": null,
        "group_id": null,
        "orbit": null,
        "orbit_index": null,
        "out_edges": edges.0,
        "in_edges": edges.1,
        "stats": stats,
        "grant_passive_points": 0
    })
}

fn minimal_data(game: Game) -> Result<GameData, Box<dyn std::error::Error>> {
    let (version, class_name, ascendancy_name, bonus_stat) = match game {
        Game::Poe1 => ("3_30", "Marauder", "Juggernaut", "+20 to Strength"),
        Game::Poe2 => ("0_5", "Sorceress", "Stormweaver", "+20 to Intelligence"),
    };
    let tree_json = json!({
        "mastery_effects": {},
        "game": game,
        "tree_version": version,
        "upstream_commit": "test",
        "classes": [{
            "id": 1,
            "name": class_name,
            "base_str": 20,
            "base_dex": 14,
            "base_int": 14,
            "start_node": 1,
            "ascendancies": [{ "id": ascendancy_name, "name": ascendancy_name }]
        }],
        "groups": [],
        "nodes": [
            node_entry(1, "Start", "class_start", (&[2], &[]), &[]),
            node_entry(2, "Notable Bonus", "notable", (&[], &[1]), &["+40 to maximum Life", bonus_stat]),
        ]
    });
    let tree: PassiveTreeData = serde_json::from_value(tree_json)?;
    let data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": game, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
    })))?;
    let constants = pob_fixtures::constants(game)?;
    let mod_parser = pob_build::GameModParser::from_tree(&data, &tree, &constants);
    Ok(GameData {
        trees: [(version.to_owned(), tree.clone())].into_iter().collect(),
        data,
        constants,
        display: pob_fixtures::display(game)?,
        keywords: Arc::new(pob_fixtures::keywords(game)?),
        mod_parser,
        game,
        tree,
    })
}

fn starter_xml(game: Game) -> &'static str {
    match game {
        Game::Poe1 => {
            "<PathOfBuilding><Build level=\"80\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
             <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>"
        }
        Game::Poe2 => {
            "<PathOfBuilding2><Build level=\"80\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
             <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>"
        }
    }
}

fn verify_game_roundtrip(game: Game) -> TestResult {
    let game_data = minimal_data(game)?;
    let (class_name, ascendancy_name, bandit) = match game {
        Game::Poe1 => ("Marauder", "Juggernaut", Some("Oak".to_owned())),
        Game::Poe2 => ("Sorceress", "Stormweaver", None),
    };

    let mut original = BuildState::new();
    original.load_game_data(game_data.clone());
    original.import_build(starter_xml(game))?;
    let class = original.class_named(class_name, Some(ascendancy_name))?;
    original.change_class(&ClassChange {
        class,
        connect: false,
        node_id: None,
    })?;
    original.set_build_header(Some(92), bandit)?;
    original.toggle_passive_node(2, 0)?;
    original.add_skill_group(Some("Utility".to_owned()), Some("Gloves".to_owned()))?;
    original.equip_custom_item(
        "Ring 1",
        "Rarity: RARE\nRoundtrip Band\nIron Ring\n+30 to maximum Life",
    )?;
    original.set_config_number("enemyLevel".to_owned(), 84.0)?;
    original.update_notes("Codec round-trip notes".to_owned())?;

    let original_doc = original
        .active_build()
        .ok_or("missing active build before export")?
        .clone();
    let original_eval = evaluate_build(&original_doc, &game_data)?;
    let share_code = original.export_build_share_code()?;

    let mut reimported = BuildState::new();
    reimported.load_game_data(game_data.clone());
    let imported = reimported.import_build(&share_code)?;
    let reimported_doc = reimported
        .active_build()
        .ok_or("missing active build after import")?;
    let reimported_eval = evaluate_build(reimported_doc, &game_data)?;

    assert_eq!(imported.summary.game, game);
    let life = original_eval
        .stat("Life")
        .ok_or("missing calculated Life before export")?;
    assert_eq!(
        reimported_doc.meta.results.player_stat("Life"),
        Some(lua_tostring(life).as_str()),
        "expected the exported Life PlayerStat to match the calculated Life"
    );
    let url = reimported_doc
        .specs
        .first()
        .and_then(|spec| spec.url.as_deref())
        .ok_or("missing exported passive tree URL")?;
    // The URL lists the allocated nodes without the class start node.
    assert_eq!(decode_tree_url(game, url)?.nodes, vec![2]);
    let mut normalized = reimported_doc.clone();
    normalized.meta.results = CalculatedResults::default();
    // A save writes the default state of every sub-section of the Calcs tab, as upstream does.
    normalized.calcs.sections.clear();
    for spec in &mut normalized.specs {
        spec.url = None;
    }
    assert_eq!(normalized, original_doc);
    assert_eq!(reimported_eval.game, game);
    assert_eq!(reimported_eval.stats, original_eval.stats);
    assert!(
        reimported_eval.stat("Life").is_some_and(|life| life > 0.0),
        "expected positive calculated Life after round-trip"
    );
    Ok(())
}

#[test]
fn poe1_share_code_roundtrip_preserves_document_and_evaluation() -> TestResult {
    verify_game_roundtrip(Game::Poe1)
}

#[test]
fn poe2_share_code_roundtrip_preserves_document_and_evaluation() -> TestResult {
    verify_game_roundtrip(Game::Poe2)
}

#[test]
fn invalid_share_code_and_xml_return_clear_errors() {
    let mut state = BuildState::new();
    assert!(matches!(
        state.import_build("not-a-valid-share-code"),
        Err(BuildError::ShareCode(_))
    ));
    assert!(matches!(
        state.import_build("<UnknownRoot/>"),
        Err(BuildError::BuildXml(_))
    ));
}
