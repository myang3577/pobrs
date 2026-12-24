//! Builds of old passive tree versions on the committed game data: each tree layout and art format
//! of upstream loads, calculates, shows as older, and converts to the target tree.

use std::error::Error;
use std::path::Path;
use std::sync::OnceLock;

use pob_build::{
    BuildError, BuildState, GameData, ImportTarget, OldVersion, active_spec, evaluate_build,
    tree_versions,
};
use pob_core::Game;
use pob_data_gen::tree::NodeKind;

type TestResult = Result<(), Box<dyn Error>>;

/// One version of each tree layout and art format: the layout before 3.10, 12 node slots on
/// orbits 2 and 3 before 3.17, the first masteries with effects, the sprites in `tree.lua` from
/// 3.19, a ruthless tree, an alternate tree, and the Graft tree.
const OLD_VERSIONS: [&str; 8] = [
    "2_6",
    "3_9",
    "3_15",
    "3_16",
    "3_19",
    "3_22_ruthless",
    "3_25_alternate",
    "3_27",
];

fn poe1_data() -> Result<&'static GameData, String> {
    static DATA: OnceLock<Result<GameData, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        GameData::load_from_dir(Game::Poe1, &dir).map_err(|err| err.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// A Marauder build on tree `version` with the class start and a node next to it.
fn marauder_build(game_data: &GameData, version: &str) -> Result<(String, u32), String> {
    let tree = game_data
        .tree_for_version(Some(version))
        .map_err(|err| err.to_string())?;
    let class = tree
        .classes
        .iter()
        .find(|class| class.name == "Marauder")
        .ok_or("no Marauder")?;
    let start = class.start_node.ok_or("no Marauder start")?;
    let next = tree
        .neighbors(start)
        .into_iter()
        .find(|&id| {
            tree.node(id)
                .is_some_and(|node| node.kind == NodeKind::Normal && node.ascendancy_name.is_none())
        })
        .ok_or("no node next to the Marauder start")?;
    let xml = format!(
        "<PathOfBuilding><Build level=\"10\" targetVersion=\"3_0\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec title=\"Old\" treeVersion=\"{version}\" classId=\"{}\" \
         ascendClassId=\"0\" nodes=\"{start},{next}\"/></Tree></PathOfBuilding>",
        class.id
    );
    Ok((xml, next))
}

/// A state with the Marauder build on tree `version` imported, and the node next to the start.
fn imported(game_data: &GameData, version: &str) -> Result<(BuildState, u32), Box<dyn Error>> {
    let (xml, next) = marauder_build(game_data, version)?;
    let mut state = BuildState::new();
    state.load_game_data(game_data.clone());
    state.import_build(&xml)?;
    Ok((state, next))
}

#[test]
fn builds_of_each_old_tree_format_load_and_calculate_on_their_tree() -> TestResult {
    let game_data = poe1_data()?;
    for version in OLD_VERSIONS {
        let (state, next) = imported(game_data, version)?;
        let doc = state.active_build().ok_or("no build")?;
        let spec = active_spec(doc).ok_or("no spec")?;
        assert_eq!(spec.tree_version.as_deref(), Some(version));
        assert!(spec.nodes.contains(&next), "{version} keeps its nodes");
        evaluate_build(doc, game_data)?;
        let versions = tree_versions(doc, game_data);
        assert!(versions.is_older(), "{version} is an older tree");
        assert_eq!(versions.target, "3_30");
    }
    Ok(())
}

#[test]
fn converting_an_old_tree_moves_the_spec_to_the_target_tree_of_its_variant() -> TestResult {
    let game_data = poe1_data()?;
    for (version, converted) in [
        ("2_6", "3_30"),
        ("3_15", "3_30"),
        ("3_22_ruthless", "3_30_ruthless"),
        ("3_25_alternate", "3_30"),
    ] {
        let (mut state, _) = imported(game_data, version)?;
        let doc = state.active_build().ok_or("no build")?;
        let target = tree_versions(doc, game_data).convert_target;
        assert_eq!(target, converted);
        state.convert_tree_spec(&target, false)?;
        let doc = state.active_build().ok_or("no build")?;
        let spec = active_spec(doc).ok_or("no spec")?;
        assert_eq!(spec.tree_version.as_deref(), Some(converted), "{version}");
        assert!(!tree_versions(doc, game_data).is_older());
    }
    Ok(())
}

/// Upstream `TreeTab:Load` opens a spec without a version on `defaultTreeVersion`.
#[test]
fn a_spec_without_a_version_opens_on_the_first_tree_of_several_tree_builds() -> TestResult {
    let game_data = poe1_data()?;
    let (xml, next) = marauder_build(game_data, "3_6")?;
    let xml = xml.replace(" treeVersion=\"3_6\"", "");
    assert!(!xml.contains("treeVersion"));
    let mut state = BuildState::new();
    state.load_game_data(game_data.clone());
    state.import_build(&xml)?;
    let doc = state.active_build().ok_or("no build")?;
    let spec = active_spec(doc).ok_or("no spec")?;
    assert_eq!(spec.tree_version.as_deref(), Some("3_6"));
    assert!(spec.nodes.contains(&next));
    assert!(tree_versions(doc, game_data).is_older());
    assert!(state.export_build_xml()?.contains("treeVersion=\"3_6\""));
    Ok(())
}

#[test]
fn the_version_list_has_every_tree_in_upstream_order() -> TestResult {
    let game_data = poe1_data()?;
    let (state, _) = imported(game_data, "3_30_ruthless")?;
    let doc = state.active_build().ok_or("no build")?;
    let versions = tree_versions(doc, game_data);
    let labels: Vec<&str> = versions
        .options
        .iter()
        .map(|option| option.label.as_str())
        .collect();
    assert_eq!(labels.len(), 43);
    assert_eq!(labels.first(), Some(&"2.6"));
    assert_eq!(
        labels.get(23..27),
        Some(
            &[
                "3.25 (ruthless)",
                "3.25 (ruthless alternate)",
                "3.25 (alternate)",
                "3.25"
            ][..]
        )
    );
    assert_eq!(labels.last(), Some(&"3.30"));
    // A variant of the target tree is not older (upstream `TreeTab:SetActiveSpec`).
    assert!(!versions.is_older());
    Ok(())
}

/// Upstream `buildMode:Init` asks before it opens a build made before 3.0, and its conversion
/// changes only `targetVersion`: the spec stays on its 2.6 tree.
#[test]
fn a_build_made_before_3_0_opens_on_its_tree_after_the_conversion() -> TestResult {
    let game_data = poe1_data()?;
    let (xml, next) = marauder_build(game_data, "2_6")?;
    let xml = xml.replace("targetVersion=\"3_0\"", "targetVersion=\"2_6\"");
    let mut state = BuildState::new();
    state.load_game_data(game_data.clone());
    let asked = state.import_build_to(&xml, ImportTarget::New, None, OldVersion::Ask);
    assert!(matches!(
        asked,
        Err(BuildError::OldGameVersion { ref convert_to }) if convert_to.as_str() == "3.30"
    ));
    assert!(state.active_build().is_none());

    state.import_build_to(&xml, ImportTarget::New, None, OldVersion::Convert)?;
    let converted = state.active_build().ok_or("no build")?.clone();
    assert_eq!(converted.meta.target_version.as_deref(), Some("3_0"));
    let spec = active_spec(&converted).ok_or("no spec")?;
    assert_eq!(spec.tree_version.as_deref(), Some("2_6"));
    assert!(spec.nodes.contains(&next));

    let (unconverted, _) = imported(game_data, "2_6")?;
    let mut unconverted = unconverted.active_build().ok_or("no build")?.clone();
    unconverted.meta.target_version = Some("3_0".to_owned());
    assert_eq!(
        converted, unconverted,
        "the conversion changes only the game version"
    );
    Ok(())
}
