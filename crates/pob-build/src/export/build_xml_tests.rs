//! Tests for passive tree URL export and refreshed `<Spec><URL>` and `<PlayerStat>` XML metadata.

use pob_core::FullDpsPart;
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, CalculatedResults, TreeSpec};
use pob_core::codec::decode_share_code;
use pob_core::tree_url::{TREE_URL_PREFIX, decode_tree_url, encode_tree_url};
use serde_json::{Value, json};

use crate::tests::data_with_tree;
use crate::{BuildError, BuildState, GameData, UnifiedCalcOutput, export};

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
fn url_data(game: Game) -> Result<GameData, Box<dyn std::error::Error>> {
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
    data_with_tree(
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
        .results
        .player_stat(stat)
        .ok_or_else(|| format!("missing {stat} PlayerStat"))?;
    Ok(raw.parse()?)
}

#[test]
fn export_active_tree_url_excludes_start_nodes_and_keeps_clusters_and_masteries() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(url_data(Game::Poe1)?);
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

    let no_class = BuildState::new();
    assert!(matches!(
        no_class.export_active_tree_url(),
        Err(BuildError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn xml_and_share_code_export_refresh_spec_urls_and_player_stats() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(url_data(Game::Poe1)?);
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
            <Spec title="MissingClass" treeVersion="3_30" nodes="1,2"><URL>{node_2_url}</URL></Spec>
            <Spec title="OtherNodes" treeVersion="3_30" nodes="1,3"><URL>{node_2_url}</URL></Spec>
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

    assert_eq!(reparsed.meta.results.player_stat("StaleStat"), None);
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

/// The saved stats follow `buildMode:Save`: the sidebar stats whose flags the main skill has, the
/// child stats by their joined names, then `extraSaveStats`, the minion stats, and the parts of
/// Full DPS by DPS. Values are as Lua `tostring` writes them.
#[test]
fn saved_stats_follow_the_display_lists_of_upstream() -> TestResult {
    let doc = BuildDocument::parse("<PathOfBuilding><Build level=\"1\"/></PathOfBuilding>")?;
    let mut output = UnifiedCalcOutput::poe1_stats([
        ("AverageDamage", 5.0),
        ("Life", f64::INFINITY),
        ("MainHand.Accuracy", 100.5),
        ("FireResist", f64::NAN),
        ("PowerCharges", 3.0),
        ("Minion.Life", 250.0),
    ]);
    output.full_dps_parts = vec![
        FullDpsPart::skill("Arc", 1.0, 10.0),
        FullDpsPart::skill("Spark", 2.0, 20.0),
    ];
    let game_data = url_data(Game::Poe1)?;
    let xml = export::export_xml(&doc, Some(&game_data), Ok(Some(output)));
    let results = BuildDocument::parse(&xml)?.meta.results;
    let stats: Vec<(&str, &str)> = results
        .player_stats
        .iter()
        .map(|saved| (saved.stat.as_str(), saved.value.as_str()))
        .collect();
    // AverageDamage needs the attack flag.
    assert_eq!(
        stats,
        [
            ("MainHandAccuracy", "100.5"),
            ("Life", "inf"),
            ("FireResist", "nan"),
            ("PowerCharges", "3"),
        ]
    );
    let minion: Vec<_> = results
        .minion_stats
        .iter()
        .map(|s| s.stat.as_str())
        .collect();
    assert_eq!(minion, ["Life"]);
    let skills: Vec<(&str, &str)> = results
        .full_dps_skills
        .iter()
        .map(|skill| (skill.stat.as_str(), skill.value.as_str()))
        .collect();
    assert_eq!(skills, [("2x Spark", "40"), ("Arc", "10")]);
    assert_eq!(results.buffs, None);
    Ok(())
}

#[test]
fn failed_calculation_clears_player_stats_and_missing_data_keeps_them() -> TestResult {
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding><Build level="1"><PlayerStat stat="Life" value="7"/></Build>
        <Tree activeSpec="1"><Spec classId="1" nodes=""/></Tree></PathOfBuilding>"#,
    )?;
    let game_data = url_data(Game::Poe1)?;
    let failed = export::prepared_export_document(
        &doc,
        Some(&game_data),
        Err(BuildError::Calc("broken".to_owned())),
    );
    assert_eq!(failed.meta.results, CalculatedResults::default());
    let without_data = export::prepared_export_document(&doc, None, Ok(None));
    assert_eq!(without_data.meta.results.player_stat("Life"), Some("7"));
    Ok(())
}

#[test]
fn poe2_tree_url_import_and_export_refresh_spirit_and_class() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(url_data(Game::Poe2)?);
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
