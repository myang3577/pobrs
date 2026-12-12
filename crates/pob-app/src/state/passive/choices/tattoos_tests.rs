use pob_core::Game;
use pob_core::build_xml::NodeOverride;
use serde_json::{Value, json};

use super::super::tests::{TestResult, test_bundle_with_masteries, test_class, test_node};
use super::node_tattoos;
use crate::evaluate::active_spec;
use crate::{AppError, AppState, GameBundle};

fn tattoo(name: &str, target: &str, value: &str, min_connected: u32, stat: &str) -> Value {
    json!({
        "name": name, "icon": format!("{name}.png"), "active_effect_image": "bg.png",
        "stats": [stat], "target_type": target, "target_value": value,
        "min_connected": min_connected, "legacy": false, "override_type": "UnknownTattoo"
    })
}

/// `PoE` 1 tree: the start 1 links to each other node. Node 2 has three more links.
fn bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut mastery = test_node(6, "Life Mastery", "mastery", &[], &[]);
    mastery["mastery_effect_ids"] = json!([101]);
    let mut bundle = test_bundle_with_masteries(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2, 3, 4, 5, 6, 7, 8], &[]),
            test_node(2, "Strength", "normal", &[3, 4, 5], &["+10 to Strength"]),
            test_node(3, "Beef", "notable", &[], &["+30 to Strength"]),
            test_node(4, "Iron Reflexes", "keystone", &[], &[]),
            test_node(5, "Dexterity", "normal", &[], &["+10 to Dexterity"]),
            mastery,
            test_node(7, "Life", "normal", &[], &["+10 to maximum Life"]),
            test_node(8, "Empty Mastery", "mastery", &[], &[]),
        ],
        &json!({"101": ["+50 to maximum Life"]}),
    )?;
    bundle.data.tattoos = serde_json::from_value(json!([
        tattoo("Str", "Small Strength", "", 0, "+20 to maximum Life"),
        tattoo("Any", "Small Attribute", "", 0, "+4 to all Attributes"),
        tattoo("Linked", "Small Strength", "", 3, "+1 to Strength"),
        tattoo(
            "Notable",
            "Notable",
            "+30 to Strength",
            0,
            "+40 to maximum Life"
        ),
        tattoo("Key", "Keystone", "", 0, "Limited to 1 Keystone Tattoo"),
        tattoo("Graft", "Mastery", "", 0, "+60 to maximum Life"),
    ]))?;
    Ok(bundle)
}

fn state() -> Result<AppState, Box<dyn std::error::Error>> {
    let mut state = AppState::new();
    state.load_bundle(bundle()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1,2,6\" masteryEffects=\"{6,101}\"/></Tree></PathOfBuilding>",
    )?;
    Ok(state)
}

fn overrides(state: &AppState) -> Result<&[NodeOverride], &'static str> {
    let spec = active_spec(state.active_build().ok_or("no build")?).ok_or("no spec")?;
    Ok(&spec.overrides)
}

fn life(state: &AppState) -> Result<f64, Box<dyn std::error::Error>> {
    Ok(state
        .evaluate_active_build()?
        .and_then(|output| output.stat("Life"))
        .ok_or("no Life")?)
}

#[test]
fn a_node_accepts_the_tattoos_of_its_kind() -> TestResult {
    let bundle = bundle()?;
    let accepted = |id: u32| -> Result<Vec<&str>, &'static str> {
        let node = bundle.tree.node(id).ok_or("no node")?;
        Ok(node_tattoos(&bundle.data.tattoos, &bundle.tree, node)
            .into_iter()
            .map(|tattoo| tattoo.name.as_str())
            .collect())
    };
    assert_eq!(accepted(2)?, ["Str", "Any", "Linked"]);
    assert_eq!(accepted(3)?, ["Notable"]);
    assert_eq!(accepted(4)?, ["Key"]);
    assert_eq!(accepted(5)?, ["Any"]);
    assert_eq!(accepted(6)?, ["Graft"]);
    for other in [1, 7, 8] {
        assert_eq!(accepted(other)?, [""; 0], "node {other}");
    }
    Ok(())
}

#[test]
fn a_tattoo_replaces_the_stats_of_a_node_and_undoes() -> TestResult {
    let mut state = state()?;
    let before = life(&state)?;
    let preview = state.preview_node_tattoo(2, "Str")?;
    assert!(preview.allocated);
    let gain = preview
        .deltas
        .iter()
        .find(|delta| delta.stat == "Life")
        .ok_or("no Life delta")?
        .delta;
    // The tattoo gives 20 life and takes 10 strength, which is 5 life.
    assert_eq!(gain, 15.0);
    assert_eq!(overrides(&state)?, []);

    state.set_node_tattoo(2, Some("Str"))?;
    assert_eq!(life(&state)?, before + gain);
    state.set_node_tattoo(2, Some("Any"))?;
    let names: Vec<_> = overrides(&state)?
        .iter()
        .map(|o| o.name.as_deref())
        .collect();
    assert_eq!(names, [Some("Any")]);

    state.undo()?;
    assert_eq!(life(&state)?, before + gain);
    state.set_node_tattoo(2, None)?;
    assert_eq!(overrides(&state)?, []);
    assert_eq!(life(&state)?, before);
    Ok(())
}

#[test]
fn a_runegraft_replaces_the_effect_of_a_mastery() -> TestResult {
    let mut state = state()?;
    let before = life(&state)?;
    state.set_node_tattoo(6, Some("Graft"))?;
    assert_eq!(life(&state)?, before + 10.0);
    Ok(())
}

#[test]
fn a_node_rejects_a_tattoo_of_another_kind() -> TestResult {
    let mut state = state()?;
    for (node, name) in [(2, "Key"), (5, "Str"), (7, "Any"), (2, "Unknown")] {
        assert!(matches!(
            state.set_node_tattoo(node, Some(name)),
            Err(AppError::InvalidInput(_))
        ));
        assert!(state.preview_node_tattoo(node, name).is_err());
    }
    assert!(state.set_node_tattoo(99, Some("Any")).is_err());
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn tattoos_save_in_node_order_and_go_together() -> TestResult {
    let mut state = state()?;
    state.set_node_tattoo(5, Some("Any"))?;
    state.set_node_tattoo(2, Some("Any"))?;
    let xml = state.export_build_xml()?;
    let saved = overrides(&state)?.to_vec();
    assert_eq!(saved.iter().map(|o| o.node_id).collect::<Vec<_>>(), [2, 5]);
    state.import_build(&xml)?;
    assert_eq!(overrides(&state)?, saved);

    state.remove_all_tattoos()?;
    assert_eq!(overrides(&state)?, []);
    state.undo()?;
    assert_eq!(overrides(&state)?, saved);
    Ok(())
}
