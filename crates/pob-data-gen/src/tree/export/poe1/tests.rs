use std::path::Path;

use super::{ascendancies::Fixes, convert, source::SourceTree};

#[test]
fn positions_ascendancies_and_normalizes_graph() -> Result<(), String> {
    let mut source: SourceTree =
        serde_json::from_str(include_str!("fixtures/tree.json")).map_err(|err| err.to_string())?;
    let data_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data-src");
    Fixes::read(&data_src)?.apply("3_28", &mut source)?;
    let tree = convert("3_28", "test", source)?;

    assert_eq!(tree.classes[0].start_node, Some(10));
    let start = tree.node(10).ok_or("missing class start")?;
    assert_eq!(start.out_edges, [20]);
    assert_eq!(tree.node(30).and_then(|node| node.group_id), None);
    assert_eq!(tree.groups[1].orbits, [2]);
    assert_eq!((tree.groups[1].x, tree.groups[1].y), (1500.0, -9850.0));
    assert_eq!(
        tree.mastery_effect_stats(100),
        Some(&["Effect".to_owned()][..])
    );
    assert_eq!(
        tree.node(21).map(|node| node.stats.as_slice()),
        Some(&["Minion".to_owned()][..])
    );
    assert_eq!(
        tree.node(27602).map(|node| node.name.as_str()),
        Some("Nine Lives")
    );
    Ok(())
}

#[test]
fn rejects_non_root_node_without_stats() -> Result<(), String> {
    let mut fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/tree.json")).map_err(|err| err.to_string())?;
    fixture["nodes"]["21"] = serde_json::from_str(include_str!("fixtures/missing-stats.json"))
        .map_err(|err| err.to_string())?;
    let source = serde_json::from_value(fixture).map_err(|err| err.to_string())?;

    assert_eq!(
        convert("3_28", "test", source).err().as_deref(),
        Some("node 21 has no stats field")
    );
    Ok(())
}
