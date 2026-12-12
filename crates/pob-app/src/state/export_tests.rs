//! Tests for passive tree URL export and refreshed `<Spec><URL>` and `<PlayerStat>` XML metadata.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::codec::decode_share_code;
use pob_core::tree_url::{TREE_URL_PREFIX, decode_tree_url, encode_tree_url};
use serde_json::{Value, json};

use crate::tests::bundle_with_tree;
use crate::{AppError, AppState, GameBundle, UnifiedCalcOutput, export};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn node(id: u32, kind: &str, out: &[u32], stats: &[&str]) -> Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id, "name": format!("Node {id}"), "kind": kind, "out_edges": out,
        "in_edges": [], "stats": stats, "grant_passive_points": 0
    })
}

fn class(id: u32, name: &str, attrs: [u32; 3], start: u32, ascendancy: &str) -> Value {
    json!({
        "id": id, "name": name, "base_str": attrs[0], "base_dex": attrs[1],
        "base_int": attrs[2], "start_node": start,
        "ascendancies": [{"id": ascendancy, "name": ascendancy}]
    })
}

/// `PoE` 1: Marauder 1 -> 2 (+20 Str) -> 3 (mastery), Witch 10 -> 11, Necromancer 12 -> 13.
/// `PoE` 2: Sorceress 1 -> 2 (+30 Spirit), Monk 20 -> 21 (+40 Dex).
fn url_bundle(game: Game) -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut mastery = node(3, "mastery", &[], &[]);
    mastery["mastery_effect_ids"] = json!([101]);
    let mut necro_start = node(12, "ascendancy_start", &[13], &[]);
    necro_start["ascendancy_name"] = json!("Necromancer");
    let mut necro_notable = node(13, "notable", &[], &["+50 to maximum Life"]);
    necro_notable["ascendancy_name"] = json!("Necromancer");
    let (version, classes, nodes) = match game {
        Game::Poe1 => (
            "3_30",
            json!([
                class(1, "Marauder", [32, 14, 14], 1, "Juggernaut"),
                class(3, "Witch", [14, 14, 32], 10, "Necromancer")
            ]),
            json!([
                node(1, "class_start", &[2], &[]),
                node(2, "normal", &[3], &["+20 to Strength"]),
                mastery,
                node(10, "class_start", &[11], &[]),
                node(11, "notable", &[], &["+35 to Intelligence"]),
                necro_start,
                necro_notable
            ]),
        ),
        Game::Poe2 => (
            "0_5",
            json!([
                class(1, "Sorceress", [10, 10, 30], 1, "Stormweaver"),
                class(8, "Monk", [15, 25, 20], 20, "Invoker")
            ]),
            json!([
                node(1, "class_start", &[2], &[]),
                node(2, "notable", &[], &["+30 to Spirit"]),
                node(20, "class_start", &[21], &[]),
                node(21, "notable", &[], &["+40 to Dexterity"])
            ]),
        ),
    };
    bundle_with_tree(
        game,
        json!({
            "game": game, "tree_version": version, "upstream_commit": "test",
            "classes": classes, "groups": [], "nodes": nodes,
            "mastery_effects": {"101": ["+50 to maximum Life"]}
        }),
    )
}

fn exported_stat(doc: &BuildDocument, stat: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let raw = doc
        .meta
        .player_stats
        .get(stat)
        .ok_or_else(|| format!("missing {stat} PlayerStat"))?;
    Ok(raw.parse()?)
}

#[test]
fn export_active_tree_url_excludes_start_nodes_and_keeps_clusters_and_masteries() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(url_bundle(Game::Poe1)?);
    state.import_build(
        r#"<PathOfBuilding><Build level="50" className="Witch" ascendClassName="Necromancer"/>
        <Tree activeSpec="1"><Spec treeVersion="3_30" classId="3" ascendClassId="1"
        secondaryAscendClassId="5" nodes="10,11,12,13,3,65550" masteryEffects="{3,101}"/>
        </Tree></PathOfBuilding>"#,
    )?;

    let url = state.export_active_tree_url()?;
    assert!(url.starts_with(TREE_URL_PREFIX));
    let decoded = decode_tree_url(Game::Poe1, &url)?;
    assert_eq!(
        (
            decoded.class_id,
            decoded.ascend_class_id,
            decoded.secondary_ascend_class_id
        ),
        (3, 1, 5)
    );
    // Start nodes 10 and 12 are left out, like upstream `EncodeURL`.
    assert_eq!(decoded.nodes, vec![3, 11, 13]);
    assert_eq!(decoded.cluster_nodes, vec![65_550]);
    assert_eq!(decoded.mastery_effects, vec![(3, 101)]);

    let no_class = AppState::new();
    assert!(matches!(
        no_class.export_active_tree_url(),
        Err(AppError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn xml_and_share_code_export_refresh_spec_urls_and_player_stats() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(url_bundle(Game::Poe1)?);
    let node_2_url = encode_tree_url(&TreeSpec {
        class_id: Some(1),
        nodes: vec![2],
        ..TreeSpec::default()
    })?;
    state.import_build(&format!(
        r#"<PathOfBuilding><Build level="40" className="Marauder">
            <PlayerStat stat="Life" value="1"/><PlayerStat stat="StaleStat" value="999"/>
        </Build><Tree activeSpec="1">
            <Spec title="Main" treeVersion="3_30" classId="1" nodes="1,2">
                <URL>https://example.com/stale</URL></Spec>
            <Spec title="MissingClass" nodes="1,2"><URL>{node_2_url}</URL></Spec>
            <Spec title="OtherNodes" nodes="1,3"><URL>{node_2_url}</URL></Spec>
        </Tree></PathOfBuilding>"#,
    ))?;
    let before_edit = BuildDocument::parse(&state.export_build_xml()?)?;
    state.toggle_passive_node(3, 0)?;
    state.set_mastery_effect(3, Some(101))?;

    let exported_xml = state.export_build_xml()?;
    assert_eq!(
        decode_share_code(&state.export_build_share_code()?)?,
        exported_xml
    );
    let reparsed = BuildDocument::parse(&exported_xml)?;
    let refreshed_url = reparsed.specs[0].url.as_deref().ok_or("missing URL")?;
    let decoded = decode_tree_url(Game::Poe1, refreshed_url)?;
    assert_eq!(decoded.nodes, vec![2, 3]);
    assert_eq!(decoded.mastery_effects, vec![(3, 101)]);
    // A spec without a class ID has no new URL. It keeps its URL only when the nodes are the same.
    assert_eq!(reparsed.specs[1].url.as_deref(), Some(node_2_url.as_str()));
    assert_eq!(reparsed.specs[2].url, None);

    assert!(!reparsed.meta.player_stats.contains_key("StaleStat"));
    assert!((exported_stat(&reparsed, "Str")? - 52.0).abs() < 1e-6);
    // The edit invalidates the stored calculation, so the mastery Life shows after the edit.
    let life_before = exported_stat(&before_edit, "Life")?;
    let life_after = exported_stat(&reparsed, "Life")?;
    assert!(life_after > life_before, "{life_before} -> {life_after}");
    state.undo()?;
    state.undo()?;
    let undone = BuildDocument::parse(&state.export_build_xml()?)?;
    assert!((exported_stat(&undone, "Life")? - life_before).abs() < 1e-6);
    Ok(())
}

#[test]
fn an_infinite_stat_exports_as_upstream_writes_it() -> TestResult {
    let doc = BuildDocument::parse("<PathOfBuilding><Build level=\"1\"/></PathOfBuilding>")?;
    let output = UnifiedCalcOutput::poe1_stats([
        ("ChaosMaximumHitTaken", f64::INFINITY),
        ("Life", f64::NAN),
    ]);
    let xml = export::export_xml(&doc, None, Ok(Some(output)));
    let stats = BuildDocument::parse(&xml)?.meta.player_stats;
    let expected = [("ChaosMaximumHitTaken".to_owned(), "inf".to_owned())];
    assert_eq!(stats, expected.into());
    Ok(())
}

#[test]
fn failed_calculation_clears_player_stats_and_missing_data_keeps_them() -> TestResult {
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding><Build level="1"><PlayerStat stat="Life" value="7"/></Build>
        <Tree activeSpec="1"><Spec classId="1" nodes=""/></Tree></PathOfBuilding>"#,
    )?;
    let bundle = url_bundle(Game::Poe1)?;
    let failed = export::prepared_export_document(
        &doc,
        Some(&bundle),
        Err(AppError::Calc("broken".to_owned())),
    );
    assert!(failed.meta.player_stats.is_empty());
    let without_data = export::prepared_export_document(&doc, None, Ok(None));
    assert_eq!(
        without_data
            .meta
            .player_stats
            .get("Life")
            .map(String::as_str),
        Some("7")
    );
    Ok(())
}

#[test]
fn poe2_tree_url_import_and_export_refresh_spirit_and_class() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(url_bundle(Game::Poe2)?);
    state.import_build(
        r#"<PathOfBuilding2><Build level="30" className="Sorceress">
            <PlayerStat stat="Spirit" value="0"/></Build>
        <Tree activeSpec="1"><Spec treeVersion="0_5" classId="1" nodes="1,2"/></Tree>
        </PathOfBuilding2>"#,
    )?;
    let exported = BuildDocument::parse(&state.export_build_xml()?)?;
    assert!(exported_stat(&exported, "Spirit")? >= 30.0);

    let monk = TreeSpec {
        class_id: Some(8),
        ascend_class_id: Some(1),
        nodes: vec![21],
        ..TreeSpec::default()
    };
    state.import_tree_url(&encode_tree_url(&monk)?, "Monk".to_owned())?;
    let output = state.evaluate_active_build()?.ok_or("no output")?;
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Monk"));
    assert_eq!(doc.meta.ascend_class_name.as_deref(), Some("Invoker"));
    assert!(output.stat("Dex").unwrap_or(0.0) >= 65.0);
    let decoded = decode_tree_url(Game::Poe2, &state.export_active_tree_url()?)?;
    assert_eq!((decoded.class_id, decoded.ascend_class_id), (8, 1));
    assert_eq!(decoded.nodes, vec![21]);
    Ok(())
}
