//! Integration tests for official passive tree URL import/export and refreshed XML export metadata.

use std::collections::BTreeMap;

use pob_app::{AppError, AppState, GameBundle, decode_tree_url, encode_tree_url};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::codec::decode_share_code;
use pob_core::tree_url::{DEFAULT_POE1_TREE_URL_PREFIX, TreeUrlError};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn class_entry(
    id: u32,
    name: &str,
    attrs: [u32; 3],
    start_node: u32,
    ascendancies: &[&str],
) -> serde_json::Value {
    let asc: Vec<_> = ascendancies
        .iter()
        .map(|a| json!({"id": a, "name": a}))
        .collect();
    json!({
        "id": id,
        "name": name,
        "base_str": attrs[0],
        "base_dex": attrs[1],
        "base_int": attrs[2],
        "start_node": start_node,
        "ascendancies": asc
    })
}

fn test_bundle(game: Game) -> Result<GameBundle, Box<dyn std::error::Error>> {
    let (version, classes, nodes) = match game {
        Game::Poe1 => (
            "3_30",
            json!([
                class_entry(1, "Marauder", [32, 14, 14], 1, &["Juggernaut", "Berserker"]),
                class_entry(3, "Witch", [14, 14, 32], 10, &["Necromancer"])
            ]),
            json!([
                {"id": 1, "name": "Marauder Start", "kind": "class_start", "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
                {"id": 2, "name": "Strength Node", "kind": "normal", "out_edges": [3], "in_edges": [1], "stats": ["+20 to Strength"], "grant_passive_points": 0},
                {"id": 3, "name": "Life Mastery", "kind": "mastery", "out_edges": [], "in_edges": [2], "stats": [], "mastery_effect_ids": [101, 102], "grant_passive_points": 0},
                {"id": 10, "name": "Witch Start", "kind": "class_start", "out_edges": [11], "in_edges": [], "stats": [], "grant_passive_points": 0},
                {"id": 11, "name": "Intelligence Node", "kind": "notable", "out_edges": [], "in_edges": [10], "stats": ["+35 to Intelligence"], "grant_passive_points": 0},
                {"id": 12, "name": "Necro Start", "kind": "ascendancy_start", "ascendancy_name": "Necromancer", "out_edges": [13], "in_edges": [], "stats": [], "grant_passive_points": 0},
                {"id": 13, "name": "Necro Notable", "kind": "notable", "ascendancy_name": "Necromancer", "out_edges": [], "in_edges": [12], "stats": ["+50 to maximum Life"], "grant_passive_points": 0}
            ]),
        ),
        Game::Poe2 => (
            "0_5",
            json!([
                class_entry(1, "Sorceress", [10, 10, 30], 1, &["Stormweaver"]),
                class_entry(8, "Monk", [15, 25, 20], 20, &["Invoker"])
            ]),
            json!([
                {"id": 1, "name": "Sorceress Start", "kind": "class_start", "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
                {"id": 2, "name": "Spirit Node", "kind": "notable", "out_edges": [], "in_edges": [1], "stats": ["+30 to Spirit"], "grant_passive_points": 0},
                {"id": 20, "name": "Monk Start", "kind": "class_start", "out_edges": [21], "in_edges": [], "stats": [], "grant_passive_points": 0},
                {"id": 21, "name": "Dex Node", "kind": "notable", "out_edges": [], "in_edges": [20], "stats": ["+40 to Dexterity"], "grant_passive_points": 0}
            ]),
        ),
    };
    let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(json!({
        "game": game,
        "tree_version": version,
        "upstream_commit": "test",
        "classes": classes,
        "groups": [],
        "nodes": nodes,
        "mastery_effects": {
            "101": ["+50 to maximum Life"],
            "102": ["+15 to all Attributes"]
        }
    }))?;
    let data = serde_json::from_value(json!({
        "game": game,
        "upstream_commit": "test",
        "bases": [],
        "gems": [],
        "skills": []
    }))?;
    let trees = BTreeMap::from([(version.to_owned(), tree.clone())]);
    Ok(GameBundle {
        game,
        tree,
        trees,
        data,
        constants: None,
    })
}

#[test]
fn export_active_tree_url_excludes_start_nodes_and_preserves_clusters_and_masteries() -> TestResult
{
    let xml = r#"<PathOfBuilding>
        <Build level="50" className="Witch" ascendClassName="Necromancer"/>
        <Tree activeSpec="1">
            <Spec treeVersion="3_30" classId="3" ascendClassId="1" secondaryAscendClassId="5"
                  nodes="10,11,12,13,3,65550" masteryEffects="{3,101}"/>
        </Tree>
    </PathOfBuilding>"#;
    let mut state = AppState::new();
    state.load_bundle(test_bundle(Game::Poe1)?);
    state.import_build(xml)?;

    let url = state.export_active_tree_url()?;
    assert!(url.starts_with(DEFAULT_POE1_TREE_URL_PREFIX));
    let decoded = decode_tree_url(Game::Poe1, &url)?;
    assert_eq!(decoded.class_id, 3);
    assert_eq!(decoded.ascend_class_id, 1);
    assert_eq!(decoded.secondary_ascend_class_id, 5);
    // Start nodes 10 (ClassStart) and 12 (AscendancyStart) are excluded like upstream PoB.
    assert_eq!(decoded.nodes, vec![3, 11, 13]);
    assert_eq!(decoded.cluster_nodes, vec![65_550]);
    assert_eq!(decoded.mastery_effects, vec![(3, 101)]);
    Ok(())
}

#[test]
fn import_tree_url_updates_spec_class_masteries_clears_weapon_sets_supports_undo_and_evaluates()
-> TestResult {
    let xml = r#"<PathOfBuilding>
        <Build level="50" className="Marauder" ascendClassName="Juggernaut"/>
        <Tree activeSpec="1">
            <Spec treeVersion="3_30" classId="1" ascendClassId="1" nodes="1,2">
                <WeaponSet1 nodes="2"/>
            </Spec>
        </Tree>
    </PathOfBuilding>"#;
    let mut state = AppState::new();
    state.load_bundle(test_bundle(Game::Poe1)?);
    let initial = state.import_build(xml)?;
    let initial_int = initial
        .output
        .as_ref()
        .and_then(|out| out.stat("Int"))
        .unwrap_or(0.0);
    assert!(!state.is_dirty());

    let target = TreeSpec {
        class_id: Some(3),
        ascend_class_id: Some(1),
        secondary_ascend_class_id: 2,
        nodes: vec![11, 13, 3, 65_540],
        mastery_effects: vec![(3, 101)],
        ..TreeSpec::default()
    };
    let incoming_url = encode_tree_url(Game::Poe1, &target, None)?;

    let output = state
        .import_tree_url(&incoming_url)?
        .ok_or("expected evaluated output")?;
    assert!(state.is_dirty());
    assert!(state.can_undo());

    let doc = state.active_build().ok_or("missing active build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Witch"));
    assert_eq!(doc.meta.ascend_class_name.as_deref(), Some("Necromancer"));
    let spec = &doc.specs[0];
    assert_eq!(spec.class_id, Some(3));
    assert_eq!(spec.ascend_class_id, Some(1));
    assert_eq!(spec.secondary_ascend_class_id, 2);
    // Class start (10) and ascendancy start (12) are automatically allocated alongside decoded IDs.
    assert!(spec.nodes.contains(&10));
    assert!(spec.nodes.contains(&12));
    assert!(spec.nodes.contains(&11));
    assert!(spec.nodes.contains(&13));
    assert!(spec.nodes.contains(&3));
    assert!(spec.nodes.contains(&65_540));
    assert_eq!(spec.mastery_effects, vec![(3, 101)]);
    assert_eq!(spec.weapon_sets, BTreeMap::new());

    let updated_int = output.stat("Int").unwrap_or(0.0);
    assert!(
        updated_int > initial_int,
        "Witch + +35 Int notable should raise Int ({initial_int} -> {updated_int})"
    );

    // Undo restores original Marauder tree and weapon set.
    state.undo()?;
    assert!(!state.is_dirty());
    let undone = state.active_build().ok_or("missing build after undo")?;
    assert_eq!(undone.meta.class_name.as_deref(), Some("Marauder"));
    assert_eq!(undone.specs[0].nodes, vec![1, 2]);
    assert_eq!(undone.specs[0].weapon_sets.get(&1), Some(&vec![2]));

    // Redo reapplies the imported tree URL.
    state.redo()?;
    assert!(state.is_dirty());
    let redone = state.active_build().ok_or("missing build after redo")?;
    assert_eq!(redone.meta.class_name.as_deref(), Some("Witch"));
    assert!(redone.specs[0].nodes.contains(&11));
    Ok(())
}

#[test]
fn import_tree_url_validates_errors_and_preserves_state_on_failure() -> TestResult {
    let mut empty = AppState::new();
    assert!(matches!(
        empty.export_active_tree_url(),
        Err(AppError::NoActiveBuild)
    ));
    assert!(matches!(
        empty.import_tree_url("AAAABgEAAAAA"),
        Err(AppError::NoActiveBuild)
    ));

    let xml = r#"<PathOfBuilding>
        <Build level="10" className="Marauder"/>
        <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1,2"/></Tree>
    </PathOfBuilding>"#;
    let mut state = AppState::new();
    state.load_bundle(test_bundle(Game::Poe1)?);
    state.import_build(xml)?;

    // Invalid base64 returns AppError::TreeUrl.
    assert!(matches!(
        state.import_tree_url("not!valid!url"),
        Err(AppError::TreeUrl(TreeUrlError::InvalidBase64(_)))
    ));
    // Unknown class ID 99 fails validation against loaded tree.
    let bad_class_url = encode_tree_url(
        Game::Poe1,
        &TreeSpec {
            class_id: Some(99),
            ..TreeSpec::default()
        },
        None,
    )?;
    assert!(matches!(
        state.import_tree_url(&bad_class_url),
        Err(AppError::InvalidInput(_))
    ));
    // Unknown ascendancy ID 3 for Witch (only 1 ascendancy in fixture).
    let bad_asc_url = encode_tree_url(
        Game::Poe1,
        &TreeSpec {
            class_id: Some(3),
            ascend_class_id: Some(3),
            ..TreeSpec::default()
        },
        None,
    )?;
    assert!(matches!(
        state.import_tree_url(&bad_asc_url),
        Err(AppError::InvalidInput(_))
    ));
    assert!(!state.can_undo());
    assert!(!state.is_dirty());
    assert_eq!(
        state.active_build().map(|d| d.specs[0].nodes.clone()),
        Some(vec![1, 2])
    );

    // Spec without class_id cannot be exported as a tree URL.
    let no_class_xml = r#"<PathOfBuilding><Build level="10"/>
        <Tree activeSpec="1"><Spec nodes="1,2"/></Tree></PathOfBuilding>"#;
    let mut no_class = AppState::new();
    no_class.import_build(no_class_xml)?;
    assert!(matches!(
        no_class.export_active_tree_url(),
        Err(AppError::TreeUrl(TreeUrlError::MissingClassId))
    ));
    Ok(())
}

#[test]
fn xml_and_share_code_export_refresh_spec_urls_and_player_stats() -> TestResult {
    let xml = r#"<PathOfBuilding>
        <Build level="40" className="Marauder">
            <PlayerStat stat="Life" value="1"/>
            <PlayerStat stat="StaleStat" value="999"/>
        </Build>
        <Tree activeSpec="1">
            <Spec title="Main" treeVersion="3_30" classId="1" nodes="1,2">
                <URL>https://example.com/stale</URL>
            </Spec>
            <Spec title="MissingClass" nodes="2">
                <URL>https://example.com/preserved</URL>
            </Spec>
        </Tree>
    </PathOfBuilding>"#;
    let mut state = AppState::new();
    state.load_bundle(test_bundle(Game::Poe1)?);
    state.import_build(xml)?;

    // Allocate mastery node 3 and assign effect 101 (+50 max Life).
    state.toggle_passive_node(3, 0)?;
    state.set_mastery_effect(3, Some(101))?;

    let exported_xml = state.export_build_xml()?;
    let share_code = state.export_build_share_code()?;
    assert_eq!(decode_share_code(&share_code)?, exported_xml);

    let reparsed = BuildDocument::parse(&exported_xml)?;
    // Spec 0 URL is refreshed to reflect nodes 2 and 3 + mastery (3, 101), excluding start node 1.
    let refreshed_url = reparsed.specs[0]
        .url
        .as_deref()
        .ok_or("missing refreshed URL")?;
    assert!(refreshed_url.starts_with(DEFAULT_POE1_TREE_URL_PREFIX));
    let decoded = decode_tree_url(Game::Poe1, refreshed_url)?;
    assert_eq!(decoded.class_id, 1);
    assert_eq!(decoded.nodes, vec![2, 3]);
    assert_eq!(decoded.mastery_effects, vec![(3, 101)]);

    // Spec 1 has no class_id, so its existing URL is preserved verbatim.
    assert_eq!(
        reparsed.specs[1].url.as_deref(),
        Some("https://example.com/preserved")
    );

    // PlayerStats are refreshed from live evaluation; stale values are replaced.
    assert!(!reparsed.meta.player_stats.contains_key("StaleStat"));
    let exported_life: f64 = reparsed
        .meta
        .player_stats
        .get("Life")
        .ok_or("missing exported Life PlayerStat")?
        .parse()?;
    let exported_str: f64 = reparsed
        .meta
        .player_stats
        .get("Str")
        .ok_or("missing exported Str PlayerStat")?
        .parse()?;
    assert!(
        exported_life > 100.0,
        "expected fresh Life, got {exported_life}"
    );
    assert!((exported_str - 52.0).abs() < 1e-6, "32 base + 20 node = 52");
    for (stat, raw) in &reparsed.meta.player_stats {
        let parsed: f64 = raw.parse()?;
        assert!(parsed.is_finite(), "non-finite PlayerStat {stat}={raw}");
    }
    Ok(())
}

#[test]
fn poe2_tree_url_import_and_export_refresh_spirit_and_class() -> TestResult {
    let xml = r#"<PathOfBuilding2>
        <Build level="30" className="Sorceress">
            <PlayerStat stat="Spirit" value="0"/>
        </Build>
        <Tree activeSpec="1">
            <Spec treeVersion="0_5" classId="1" nodes="1,2"/>
        </Tree>
    </PathOfBuilding2>"#;
    let mut state = AppState::new();
    state.load_bundle(test_bundle(Game::Poe2)?);
    state.import_build(xml)?;

    let exported = BuildDocument::parse(&state.export_build_xml()?)?;
    let spirit: f64 = exported
        .meta
        .player_stats
        .get("Spirit")
        .ok_or("missing Spirit PlayerStat")?
        .parse()?;
    assert!(spirit >= 30.0, "expected >= 30 Spirit, got {spirit}");

    let monk_url = encode_tree_url(
        Game::Poe2,
        &TreeSpec {
            class_id: Some(8),
            ascend_class_id: Some(1),
            nodes: vec![21],
            ..TreeSpec::default()
        },
        None,
    )?;
    let output = state
        .import_tree_url(&monk_url)?
        .ok_or("expected PoE 2 evaluated output")?;
    assert_eq!(
        state
            .active_build()
            .and_then(|d| d.meta.class_name.as_deref()),
        Some("Monk")
    );
    assert_eq!(
        state
            .active_build()
            .and_then(|d| d.meta.ascend_class_name.as_deref()),
        Some("Invoker")
    );
    assert!(output.stat("Dex").unwrap_or(0.0) >= 65.0);
    let active_url = state.export_active_tree_url()?;
    let decoded = decode_tree_url(Game::Poe2, &active_url)?;
    assert_eq!(decoded.class_id, 8);
    assert_eq!(decoded.ascend_class_id, 1);
    assert_eq!(decoded.nodes, vec![21]);
    Ok(())
}
