use pob_core::Game;
use serde_json::{Value, json};

use super::super::tests::{
    TestResult, asc_node, poe2_build, spec, test_class, test_data, test_node,
};
use super::variants::chosen_variant;
use crate::{BuildError, BuildState, ClassChange, ClassPick};

/// A node of variant node 10 that needs the variant `effect`, or a preview without one.
fn needs(id: u32, effect: Option<u32>, out: &[u32]) -> Value {
    let mut node = test_node(id, "Warband", "notable", out, &["+10 to maximum Life"]);
    node["variant_requirement"] = json!({"node_id": 10, "effect_id": effect});
    node
}

/// `PoE` 2 tree as Lessons in War: 1 (start) - 10 (variants 101 and 102). 10 - 11 (needs 101),
/// 10 - 12 (needs 102) - 13 (needs 102), and 10 - 14 (preview).
fn state(nodes: &str, overrides: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut variant_node = test_node(10, "Lessons in War", "notable", &[11, 12, 14], &[]);
    variant_node["variants"] = json!([
        {"effect_id": 101, "name": "Redblade", "stats": ["+20 to Strength"]},
        {"effect_id": 102, "name": "Brinerot", "stats": ["+20 to Dexterity"]}
    ]);
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[test_class(1, "Duelist", 1, &[])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[10], &[]),
            variant_node,
            needs(11, Some(101), &[]),
            needs(12, Some(102), &[13]),
            needs(13, Some(102), &[]),
            needs(14, None, &[]),
        ],
    )?);
    state.import_build(&poe2_build("Duelist", nodes, overrides))?;
    Ok(state)
}

fn nodes(state: &BuildState) -> Result<Vec<u32>, &'static str> {
    let mut nodes = spec(state)?.nodes.clone();
    nodes.sort_unstable();
    Ok(nodes)
}

fn variant(state: &BuildState) -> Result<Option<u32>, &'static str> {
    Ok(chosen_variant(spec(state)?, 10))
}

const BRINEROT: &str = r#"<VariantOverride nodeId="10" effectId="102"/>"#;

#[test]
fn choosing_a_variant_allocates_the_node_in_one_edit() -> TestResult {
    let mut state = state("1", "")?;
    state.set_node_variant(10, 102, &[10], 0)?;
    assert_eq!(nodes(&state)?, [1, 10]);
    assert_eq!(variant(&state)?, Some(102));
    let xml = state.export_build_xml()?;
    assert!(xml.contains(BRINEROT), "{xml}");
    state.undo()?;
    assert_eq!((nodes(&state)?, variant(&state)?), (vec![1], None));
    assert!(matches!(
        state.set_node_variant(10, 103, &[10], 0),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn an_allocation_without_a_choice_takes_the_first_variant() -> TestResult {
    let mut state = state("1", "")?;
    state.allocate_passive_nodes(&[10], 0)?;
    assert_eq!(variant(&state)?, Some(101));
    state.allocate_passive_nodes(&[11], 0)?;
    assert_eq!(nodes(&state)?, [1, 10, 11]);
    Ok(())
}

#[test]
fn another_variant_unallocates_the_nodes_of_the_previous_one() -> TestResult {
    let mut switched = state("1,10,12,13", BRINEROT)?;
    assert_eq!(nodes(&switched)?, [1, 10, 12, 13]);
    switched.set_node_variant(10, 101, &[], 0)?;
    assert_eq!(
        (nodes(&switched)?, variant(&switched)?),
        (vec![1, 10], Some(101))
    );

    let mut unallocated = state("1,10,12,13", BRINEROT)?;
    unallocated.toggle_passive_node(10, 0)?;
    assert_eq!(
        (nodes(&unallocated)?, variant(&unallocated)?),
        (vec![1], None)
    );
    Ok(())
}

#[test]
fn a_load_restores_the_variant_that_the_allocated_nodes_need() -> TestResult {
    // Older builds and passive links have only the node IDs.
    let restored = state("1,10,12,13", "")?;
    assert_eq!(variant(&restored)?, Some(102));
    assert_eq!(nodes(&restored)?, [1, 10, 12, 13]);
    // Nodes that need different variants choose none, and the load unallocates them.
    let mixed = state("1,10,11,12", "")?;
    assert_eq!((nodes(&mixed)?, variant(&mixed)?), (vec![1, 10], None));
    // A load ignores a variant that the node does not offer, and never keeps a preview.
    let unknown = r#"<VariantOverride nodeId="10" effectId="999"/>"#;
    let invalid = state("1,10,14", unknown)?;
    assert_eq!((nodes(&invalid)?, variant(&invalid)?), (vec![1, 10], None));
    Ok(())
}

#[test]
fn a_reset_clears_the_variants() -> TestResult {
    let mut state = state("1,10,12", BRINEROT)?;
    state.reset_tree()?;
    assert_eq!((nodes(&state)?, variant(&state)?), (vec![1], None));
    Ok(())
}

#[test]
fn a_click_never_allocates_a_preview_or_a_node_of_another_variant() -> TestResult {
    let mut unchosen = state("1", "")?;
    for nodes in [&[14][..], &[10, 14], &[10, 11]] {
        let result = unchosen.allocate_passive_nodes(nodes, 0);
        assert!(
            matches!(result, Err(BuildError::InvalidInput(_))),
            "{nodes:?}"
        );
    }
    assert!(matches!(
        unchosen.toggle_passive_node(14, 0),
        Err(BuildError::InvalidInput(_))
    ));

    let mut chosen = state("1,10", BRINEROT)?;
    for node in [11, 14] {
        assert!(matches!(
            chosen.toggle_passive_node(node, 0),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert!(!chosen.can_undo());
    chosen.toggle_passive_node(12, 0)?;
    assert_eq!(nodes(&chosen)?, [1, 10, 12]);
    Ok(())
}

#[test]
fn a_click_on_a_node_of_another_ascendancy_allocates_no_preview() -> TestResult {
    // The Master at Arms start 20 - 10 (variant 101), 10 - 11 (needs 101), and 10 - 14 (preview).
    let mut variant_node = asc_node(
        10,
        "Lessons in War",
        "notable",
        "Master at Arms",
        &[20, 11, 14],
    );
    variant_node["variants"] = json!([{"effect_id": 101, "name": "Redblade", "stats": []}]);
    let ascendancy_node = |mut node: Value| {
        node["ascendancy_name"] = json!("Master at Arms");
        node
    };
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[test_class(1, "Duelist", 1, &["Master at Arms"])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[], &[]),
            asc_node(
                20,
                "Master at Arms",
                "ascendancy_start",
                "Master at Arms",
                &[10],
            ),
            variant_node,
            ascendancy_node(needs(11, Some(101), &[10])),
            ascendancy_node(needs(14, None, &[10])),
        ],
    )?);
    state.import_build(&poe2_build("Duelist", "1", ""))?;
    let click = |node_id| ClassChange {
        class: ClassPick {
            class_id: 1,
            ascend_class_id: 1,
        },
        connect: false,
        node_id: Some(node_id),
    };
    // Node 11 shows only after node 10 has its variant.
    for node in [14, 11] {
        let result = state.change_class(&click(node));
        assert!(
            matches!(&result, Err(BuildError::InvalidInput(message)) if message.contains("variant")),
            "{result:?}"
        );
    }
    assert_eq!(nodes(&state)?, [1]);
    state.change_class(&click(10))?;
    assert_eq!(
        (nodes(&state)?, variant(&state)?),
        (vec![1, 10, 20], Some(101))
    );
    state.toggle_passive_node(11, 0)?;
    assert_eq!(nodes(&state)?, [1, 10, 11, 20]);
    Ok(())
}
