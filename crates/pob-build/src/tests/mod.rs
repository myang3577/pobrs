//! Tests with minimal inline fixtures.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use pob_core::Game;
use pob_core::codec::encode_share_code;
use pob_data_gen::default_tree_version;
use serde_json::json;

use super::*;

pub(crate) mod edit;
mod edit_and_preview;
pub(crate) mod history;
mod notes;

pub(crate) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Selects class `class_id` and its ascendancy `ascend_class_id`, as a pick in the class
/// drop-downs does.
pub(crate) fn select_class_ids(
    state: &mut BuildState,
    class_id: u32,
    ascend_class_id: u32,
) -> Result<(), BuildError> {
    state.change_class(&ClassChange {
        class: ClassPick {
            class_id,
            ascend_class_id,
        },
        connect: false,
        node_id: None,
    })
}

/// Selects the class and ascendancy with these names, as a pick in the class drop-downs does.
pub(crate) fn select_class(
    state: &mut BuildState,
    class_name: &str,
    ascendancy_name: Option<&str>,
) -> Result<(), BuildError> {
    let class = state.class_named(class_name, ascendancy_name)?;
    select_class_ids(state, class.class_id, class.ascend_class_id)
}

pub(crate) fn game_data(game: Game) -> Result<GameData, Box<dyn std::error::Error>> {
    let (class, version) = match game {
        Game::Poe1 => ("Marauder", "3_30"),
        Game::Poe2 => ("Sorceress", "0_5"),
    };
    data_with_tree(game, tree_fixture(game, version, class, "+10 to Strength"))
}

/// [`game_data`] with the test bases, which give the items of the tests their item types.
pub(crate) fn game_data_with_bases(game: Game) -> Result<GameData, Box<dyn std::error::Error>> {
    with_test_bases(game_data(game)?)
}

/// `data` with the test bases.
pub(crate) fn with_test_bases(mut data: GameData) -> Result<GameData, Box<dyn std::error::Error>> {
    let mut bundle = serde_json::to_value(&data.data)?;
    bundle["bases"] = test_bases(data.game);
    data.data = serde_json::from_value(bundle)?;
    Ok(data)
}

/// Bases of the items that the tests equip and craft, with their exported item types and socket
/// limits.
fn test_bases(game: Game) -> serde_json::Value {
    let bases: &[(&str, &str, u32)] = match game {
        Game::Poe1 => &[
            ("Amber Amulet", "Amulet", 0),
            ("Gold Amulet", "Amulet", 0),
            ("Onyx Amulet", "Amulet", 0),
            ("Leather Belt", "Belt", 0),
            ("Stygian Vise", "Belt", 1),
            ("Gold Ring", "Ring", 0),
            ("Iron Ring", "Ring", 0),
            ("Steel Ring", "Ring", 0),
            ("Iron Hat", "Helmet", 4),
            ("Astral Plate", "Body Armour", 6),
            ("Granite Flask", "Flask", 0),
            ("Vaal Axe", "Two Handed Axe", 6),
        ],
        Game::Poe2 => &[
            ("Amber Amulet", "Amulet", 0),
            ("Gold Amulet", "Amulet", 0),
            ("Jade Amulet", "Amulet", 0),
            ("Stellar Amulet", "Amulet", 0),
            ("Heavy Belt", "Belt", 0),
        ],
    };
    bases
        .iter()
        .map(|&(name, item_type, sockets)| {
            let mut base = pob_fixtures::item_base(name, item_type, &[]);
            if sockets > 0 {
                base["socket_limit"] = json!(sockets);
            }
            base
        })
        .collect()
}

/// Game data with the supplied tree and empty item and skill tables.
pub(crate) fn data_with_tree(
    game: Game,
    tree: serde_json::Value,
) -> Result<GameData, Box<dyn std::error::Error>> {
    let version = tree["tree_version"].as_str().unwrap_or_default().to_owned();
    let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(tree)?;
    let data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": game, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
    })))?;
    let trees = [(version, tree.clone())].into_iter().collect();
    let constants = pob_fixtures::constants(game)?;
    let mod_parser = GameModParser::from_tree(&data, &tree, &constants);
    Ok(GameData {
        game,
        tree,
        trees,
        data,
        constants,
        display: pob_fixtures::display(game)?,
        keywords: Arc::new(pob_fixtures::keywords(game)?),
        mod_parser,
    })
}

fn xml(game: Game) -> String {
    let (root, class, tree) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", "3_30"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", "0_5"),
    };
    format!(
        "<{root}><Build level=\"10\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"{tree}\" classId=\"1\" nodes=\"\"/></Tree></{root}>"
    )
}

#[test]
fn imports_xml_and_share_code() -> TestResult {
    let xml = xml(Game::Poe1);
    let from_xml = import_build_input(&xml)?;
    let from_code = import_build_input(&encode_share_code(&xml)?)?;
    assert_eq!(from_xml, from_code);
    assert_eq!(from_xml.game, Game::Poe1);
    assert_eq!(from_xml.meta.level, 10);
    Ok(())
}

#[test]
fn rejects_garbage_input() {
    assert!(matches!(
        import_build_input("not a build!"),
        Err(BuildError::ShareCode(_))
    ));
    assert!(matches!(
        import_build_input("<Unknown/>"),
        Err(BuildError::BuildXml(_))
    ));
}

#[test]
fn evaluates_both_games() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let doc = import_build_input(&xml(game))?;
        let out = evaluate_build(&doc, &game_data(game)?)?;
        assert_eq!(out.game, game);
        assert!(out.stat("Life").is_some_and(|life| life > 0.0));
        assert_eq!(
            out.to_parity_output().get("Life"),
            Some(&json!(out.stats["Life"]))
        );
    }
    Ok(())
}

#[test]
fn rejects_game_data_for_other_game() -> TestResult {
    let doc = import_build_input(&xml(Game::Poe1))?;
    let err = evaluate_build(&doc, &game_data(Game::Poe2)?);
    assert!(matches!(err, Err(BuildError::GameMismatch { .. })));
    Ok(())
}

#[test]
fn import_switches_game_and_evaluates_when_loaded() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe2)?);

    let poe1 = state.import_build(&xml(Game::Poe1))?;
    assert_eq!(state.active_game(), Game::Poe1);
    assert!(poe1.output.is_none(), "no PoE 1 data is loaded");

    let poe2 = state.import_build(&xml(Game::Poe2))?;
    assert_eq!(state.active_game(), Game::Poe2);
    assert!(poe2.output.is_some());
    assert_eq!(poe2.summary.class_name.as_deref(), Some("Sorceress"));

    let status = state.session_status();
    assert_eq!(status.loaded_games, vec![Game::Poe2]);
    assert_eq!(status.active_build, Some(poe2.summary));
    Ok(())
}

#[test]
fn failed_import_keeps_state() {
    let mut state = BuildState::new();
    state.switch_game(Game::Poe2);
    assert!(state.import_build("<broken").is_err());
    assert_eq!(state.active_game(), Game::Poe2);
    assert!(state.active_build().is_none());
}

#[test]
fn switches_between_poe1_and_poe2() {
    let mut state = BuildState::new();
    assert_eq!(state.active_game(), Game::Poe1);

    let status = state.switch_game(Game::Poe2);
    assert_eq!(status.active_game, Game::Poe2);
    assert_eq!(
        status.poe1.target_tree_version,
        default_tree_version(Game::Poe1)
    );
    assert_eq!(
        status.poe2.target_tree_version,
        default_tree_version(Game::Poe2)
    );
}

pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    pub(crate) fn new(prefix: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path =
            std::env::temp_dir().join(format!("pob_build_{prefix}_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn tree_fixture(
    game: Game,
    version: &str,
    class: &str,
    bonus_stat: &str,
) -> serde_json::Value {
    let classes = match game {
        Game::Poe1 => json!([
            {"id": 1, "name": class, "base_str": 20, "base_dex": 10, "base_int": 10,
             "start_node": 1, "ascendancies": [
                 {"id": "Juggernaut", "name": "Juggernaut"},
                 {"id": "Berserker", "name": "Berserker"}
             ]},
            {"id": 3, "name": "Witch", "base_str": 14, "base_dex": 14, "base_int": 32,
             "start_node": 1, "ascendancies": [
                 {"id": "Necromancer", "name": "Necromancer"}
             ]}
        ]),
        Game::Poe2 => json!([
            {"id": 1, "name": class, "base_str": 20, "base_dex": 10, "base_int": 10,
             "start_node": 1, "ascendancies": [
                 {"id": "Stormweaver", "name": "Stormweaver", "internal_id": "Sorceress1"}
             ]},
            {"id": 8, "name": "Monk", "base_str": 15, "base_dex": 20, "base_int": 20,
             "start_node": 1, "ascendancies": [
                 {"id": "Invoker", "name": "Invoker", "internal_id": "Monk2"}
             ]}
        ]),
    };
    json!({
        "mastery_effects": {},
        "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": classes,
        "groups": [],
        "nodes": [
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "normal", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2, "name": "Bonus", "kind": "notable", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [1], "stats": [bonus_stat], "grant_passive_points": 0}
        ]
    })
}

#[test]
fn active_spec_index_is_one_based_and_falls_back_to_first() -> TestResult {
    let xml = "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
        <Tree activeSpec=\"2\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1\"/><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"2\"/>\
        </Tree></PathOfBuilding>";
    let mut doc = import_build_input(xml)?;
    assert_eq!(active_spec_index(&doc), Some(1));
    assert_eq!(
        active_spec(&doc).map(|spec| spec.nodes.clone()),
        Some(vec![2])
    );
    for out_of_range in [0, 3] {
        doc.active_spec = out_of_range;
        assert_eq!(active_spec_index(&doc), Some(0));
        assert_eq!(
            active_spec(&doc).map(|spec| spec.nodes.clone()),
            Some(vec![1])
        );
    }
    doc.specs.clear();
    assert_eq!(active_spec_index(&doc), None);
    assert!(active_spec(&doc).is_none());
    Ok(())
}
