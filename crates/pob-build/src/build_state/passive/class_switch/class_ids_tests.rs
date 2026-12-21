//! `PoE` 2 builds whose `classId` has the numbering of an older tree.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::tree_url::decode_tree_url;
use serde_json::json;

use super::super::tests::{TestResult, test_class, test_data, test_node};
use super::{ClassChange, ClassPick};
use crate::evaluate::active_spec;
use crate::{BuildState, SetKind};

/// Sorceress start 1 - 2 - 3 - 4 - Monk start 20. Warrior start 10 - 11. In these class IDs,
/// 6 is the Warrior and 7 is the Sorceress.
fn sorceress_state(
    version: &str,
    class_ids: &str,
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        version,
        &[
            test_class(6, "Warrior", 10, &[]),
            test_class(7, "Sorceress", 1, &[]),
            test_class(10, "Monk", 20, &[]),
        ],
        &json!([]),
        &[
            test_node(1, "Sorceress Start", "class_start", &[2], &[]),
            test_node(2, "A", "normal", &[1, 3], &[]),
            test_node(3, "B", "normal", &[2, 4], &[]),
            test_node(4, "C", "normal", &[3, 20], &[]),
            test_node(10, "Warrior Start", "class_start", &[11], &[]),
            test_node(11, "D", "normal", &[10], &[]),
            test_node(20, "Monk Start", "class_start", &[4], &[]),
        ],
    )?);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"50\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"{version}\" {class_ids} nodes=\"1,2,3\"/>\
         <Spec treeVersion=\"{version}\" {class_ids} nodes=\"1\"/></Tree></PathOfBuilding2>"
    ))?;
    Ok(state)
}

/// The two file formats: with `classInternalId`, and an old one without it.
const FORMATS: [(&str, &str); 2] = [
    ("0_4", "classId=\"6\" classInternalId=\"7\""),
    ("0_3", "classId=\"5\""),
];

fn spec(state: &BuildState) -> Result<&TreeSpec, &'static str> {
    active_spec(state.active_build().ok_or("no build")?).ok_or("no spec")
}

#[test]
fn only_the_class_of_the_build_is_connected() -> TestResult {
    for (version, class_ids) in FORMATS {
        let state = sorceress_state(version, class_ids)?;
        assert_eq!(state.connected_classes()?, [7], "{class_ids}");
    }
    Ok(())
}

#[test]
fn a_connected_class_change_starts_at_the_class_of_the_build() -> TestResult {
    for (version, class_ids) in FORMATS {
        let mut state = sorceress_state(version, class_ids)?;
        state.change_class(&ClassChange {
            class: ClassPick {
                class_id: 10,
                ascend_class_id: 0,
            },
            connect: true,
            node_id: None,
        })?;
        let spec = spec(&state)?;
        let mut nodes = spec.nodes.clone();
        nodes.sort_unstable();
        assert_eq!(nodes, [2, 3, 4, 20], "{class_ids}");
        assert_eq!(spec.class_id, Some(10));
        assert_eq!(spec.class_internal_id, Some(10));
    }
    Ok(())
}

#[test]
fn a_tree_spec_and_a_tree_url_keep_the_class_of_the_build() -> TestResult {
    for (version, class_ids) in FORMATS {
        let mut state = sorceress_state(version, class_ids)?;
        let url = state.export_active_tree_url()?;
        assert_eq!(decode_tree_url(Game::Poe2, &url)?.class_id, 7);
        // A save keeps the class ID of the file.
        let saved = BuildDocument::parse(&state.export_build_xml()?)?;
        let saved_url = saved.specs[0].url.as_deref().ok_or("no URL")?;
        let saved_class = decode_tree_url(Game::Poe2, saved_url)?.class_id;
        assert_eq!(Some(u32::from(saved_class)), saved.specs[0].class_id);
        assert_ne!(saved_class, 7);

        state.set_active_spec(2)?;
        let doc = state.active_build().ok_or("no build")?;
        assert_eq!(doc.meta.class_name.as_deref(), Some("Sorceress"));

        state.create_set(SetKind::TreeSpec, None, true)?;
        let doc = state.active_build().ok_or("no build")?;
        assert_eq!(doc.meta.class_name.as_deref(), Some("Sorceress"));
        assert_eq!(spec(&state)?.class_id, Some(7));
        assert_eq!(spec(&state)?.nodes, [1]);
    }
    Ok(())
}
