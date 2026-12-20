use pob_core::Game;
use pob_core::build_xml::AttributeOverride;
use serde_json::json;

use super::super::tests::{
    TestResult, asc_node, poe2_build, spec, test_class, test_data, test_node,
};
use super::PassiveAttribute;
use crate::{BuildError, BuildState, NodePowerRequest, PowerMetric};

const NO_CHOICES: [AttributeOverride; 0] = [];
const ANY: &[&str] = &["+5 to any Attribute"];

/// `PoE` 2 tree: 1 (start) - 2 (attribute) - 3 (attribute) - 4 (notable) - 5 (attribute), and
/// the Pathfinder start 40 - 46454 (Traveller's Wisdom). Deadeye starts at 41.
fn state(nodes: &str, overrides: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    state_of(&poe2_build("Sorceress", nodes, overrides))
}

fn state_of(xml: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[
            test_class(1, "Sorceress", 1, &["Pathfinder", "Deadeye"]),
            test_class(2, "Witch", 9, &[]),
        ],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2], &[]),
            asc_node(40, "Pathfinder", "ascendancy_start", "Pathfinder", &[46454]),
            asc_node(46454, "Traveller's Wisdom", "notable", "Pathfinder", &[]),
            asc_node(41, "Deadeye", "ascendancy_start", "Deadeye", &[]),
            test_node(2, "Attribute", "normal", &[3], ANY),
            test_node(3, "Attribute", "normal", &[4], ANY),
            test_node(4, "Notable", "notable", &[5], &["+10 to maximum Life"]),
            test_node(5, "Attribute", "normal", &[], ANY),
            test_node(9, "Other Start", "class_start", &[], &[]),
        ],
    )?);
    state.import_build(xml)?;
    Ok(state)
}

/// The strength, dexterity, and intelligence node lists of the active spec.
fn chosen(state: &BuildState) -> Result<[Vec<u32>; 3], &'static str> {
    let AttributeOverride {
        str_nodes,
        dex_nodes,
        int_nodes,
        ..
    } = spec(state)?
        .attribute_overrides
        .first()
        .cloned()
        .unwrap_or_default();
    Ok([str_nodes, dex_nodes, int_nodes])
}

fn stat(state: &BuildState, name: &str) -> Result<f64, Box<dyn std::error::Error>> {
    Ok(state
        .evaluate_active_build()?
        .and_then(|output| output.stat(name))
        .ok_or("no stat")?)
}

#[test]
fn allocated_attribute_nodes_give_strength_until_the_user_chooses() -> TestResult {
    let mut state = state("1", "")?;
    let base = stat(&state, "Str")?;
    state.allocate_passive_nodes(&[2, 3, 4], 0)?;
    assert_eq!(chosen(&state)?, [vec![2, 3], vec![], vec![]]);
    assert_eq!(stat(&state, "Str")?, base + 10.0);

    state.set_path_attribute(PassiveAttribute::Dexterity);
    state.toggle_passive_node(5, 0)?;
    assert_eq!(chosen(&state)?, [vec![2, 3], vec![5], vec![]]);
    Ok(())
}

#[test]
fn switching_the_attribute_of_a_node_is_one_undoable_edit() -> TestResult {
    let mut state = state("1,2", "")?;
    let base = stat(&state, "Int")?;
    assert_eq!(chosen(&state)?, [vec![0_u32; 0], vec![], vec![]]);

    state.set_node_attribute(2, PassiveAttribute::Intelligence)?;
    assert_eq!(chosen(&state)?, [vec![], vec![], vec![2]]);
    assert_eq!(stat(&state, "Int")?, base + 5.0);
    assert_eq!(state.path_attribute(), PassiveAttribute::Intelligence);

    state.set_node_attribute(2, PassiveAttribute::Dexterity)?;
    assert_eq!(chosen(&state)?, [vec![], vec![2], vec![]]);
    state.undo()?;
    assert_eq!(chosen(&state)?, [vec![], vec![], vec![2]]);
    state.redo()?;
    assert_eq!(chosen(&state)?, [vec![], vec![2], vec![]]);
    Ok(())
}

#[test]
fn only_an_allocated_attribute_node_can_switch() -> TestResult {
    let mut state = state("1,2", "")?;
    for node in [3, 4, 99] {
        assert!(matches!(
            state.set_node_attribute(node, PassiveAttribute::Dexterity),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert_eq!(state.path_attribute(), PassiveAttribute::Strength);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn unallocated_nodes_lose_their_attribute() -> TestResult {
    let overrides = r#"<AttributeOverride strNodes="2" dexNodes="3" intNodes="5"/>"#;
    let mut unlinked = state("1,2,3,4,5", overrides)?;
    unlinked.toggle_passive_node(3, 0)?;
    assert_eq!(chosen(&unlinked)?, [vec![2], vec![], vec![]]);
    unlinked.toggle_passive_node(2, 0)?;
    assert_eq!(spec(&unlinked)?.attribute_overrides, NO_CHOICES);

    let mut other_class = state("1,2,3,4,5", overrides)?;
    other_class.set_build_header(Some(20), "Witch", None, None)?;
    assert_eq!(spec(&other_class)?.attribute_overrides, NO_CHOICES);
    Ok(())
}

#[test]
fn saved_attribute_choices_are_one_sorted_element() -> TestResult {
    let mut state = state("1", "")?;
    state.set_path_attribute(PassiveAttribute::Intelligence);
    state.allocate_passive_nodes(&[5, 4, 3, 2], 0)?;
    state.set_node_attribute(3, PassiveAttribute::Dexterity)?;
    let xml = state.export_build_xml()?;
    assert!(
        xml.contains(r#"<AttributeOverride strNodes="" dexNodes="3" intNodes="2,5"/>"#),
        "{xml}"
    );
    let saved = spec(&state)?.clone();
    state.import_build(&xml)?;
    assert_eq!(spec(&state)?.attribute_overrides, saved.attribute_overrides);
    assert_eq!(state.path_attribute(), PassiveAttribute::Strength);
    Ok(())
}

#[test]
fn previews_and_node_power_use_the_path_attribute() -> TestResult {
    let mut state = state("1", "")?;
    let changes = |state: &BuildState| -> Result<Vec<String>, BuildError> {
        Ok(state
            .preview_nodes_allocation(&[2, 3], 0)?
            .deltas
            .into_iter()
            .map(|delta| delta.stat)
            .filter(|stat| ["Str", "Dex", "Int"].contains(&stat.as_str()))
            .collect())
    };
    assert_eq!(changes(&state)?, ["Str"]);
    // Strength gives life, so the path to the notable is worth more with it.
    let request = NodePowerRequest {
        metric: PowerMetric::Stat("Life".to_owned()),
        max_depth: None,
        weapon_set: 0,
    };
    let notable = |state: &mut BuildState| -> Result<f64, BuildError> {
        let result = state.compute_node_power(&request)?;
        let entry = result.entries.iter().find(|entry| entry.node_id == 4);
        Ok(entry.map_or(f64::NAN, |entry| entry.per_point))
    };
    let strength = notable(&mut state)?;
    state.set_path_attribute(PassiveAttribute::Dexterity);
    assert_eq!(changes(&state)?, ["Dex"]);
    assert!(strength > notable(&mut state)?);
    Ok(())
}

#[test]
fn traveler_s_wisdom_unlocks_the_other_attribute_options() -> TestResult {
    let mut state = state("1,2,3,40,46454", "")?;
    state.set_node_attribute(2, PassiveAttribute::Damage)?;
    state.set_node_attribute(3, PassiveAttribute::CostEfficiency)?;
    assert_eq!(
        PassiveAttribute::chosen(spec(&state)?, 2),
        Some(PassiveAttribute::Damage)
    );
    let xml = state.export_build_xml()?;
    for element in [
        r#"<other id="2" dn="Damage"/>"#,
        r#"<other id="3" dn="Cost Efficiency"/>"#,
    ] {
        assert!(xml.contains(element), "{xml}");
    }
    // Upstream drops the options that the allocated nodes no longer unlock.
    state.toggle_passive_node(46454, 0)?;
    assert_eq!(spec(&state)?.attribute_overrides, NO_CHOICES);
    assert!(matches!(
        state.set_node_attribute(2, PassiveAttribute::Defenses),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn a_locked_path_attribute_leaves_new_nodes_without_a_choice() -> TestResult {
    let mut state = state("1", "")?;
    state.set_path_attribute(PassiveAttribute::Damage);
    state.allocate_passive_nodes(&[2], 0)?;
    assert_eq!(spec(&state)?.attribute_overrides, NO_CHOICES);
    state.allocate_passive_nodes(&[46454], 0)?;
    state.allocate_passive_nodes(&[3], 0)?;
    assert_eq!(
        PassiveAttribute::chosen(spec(&state)?, 3),
        Some(PassiveAttribute::Damage)
    );
    Ok(())
}

#[test]
fn a_load_drops_the_attribute_options_that_the_nodes_do_not_unlock() -> TestResult {
    let overrides = r#"<AttributeOverride strNodes="3" dexNodes="" intNodes="">
        <other id="2" dn="Defences"/></AttributeOverride>"#;
    assert_eq!(
        chosen(&state("1,2,3", overrides)?)?,
        [vec![3], vec![], vec![]]
    );
    assert_eq!(
        spec(&state("1,2,3", overrides)?)?.attribute_overrides[0].others,
        []
    );
    let unlocked = state("1,2,3,40,46454", overrides)?;
    assert_eq!(
        PassiveAttribute::chosen(spec(&unlocked)?, 2),
        Some(PassiveAttribute::Defenses)
    );
    Ok(())
}

#[test]
fn an_ascendancy_change_without_traveler_s_wisdom_drops_its_options() -> TestResult {
    let pathfinder = |ascendancy: &str| -> Result<BuildState, Box<dyn std::error::Error>> {
        let mut state = state_of(
            "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\" \
             ascendClassName=\"Pathfinder\"/><Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" \
             ascendClassId=\"1\" nodes=\"1,2,3,40,46454\"><Overrides>\
             <AttributeOverride strNodes=\"\" dexNodes=\"3\" intNodes=\"\">\
             <other id=\"2\" dn=\"Damage\"/></AttributeOverride></Overrides></Spec></Tree>\
             </PathOfBuilding2>",
        )?;
        let ascendancy = Some(ascendancy).filter(|name| !name.is_empty());
        state.set_build_header(Some(20), "Sorceress", ascendancy, None)?;
        Ok(state)
    };
    for ascendancy in ["Deadeye", ""] {
        let state = pathfinder(ascendancy)?;
        assert!(!spec(&state)?.nodes.contains(&46454));
        assert_eq!(chosen(&state)?, [vec![], vec![3], vec![]]);
        assert_eq!(spec(&state)?.attribute_overrides[0].others, []);
    }
    Ok(())
}
