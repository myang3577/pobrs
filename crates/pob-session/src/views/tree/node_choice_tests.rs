use pob_build::{GameData, PassiveAttribute, find_class};
use pob_core::Game;
use serde_json::json;

use super::nodes::NodeChoice;
use super::{TreeNodeViews, tree_node_views};
use crate::BuildSession;
use crate::edit::tree_choices::TreeChoice;
use crate::tests::{select_class, test_data_internal, test_state};
use crate::views::override_views::NodeOverrideView;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A session with `game_data` loaded and the build of `xml` open.
fn loaded(game_data: GameData, xml: &str) -> Result<BuildSession, Box<dyn std::error::Error>> {
    let state = test_state();
    state.import_build(xml)?;
    state.lock()?.load_game_data(game_data);
    Ok(state)
}

/// The views of every node of the tree of `game`.
fn node_views(
    state: &BuildSession,
    game: Game,
) -> Result<TreeNodeViews, Box<dyn std::error::Error>> {
    let views = state.with_game_tree(game, |game_data, tree| {
        let shown = tree.nodes.iter().map(|node| (node.id, (0.0, 0.0)));
        tree_node_views(tree, game_data, shown)
    })?;
    Ok(views.ok_or("no tree")?)
}

/// Makes `tree` the tree of `game_data`.
fn set_tree(game_data: &mut GameData, tree: serde_json::Value) -> Result<(), serde_json::Error> {
    game_data.tree = serde_json::from_value(tree)?;
    game_data
        .trees
        .insert(game_data.tree.tree_version.clone(), game_data.tree.clone());
    Ok(())
}

/// The `PoE` 2 test data with node 2 as an attribute node.
fn attribute_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let mut game_data = test_data_internal(Game::Poe2)?;
    let mut tree = serde_json::to_value(&game_data.tree)?;
    let nodes = tree["nodes"].as_array_mut().ok_or("tree has no nodes")?;
    let node = nodes
        .iter_mut()
        .find(|node| node["id"] == 2)
        .ok_or("no node 2")?;
    node["name"] = json!("Attribute");
    node["stats"] = json!(["+5 to any Attribute"]);
    tree["attribute_options"] = pob_fixtures::poe2_attribute_options();
    set_tree(&mut game_data, tree)?;
    Ok(game_data)
}

#[test]
fn the_view_shows_the_chosen_attribute_of_a_node() -> TestResult {
    let state = loaded(
        attribute_data()?,
        "<PathOfBuilding2><Build level=\"5\" className=\"Warrior\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let graph = node_views(&state, Game::Poe2)?;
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
            runegraft: false,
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
    let mut game_data = test_data_internal(Game::Poe1)?;
    let mut tree = serde_json::to_value(&game_data.tree)?;
    for node in tree["nodes"].as_array_mut().ok_or("tree has no nodes")? {
        if node["id"] == 2 {
            node["name"] = json!("Strength");
            node["kind"] = json!("normal");
        }
    }
    set_tree(&mut game_data, tree)?;
    game_data.data.tattoos = serde_json::from_value(json!([{
        "name": "Tattoo", "icon": "icon.png", "active_effect_image": "bg.png",
        "stats": ["+20 to maximum Life"], "target_type": "Small Strength", "target_value": "",
        "min_connected": 0, "legacy": true, "override_type": "UnknownTattoo"
    }]))?;
    let state = loaded(
        game_data,
        "<PathOfBuilding><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1,2\"/></Tree></PathOfBuilding>",
    )?;
    let graph = node_views(&state, Game::Poe1)?;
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
            runegraft: false,
        }]
    );
    let cleared = state.make_tree_choice(&TreeChoice::RemoveAllTattoos)?;
    assert_eq!(cleared.node_overrides, []);
    Ok(())
}

#[test]
fn the_view_shows_the_classes_and_selects_the_bloodline() -> TestResult {
    let mut game_data = test_data_internal(Game::Poe1)?;
    let mut tree = serde_json::to_value(&game_data.tree)?;
    tree["alternate_ascendancies"] = json!([
        {"id": 5, "upstream_id": "Oshabi", "name": "Oshabi Bloodline", "start_node": 3},
        {"id": 1, "upstream_id": "Warden", "name": "Warden of the Maji", "start_node": null}
    ]);
    set_tree(&mut game_data, tree)?;
    let state = loaded(
        game_data,
        "<PathOfBuilding><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    let graph = node_views(&state, Game::Poe1)?;
    let starts: Vec<_> = graph
        .nodes
        .iter()
        .filter_map(|node| match &node.choice {
            Some(NodeChoice::Class {
                class_id,
                class_name,
            }) => Some((node.id, *class_id, class_name.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(starts, [(1, 1, "Marauder")]);
    let view = state.make_tree_choice(&TreeChoice::SecondaryAscendancy {
        id: 5,
        node_id: None,
    })?;
    assert_eq!(view.secondary_ascendancy, 5);
    assert_eq!(view.allocated_nodes, [1, 3]);
    assert_eq!(view.session.connected_classes, [1]);
    let berserker = find_class(&view.classes, "Marauder", Some("Berserker"))?;
    let view = select_class(&state, berserker)?;
    assert_eq!(view.ascend_class_name.as_deref(), Some("Berserker"));
    assert!(!view.level_auto);
    Ok(())
}

#[test]
fn the_view_offers_the_variants_and_shows_the_chosen_one() -> TestResult {
    let mut game_data = attribute_data()?;
    let mut tree = serde_json::to_value(&game_data.tree)?;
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
    set_tree(&mut game_data, tree)?;
    let state = loaded(
        game_data,
        "<PathOfBuilding2><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let graph = node_views(&state, Game::Poe2)?;
    let node = |id: u32| graph.nodes.iter().find(|node| node.id == id);
    assert_eq!(
        node(2).and_then(|node| node.choice.as_ref()),
        Some(&NodeChoice::Variant {
            variants: vec![
                crate::views::tree::nodes::NodeVariantView {
                    effect_id: 21,
                    name: "Redblade".to_owned(),
                    stats: vec!["+20 to Strength".to_owned()],
                    reminder_text: Vec::new(),
                    unsupported_lines: Vec::new(),
                },
                crate::views::tree::nodes::NodeVariantView {
                    effect_id: 22,
                    name: "Brinerot".to_owned(),
                    stats: vec!["+20 to Dexterity".to_owned()],
                    reminder_text: Vec::new(),
                    unsupported_lines: Vec::new(),
                },
            ],
        })
    );
    assert_eq!(
        node(3).and_then(|node| node.variant_requirement.as_ref()),
        Some(&pob_data_gen::tree::VariantRequirement {
            node_id: 2,
            effect_id: Some(22),
        })
    );
    assert_eq!(
        graph.attribute_options[3],
        crate::views::tree::nodes::AttributeOptionView {
            attribute: PassiveAttribute::Damage,
            stats: vec!["5% increased Damage".to_owned()],
            unlocked_by: vec![46454],
        }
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
