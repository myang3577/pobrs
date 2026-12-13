use pob_app::{GameBundle, PassiveAttribute};
use pob_core::Game;
use serde_json::json;

use super::{TreeChoice, TreeChoicePreview};
use crate::build_view::override_views::NodeOverrideView;
use crate::tests::{test_bundle_internal, test_state};
use crate::tree_view::NodeChoice;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Makes `tree` the tree of `bundle`.
fn set_tree(bundle: &mut GameBundle, tree: serde_json::Value) -> Result<(), serde_json::Error> {
    bundle.tree = serde_json::from_value(tree)?;
    bundle
        .trees
        .insert(bundle.tree.tree_version.clone(), bundle.tree.clone());
    Ok(())
}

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
    tree["attribute_options"] = pob_fixtures::poe2_attribute_options();
    set_tree(&mut bundle, tree)?;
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
            variant_effect_id: None,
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

#[test]
fn the_view_shows_the_tattoo_of_a_node() -> TestResult {
    let state = test_state();
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let mut tree = serde_json::to_value(&bundle.tree)?;
    for node in tree["nodes"].as_array_mut().ok_or("tree has no nodes")? {
        if node["id"] == 2 {
            node["name"] = json!("Strength");
            node["kind"] = json!("normal");
        }
    }
    set_tree(&mut bundle, tree)?;
    bundle.data.tattoos = serde_json::from_value(json!([{
        "name": "Tattoo", "icon": "icon.png", "active_effect_image": "bg.png",
        "stats": ["+20 to maximum Life"], "target_type": "Small Strength", "target_value": "",
        "min_connected": 0, "legacy": true, "override_type": "UnknownTattoo"
    }]))?;
    state.lock()?.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1,2\"/></Tree></PathOfBuilding>",
    )?;
    let graph = state.tree_viewport_data(Game::Poe1)?.ok_or("no tree")?;
    let tattoos: Vec<_> = graph.tattoo_groups.iter().flatten().collect();
    assert_eq!(tattoos.len(), 1);
    assert_eq!(
        (tattoos[0].name.as_str(), tattoos[0].legacy),
        ("Tattoo", true)
    );
    let choices: Vec<_> = graph
        .nodes
        .iter()
        .filter(|node| node.choice == Some(NodeChoice::Tattoo { group: 0 }))
        .map(|node| node.id)
        .collect();
    assert_eq!(choices, [2]);

    let preview = state.preview_tree_choice(&TreeChoicePreview::Tattoo {
        node_id: 2,
        name: "Tattoo".to_owned(),
    })?;
    assert!(preview.deltas.iter().any(|delta| delta.stat == "Life"));
    let view = state.make_tree_choice(&TreeChoice::Tattoo {
        node_id: 2,
        name: Some("Tattoo".to_owned()),
    })?;
    assert_eq!(
        view.node_overrides,
        [NodeOverrideView {
            node_id: 2,
            name: "Tattoo".to_owned(),
            icon: Some("icon.png".to_owned()),
            active_effect_image: Some("bg.png".to_owned()),
            stats: vec!["+20 to maximum Life".to_owned()],
            variant_effect_id: None,
        }]
    );
    let cleared = state.make_tree_choice(&TreeChoice::RemoveAllTattoos)?;
    assert_eq!(cleared.node_overrides, []);
    Ok(())
}

#[test]
fn the_view_shows_the_classes_and_the_bloodline() -> TestResult {
    let state = test_state();
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let mut tree = serde_json::to_value(&bundle.tree)?;
    tree["alternate_ascendancies"] = json!([
        {"id": 5, "upstream_id": "Oshabi", "name": "Oshabi Bloodline", "start_node": 3},
        {"id": 1, "upstream_id": "Warden", "name": "Warden of the Maji", "start_node": null}
    ]);
    set_tree(&mut bundle, tree)?;
    state.lock()?.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    let graph = state.tree_viewport_data(Game::Poe1)?.ok_or("no tree")?;
    let starts: Vec<_> = graph
        .nodes
        .iter()
        .filter_map(|node| match &node.choice {
            Some(NodeChoice::Class { class_name }) => Some((node.id, class_name.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(starts, [(1, "Marauder")]);
    assert_eq!(
        serde_json::to_value(&graph.ascendancies)?,
        json!([
            {"node_name": "Juggernaut", "name": "Juggernaut", "kind": "class",
             "class_name": "Marauder"},
            {"node_name": "Berserker", "name": "Berserker", "kind": "class",
             "class_name": "Marauder"},
            {"node_name": "Oshabi", "name": "Oshabi Bloodline", "kind": "bloodline", "id": 5,
             "legacy": false},
            {"node_name": "Warden", "name": "Warden of the Maji", "kind": "bloodline", "id": 1,
             "legacy": true}
        ])
    );

    let view = state.make_tree_choice(&TreeChoice::SecondaryAscendancy {
        id: 5,
        node_id: None,
    })?;
    assert_eq!(view.secondary_ascendancy, 5);
    assert_eq!(view.allocated_nodes, [1, 3]);
    assert_eq!(view.session.connected_classes, ["Marauder"]);
    let view = state.make_tree_choice(&TreeChoice::Class {
        class_name: "Marauder".to_owned(),
        ascendancy_name: Some("Berserker".to_owned()),
        connect: false,
        node_id: None,
    })?;
    assert_eq!(view.ascend_class_name.as_deref(), Some("Berserker"));
    assert!(!view.level_auto);
    Ok(())
}

#[test]
fn a_node_note_shows_in_the_view_of_a_poe2_build() -> TestResult {
    let state = test_state();
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe2)?);
    state.import_build(
        "<PathOfBuilding2><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let view = state.make_tree_choice(&TreeChoice::NodeNote {
        node_id: 2,
        text: "Take at level 10".to_owned(),
    })?;
    assert_eq!(
        serde_json::to_value(&view.node_notes)?,
        json!({"2": "Take at level 10"})
    );
    assert!(view.session.can_undo);
    let cleared = state.make_tree_choice(&TreeChoice::NodeNote {
        node_id: 2,
        text: String::new(),
    })?;
    assert!(cleared.node_notes.is_empty());
    Ok(())
}

#[test]
fn the_view_offers_the_variants_and_shows_the_chosen_one() -> TestResult {
    let state = test_state();
    let mut bundle = attribute_bundle()?;
    let mut tree = serde_json::to_value(&bundle.tree)?;
    for node in tree["nodes"].as_array_mut().ok_or("tree has no nodes")? {
        if node["id"] == 2 {
            node["name"] = json!("Lessons in War");
            node["stats"] = json!([]);
            node["variants"] = json!([
                {"effect_id": 21, "name": "Redblade", "stats": ["+20 to Strength"]},
                {"effect_id": 22, "name": "Brinerot", "stats": ["+20 to Dexterity"]}
            ]);
        } else if node["id"] == 3 {
            node["group_id"] = json!(7);
            node["orbit"] = json!(1);
            node["orbit_index"] = json!(3);
            node["variant_requirement"] = json!({"node_id": 2, "effect_id": 22});
        }
    }
    set_tree(&mut bundle, tree)?;
    state.lock()?.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding2><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let graph = state.tree_viewport_data(Game::Poe2)?.ok_or("no tree")?;
    let json = serde_json::to_value(&graph)?;
    let nodes = json["nodes"].as_array().ok_or("no nodes")?;
    let node = |id: u32| nodes.iter().find(|node| node["id"] == id);
    assert_eq!(
        node(2).map(|node| &node["choice"]),
        Some(&json!({"kind": "variant", "variants": [
            {"effect_id": 21, "name": "Redblade", "stats": ["+20 to Strength"]},
            {"effect_id": 22, "name": "Brinerot", "stats": ["+20 to Dexterity"]}
        ]}))
    );
    assert_eq!(
        node(3).map(|node| &node["variant_requirement"]),
        Some(&json!({"node_id": 2, "effect_id": 22}))
    );
    assert_eq!(
        json["attribute_options"][3],
        json!({"attribute": "damage", "unlocked_by": [46454]})
    );

    let view = state.make_tree_choice(&TreeChoice::NodeVariant {
        node_id: 2,
        effect_id: 22,
        path: vec![2],
        weapon_set: 0,
    })?;
    assert_eq!(view.allocated_nodes, [1, 2]);
    assert_eq!(view.node_overrides[0].name, "Brinerot");
    assert_eq!(view.node_overrides[0].stats, ["+20 to Dexterity"]);
    assert_eq!(view.node_overrides[0].variant_effect_id, Some(22));
    Ok(())
}
