use pob_app::{GameBundle, PassiveAttribute};
use pob_core::Game;
use serde_json::json;

use super::TreeChoice;
use crate::build_view::override_views::NodeOverrideView;
use crate::tests::{test_bundle_internal, test_state};
use crate::tree_view::NodeChoice;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The `PoE` 2 test bundle with node 2 as an attribute node.
fn attribute_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = test_bundle_internal(Game::Poe2)?;
    let mut tree = serde_json::to_value(&bundle.tree)?;
    let nodes = tree["nodes"].as_array_mut().ok_or("tree has no nodes")?;
    let node = nodes
        .iter_mut()
        .find(|node| node["id"] == 2)
        .ok_or("no node 2")?;
    node["name"] = json!("Attribute");
    node["stats"] = json!(["+5 to any Attribute"]);
    bundle.tree = serde_json::from_value(tree)?;
    bundle
        .trees
        .insert(bundle.tree.tree_version.clone(), bundle.tree.clone());
    Ok(bundle)
}

#[test]
fn the_view_shows_the_chosen_attribute_of_a_node() -> TestResult {
    let state = test_state();
    state.lock()?.load_bundle(attribute_bundle()?);
    state.import_build(
        "<PathOfBuilding2><Build level=\"5\" className=\"Warrior\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let graph = state.tree_viewport_data(Game::Poe2)?.ok_or("no tree")?;
    let choices: Vec<u32> = graph
        .nodes
        .iter()
        .filter(|node| node.choice == Some(NodeChoice::Attribute))
        .map(|node| node.id)
        .collect();
    assert_eq!(choices, [2]);

    let picked = state.make_tree_choice(&TreeChoice::PathAttribute {
        attribute: PassiveAttribute::Intelligence,
    })?;
    assert_eq!(
        picked.session.path_attribute,
        PassiveAttribute::Intelligence
    );
    assert!(!picked.session.can_undo && !picked.session.is_dirty);

    let allocated = state.toggle_passive_node(2, 0)?;
    assert_eq!(
        allocated.node_overrides,
        [NodeOverrideView {
            node_id: 2,
            name: "Intelligence".to_owned(),
            icon: Some("Art/2DArt/SkillIcons/passives/plusintelligence.dds".to_owned()),
            active_effect_image: None,
            stats: vec!["+5 to Intelligence".to_owned()],
        }]
    );
    let switched = state.make_tree_choice(&TreeChoice::NodeAttribute {
        node_id: 2,
        attribute: PassiveAttribute::Dexterity,
    })?;
    assert_eq!(switched.node_overrides[0].name, "Dexterity");
    assert_eq!(switched.session.path_attribute, PassiveAttribute::Dexterity);

    assert_eq!(state.toggle_passive_node(2, 0)?.node_overrides, []);
    Ok(())
}
