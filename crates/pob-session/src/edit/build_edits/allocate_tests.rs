//! Tests of the `allocate_nodes` edit: a path to each node, as a click in the Tree tab.
//!
//! The test tree links Start (1) to Brute (2, +10 to Strength) to Proxy (3). The Small Jewel
//! Socket (5) has no links.

use pob_core::Game;
use serde_json::json;

use super::{BuildEdit, NodeRef};
use crate::tests::{test_data_internal, test_state};
use crate::{BuildSession, SessionError};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A session whose build has only the class start allocated. Proxy and the socket of the test
/// tree get a place on the orbit of its group, as the tree shows only placed nodes.
fn start_only() -> Result<BuildSession, Box<dyn std::error::Error>> {
    let session = test_state();
    session.import_build(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree></PathOfBuilding>"#,
    )?;
    let mut data = test_data_internal(Game::Poe1)?;
    let mut tree = serde_json::to_value(&data.tree)?;
    for (node, slot) in [(3, 3), (5, 5)] {
        let found = tree["nodes"]
            .as_array_mut()
            .and_then(|nodes| nodes.iter_mut().find(|found| found["id"] == node))
            .ok_or("no test node")?;
        found["group_id"] = json!(7);
        found["orbit"] = json!(1);
        found["orbit_index"] = json!(slot);
    }
    if let Some(nodes) = tree["groups"][0]["nodes"].as_array_mut() {
        nodes.extend([json!(3), json!(5)]);
    }
    data.tree = serde_json::from_value(tree)?;
    data.trees = [(data.tree.tree_version.clone(), data.tree.clone())]
        .into_iter()
        .collect();
    session.lock()?.load_game_data(data);
    Ok(session)
}

fn allocated(session: &BuildSession) -> Result<Vec<u32>, SessionError> {
    let view = session
        .build_view()?
        .ok_or(pob_build::BuildError::NoActiveBuild)?;
    Ok(view.allocated_nodes)
}

fn allocate(node: NodeRef) -> BuildEdit {
    BuildEdit::AllocateNodes { nodes: vec![node] }
}

#[test]
fn a_far_node_allocates_with_its_path() -> TestResult {
    let session = start_only()?;
    let expected = session.revision()?;
    session.apply_edits(&[allocate(NodeRef::Name("Proxy".to_owned()))], expected)?;
    assert_eq!(allocated(&session)?, vec![1, 2, 3]);

    // An allocated node stays, and the edit allocates nothing more.
    let expected = session.revision()?;
    session.apply_edits(&[allocate(NodeRef::Id(2))], expected)?;
    assert_eq!(allocated(&session)?, vec![1, 2, 3]);
    Ok(())
}

#[test]
fn a_node_that_no_path_reaches_fails() -> TestResult {
    let session = start_only()?;
    let expected = session.revision()?;
    let result = session.apply_edits(
        &[
            allocate(NodeRef::Id(2)),
            allocate(NodeRef::Name("Small Jewel Socket".to_owned())),
        ],
        expected,
    );
    let message = result.err().map(|error| error.to_string());
    assert!(
        message
            .as_deref()
            .is_some_and(|message| message.contains("no path reaches passive node 5")),
        "{message:?}"
    );
    assert_eq!(allocated(&session)?, vec![1]);
    assert_eq!(session.revision()?, expected);
    Ok(())
}

#[test]
fn evaluated_allocations_count_the_stats_of_the_path() -> TestResult {
    let session = start_only()?;
    let evaluated = session.evaluate_edits(&[allocate(NodeRef::Name("Proxy".to_owned()))])?;
    let strength = evaluated
        .changes
        .iter()
        .find(|change| change.stat == "Str")
        .ok_or_else(|| format!("no Strength change in {:?}", evaluated.changes))?;
    assert!((strength.delta - 10.0).abs() < f64::EPSILON, "{strength:?}");
    assert_eq!(allocated(&session)?, vec![1]);
    Ok(())
}
