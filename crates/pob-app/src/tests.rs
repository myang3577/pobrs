//! Tests with minimal inline fixtures.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use pob_core::Game;
use pob_core::codec::encode_share_code;
use serde_json::json;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(crate) fn bundle(game: Game) -> Result<GameBundle, Box<dyn std::error::Error>> {
    let (class, version) = match game {
        Game::Poe1 => ("Marauder", "3_30"),
        Game::Poe2 => ("Sorceress", "0_5"),
    };
    bundle_with_tree(game, tree_fixture(game, version, class, "+10 to Strength"))
}

/// A bundle with the given tree JSON and no game data.
pub(crate) fn bundle_with_tree(
    game: Game,
    tree: serde_json::Value,
) -> Result<GameBundle, Box<dyn std::error::Error>> {
    let version = tree["tree_version"].as_str().unwrap_or_default().to_owned();
    let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(tree)?;
    let data = serde_json::from_value(json!({
        "game": game, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
    }))?;
    let trees = BTreeMap::from([(version, tree.clone())]);
    Ok(GameBundle {
        game,
        tree,
        trees,
        data,
        constants: None,
    })
}

fn xml(game: Game) -> String {
    let (root, class) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress"),
    };
    format!(
        "<{root}><Build level=\"10\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></{root}>"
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
        Err(AppError::ShareCode(_))
    ));
    assert!(matches!(
        import_build_input("<Unknown/>"),
        Err(AppError::BuildXml(_))
    ));
}

#[test]
fn evaluates_both_games() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let doc = import_build_input(&xml(game))?;
        let out = evaluate_build(&doc, &bundle(game)?)?;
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
fn rejects_bundle_of_other_game() -> TestResult {
    let doc = import_build_input(&xml(Game::Poe1))?;
    let err = evaluate_build(&doc, &bundle(Game::Poe2)?);
    assert!(matches!(err, Err(AppError::GameMismatch { .. })));
    Ok(())
}

#[test]
fn import_switches_game_and_evaluates_when_loaded() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(bundle(Game::Poe2)?);

    let poe1 = state.import_build(&xml(Game::Poe1))?;
    assert_eq!(state.active_game(), Game::Poe1);
    assert!(poe1.output.is_none(), "no PoE 1 data is loaded");

    let poe2 = state.import_build(&xml(Game::Poe2))?;
    assert_eq!(state.active_game(), Game::Poe2);
    assert!(poe2.output.is_some());
    assert_eq!(poe2.summary.class_name.as_deref(), Some("Sorceress"));

    let status = state.status();
    assert_eq!(status.loaded_games, vec![Game::Poe2]);
    assert_eq!(status.active_build, Some(poe2.summary));
    Ok(())
}

#[test]
fn failed_import_keeps_state() {
    let mut state = AppState::new();
    state.switch_game(Game::Poe2);
    assert!(state.import_build("<broken").is_err());
    assert_eq!(state.active_game(), Game::Poe2);
    assert!(state.active_build().is_none());
}

#[test]
fn switches_between_poe1_and_poe2() {
    let mut state = AppState::new();
    assert_eq!(state.active_game(), Game::Poe1);

    let status = state.switch_game(Game::Poe2);
    assert_eq!(status.active_game, Game::Poe2);
    assert_eq!(status.poe1.target_tree_version, "3_30");
    assert_eq!(status.poe2.target_tree_version, "0_5");
}

pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    pub(crate) fn new(prefix: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path =
            std::env::temp_dir().join(format!("pob_app_{prefix}_{}_{nanos}", std::process::id()));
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
                 {"id": "Stormweaver", "name": "Stormweaver"}
             ]},
            {"id": 8, "name": "Monk", "base_str": 15, "base_dex": 20, "base_int": 20,
             "start_node": 1, "ascendancies": [
                 {"id": "Invoker", "name": "Invoker"}
             ]}
        ]),
    };
    json!({
        "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": classes,
        "groups": [],
        "nodes": [
            {"id": 1, "name": "Start", "kind": "normal", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"id": 2, "name": "Bonus", "kind": "notable", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [1], "stats": [bonus_stat], "grant_passive_points": 0}
        ]
    })
}

fn write_multi_tree_dir(prefix: &str) -> Result<(TempDir, GameBundle), Box<dyn std::error::Error>> {
    let dir = TempDir::new(prefix)?;
    let data = json!({
        "game": Game::Poe2, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
    });
    fs::write(
        dir.0.join("game-data-poe2.json"),
        serde_json::to_string(&data)?,
    )?;
    fs::write(
        dir.0.join("tree-poe2-0_5.json"),
        serde_json::to_string(&tree_fixture(
            Game::Poe2,
            "0_5",
            "Sorceress",
            "+10 to Intelligence",
        ))?,
    )?;
    fs::write(
        dir.0.join("tree-poe2-0_3.json"),
        serde_json::to_string(&tree_fixture(
            Game::Poe2,
            "0_3",
            "Sorceress",
            "+40 to Intelligence",
        ))?,
    )?;
    let bundle = GameBundle::load_from_dir(Game::Poe2, &dir.0)?;
    Ok((dir, bundle))
}

#[test]
fn loads_multiple_tree_versions_and_normalizes_lookup() -> TestResult {
    let (_dir, bundle) = write_multi_tree_dir("multi_tree")?;
    assert_eq!(bundle.trees.len(), 2);
    assert_eq!(bundle.tree_for_version(Some("0_3")).tree_version, "0_3");
    assert_eq!(bundle.tree_for_version(Some("0.3")).tree_version, "0_3");
    assert_eq!(bundle.tree_for_version(Some("0_5")).tree_version, "0_5");
    assert_eq!(bundle.tree_for_version(Some("0_2")).tree_version, "0_5");
    assert_eq!(bundle.tree_for_version(None).tree_version, "0_5");
    Ok(())
}

#[test]
fn evaluates_against_spec_tree_version() -> TestResult {
    let (_dir, bundle) = write_multi_tree_dir("eval_tree_version")?;
    let xml_03 = "<PathOfBuilding2><Build level=\"10\" className=\"Sorceress\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"0_3\" classId=\"1\" nodes=\"1,2\"/></Tree>\
        </PathOfBuilding2>";
    let xml_05 = "<PathOfBuilding2><Build level=\"10\" className=\"Sorceress\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"1,2\"/></Tree>\
        </PathOfBuilding2>";

    let out_03 = evaluate_build(&import_build_input(xml_03)?, &bundle)?;
    let out_05 = evaluate_build(&import_build_input(xml_05)?, &bundle)?;
    assert_eq!(out_03.stat("Int"), Some(50.0));
    assert_eq!(out_05.stat("Int"), Some(20.0));
    Ok(())
}

#[test]
fn active_spec_index_is_one_based_and_falls_back_to_first() -> TestResult {
    let xml = "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
        <Tree activeSpec=\"2\"><Spec classId=\"1\" nodes=\"1\"/><Spec classId=\"1\" nodes=\"2\"/>\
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

#[test]
fn stat_breakdown_surfaces_tree_item_and_config_sources_for_both_games() -> TestResult {
    assert!(supported_breakdown_stats(Game::Poe1).contains(&"ImpaleDPS"));
    assert!(!supported_breakdown_stats(Game::Poe1).contains(&"Spirit"));
    assert!(supported_breakdown_stats(Game::Poe2).contains(&"Spirit"));
    assert!(supported_breakdown_stats(Game::Poe2).contains(&"SpellBlockChance"));
    assert!(!supported_breakdown_stats(Game::Poe2).contains(&"ImpaleDPS"));

    for (game, root, class) in [
        (Game::Poe1, "PathOfBuilding", "Marauder"),
        (Game::Poe2, "PathOfBuilding2", "Sorceress"),
    ] {
        let doc = import_build_input(&format!(
            "<{root}><Build level=\"10\" className=\"{class}\" mainSocketGroup=\"1\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\"/></Tree>\
             <Items activeItemSet=\"1\">\
               <Item id=\"1\">Rarity: RARE\nDoom Bite\nIron Ring\n+15 to Strength</Item>\
               <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet>\
             </Items>\
             <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">\
               <Input name=\"customMods\" string=\"+25 to Strength\"/>\
             </ConfigSet></Config></{root}>"
        ))?;
        let game_bundle = bundle(game)?;
        let out = evaluate_build(&doc, &game_bundle)?;
        let breakdown = stat_breakdown(&doc, &game_bundle, "Str")?.ok_or("missing Str")?;

        assert_eq!(breakdown.stat_key, "Str");
        assert_eq!(Some(breakdown.final_value), out.stat("Str"));
        assert!(
            breakdown
                .entries
                .iter()
                .any(|e| e.source.starts_with("Tree:"))
        );
        assert!(
            breakdown
                .entries
                .iter()
                .any(|e| e.source.starts_with("Item:"))
        );
        assert!(
            breakdown
                .entries
                .iter()
                .any(|e| e.source.contains("Config") || e.source.contains("Custom")),
            "expected config source in {:?}",
            breakdown.entries
        );
        assert_eq!(stat_breakdown(&doc, &game_bundle, "UnsupportedStat")?, None);
    }

    let doc = import_build_input(&xml(Game::Poe1))?;
    assert!(matches!(
        stat_breakdown(&doc, &bundle(Game::Poe2)?, "Life"),
        Err(AppError::GameMismatch { .. })
    ));
    Ok(())
}

#[test]
fn sanitize_breakdown_drops_non_finite_totals_and_rows() -> TestResult {
    use pob_core::breakdown::{BreakdownEntry, StatBreakdown};
    use pob_core::mod_db::ModType;

    use crate::evaluate::sanitize_breakdown;

    for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut bad_final = StatBreakdown::new("TotalDPS");
        bad_final.final_value = non_finite;
        assert_eq!(sanitize_breakdown(bad_final), None);

        let mut bad_base = StatBreakdown::new("TotalDPS");
        bad_base.base_total = non_finite;
        assert_eq!(sanitize_breakdown(bad_base), None);
    }

    let mut mixed = StatBreakdown::new("Life");
    mixed.final_value = 120.0;
    mixed.base_total = 100.0;
    mixed.inc_total = 20.0;
    mixed.override_value = Some(f64::INFINITY);
    mixed.entries = vec![
        BreakdownEntry {
            mod_name: "Life".to_owned(),
            mod_type: ModType::Base,
            value: 50.0,
            source: "Tree:Node".to_owned(),
            primary: true,
        },
        BreakdownEntry {
            mod_name: "Life".to_owned(),
            mod_type: ModType::Inc,
            value: f64::NAN,
            source: "Broken".to_owned(),
            primary: true,
        },
    ];
    let clean = sanitize_breakdown(mixed).ok_or("expected finite breakdown")?;
    assert_eq!(clean.override_value, None);
    assert_eq!(clean.entries.len(), 1);
    assert_eq!(clean.entries[0].value, 50.0);
    let json = serde_json::to_value(&clean)?;
    assert!(json["final_value"].is_number());
    assert!(json["override_value"].is_null());
    Ok(())
}
