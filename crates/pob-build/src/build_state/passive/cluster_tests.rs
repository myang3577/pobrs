use crate::cluster_subgraphs;
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ClusterHashFormat, TreeSpec};
use pob_poe1::calc::ClusterSubgraphs;
use serde_json::{Value, json};

use super::tests::{TestResult, test_class, test_data, test_node};
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState, GameData, convert_legacy_formats, export_xml};

fn grouped_node(
    id: u32,
    name: &str,
    kind: &str,
    orbit: Option<u32>,
    out: &[u32],
    stats: &[&str],
) -> Value {
    let mut node = test_node(id, name, kind, out, stats);
    node["group_id"] = json!(7);
    node["orbit"] = json!(orbit);
    node["orbit_index"] = json!(orbit.map(|_| 0));
    node
}

/// Minimal `PoE` 1 tree with start (1) -> bridge (2) -> large socket (2491), proxy (28650) in
/// group 7, and child expansion socket (10532) whose raw base edge must be ignored.
pub(in crate::build_state) fn cluster_data() -> Result<GameData, Box<dyn std::error::Error>> {
    test_data(
        Game::Poe1,
        "3_30",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([{"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1, 2, 3], "nodes": [28650]}]),
        &[
            grouped_node(1, "Start", "class_start", Some(0), &[2], &[]),
            grouped_node(
                2,
                "Bridge",
                "normal",
                Some(1),
                &[2491],
                &["+10 to Strength"],
            ),
            grouped_node(2491, "Large Socket", "jewel_socket", Some(1), &[10532], &[]),
            grouped_node(10532, "Medium Socket", "jewel_socket", Some(2), &[], &[]),
            grouped_node(28650, "Position Proxy", "normal", None, &[], &[]),
        ],
    )
}

pub(in crate::build_state) const CLUSTER_XML: &str = "\
<PathOfBuilding><Build level=\"40\" className=\"Marauder\"/>\
<Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2,2491\">\
<Sockets><Socket nodeId=\"2491\" itemId=\"1\"/></Sockets></Spec></Tree>\
<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
Pandemonium Shine\n\
Large Cluster Jewel\n\
Implicits: 0\n\
Adds 8 Passive Skills\n\
2 Added Passive Skills are Jewel Sockets\n\
Added Small Passive Skills grant: +10 to Maximum Life\n\
</Item><ItemSet id=\"1\"/></Items></PathOfBuilding>";

/// Returns the cluster subgraphs of the active build and the cluster node linked to socket 2491.
pub(in crate::build_state) fn mounted_entrance(
    state: &BuildState,
) -> Result<(ClusterSubgraphs, u32), Box<dyn std::error::Error>> {
    let doc = state.active_build().ok_or("missing build")?;
    let tree = state.active_tree()?.ok_or("missing tree")?;
    let subgraphs = cluster_subgraphs(doc, tree, state.game_data(doc.game));
    let entrance = *subgraphs
        .links
        .get(&2491)
        .and_then(|neighbors| neighbors.iter().find(|&&id| id >= 65_536))
        .ok_or("missing cluster entrance node")?;
    Ok((subgraphs, entrance))
}

/// The cluster node linked to socket 2491 and the next cluster node of the active build.
pub(in crate::build_state) fn mounted_pair(
    state: &BuildState,
) -> Result<(u32, u32), Box<dyn std::error::Error>> {
    let (subgraphs, entrance) = mounted_entrance(state)?;
    let second = *subgraphs
        .links
        .get(&entrance)
        .and_then(|neighbors| neighbors.iter().find(|&&id| id >= 65_536 && id != entrance))
        .ok_or("missing second cluster node")?;
    Ok((entrance, second))
}

#[test]
fn cluster_nodes_can_be_allocated_and_prune_with_outer_socket() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(cluster_data()?);
    state.import_build(CLUSTER_XML)?;

    let (entrance, second) = mounted_pair(&state)?;

    // Unknown high ID is rejected.
    assert!(matches!(
        state.toggle_passive_node(99_999, 0),
        Err(BuildError::NotFound(_))
    ));

    // Mounted synthetic cluster nodes can be allocated and previewed.
    let alloc_preview = state.preview_nodes_allocation(&[entrance, second], 0)?;
    assert!(alloc_preview.allocated);
    state.allocate_passive_nodes(&[entrance, second], 0)?;
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(spec.nodes.contains(&entrance));
    assert!(spec.nodes.contains(&second));

    // Unallocating the outer socket previews and prunes the cluster nodes with it.
    let refund_preview = state.preview_node_toggle(2491, 0)?;
    assert!(!refund_preview.allocated);
    assert!(refund_preview.removed_nodes.contains(&2491));
    assert!(refund_preview.removed_nodes.contains(&entrance));
    assert!(refund_preview.removed_nodes.contains(&second));

    assert!(!state.toggle_passive_node(2491, 0)?);
    let after = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(after.nodes, vec![1, 2]);
    Ok(())
}

/// A node of [`socket_data`] in the group `group`.
fn socket_node(id: u32, kind: &str, group: Option<u32>, out: &[u32]) -> Value {
    let mut node = test_node(id, "Jewel Socket", kind, out, &[]);
    node["group_id"] = json!(group);
    node
}

/// A `PoE` 1 tree with the large socket 7960 and the sockets and proxies of its group, as in
/// tree 3.28: the medium sockets 29712 and 48679 are in the group of the proxy 43989, and the
/// small socket 16218 is in the group of the proxy 26661 of 48679.
fn socket_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let mut proxy = socket_node(43989, "normal", None, &[]);
    proxy["orbit"] = json!(3);
    proxy["orbit_index"] = json!(7);
    test_data(
        Game::Poe1,
        "3_28",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([
            {"id": 1, "x": 0.0, "y": 0.0, "orbits": [0], "nodes": [1, 7960]},
            {"id": 2, "x": 0.0, "y": 0.0, "orbits": [3], "nodes": [43989, 29712, 48679]},
            {"id": 3, "x": 0.0, "y": 0.0, "orbits": [2], "nodes": [26661, 16218]}
        ]),
        &[
            socket_node(1, "class_start", Some(1), &[7960]),
            socket_node(7960, "jewel_socket", Some(1), &[]),
            proxy,
            socket_node(29712, "jewel_socket", Some(2), &[]),
            socket_node(48679, "jewel_socket", Some(2), &[]),
            socket_node(26661, "normal", None, &[]),
            socket_node(16218, "jewel_socket", Some(3), &[]),
        ],
    )
}

/// A build with a Medium Cluster Jewel in the large socket 7960, and a jewel in the socket
/// 16218 that version 1 gave to the socket of the medium jewel. `version` is the
/// `clusterHashFormatVersion` attribute.
fn medium_cluster_build(version: &str) -> String {
    format!(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
<Tree activeSpec=\"1\"><Spec treeVersion=\"3_28\" {version} classId=\"1\" ascendClassId=\"0\" \
nodes=\"1,7960,16218,65552,65554,65560,65562\">\
<Sockets><Socket nodeId=\"7960\" itemId=\"1\"/><Socket nodeId=\"16218\" itemId=\"2\"/></Sockets>\
</Spec></Tree>\
<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
Plague Bliss\n\
Medium Cluster Jewel\n\
Implicits: 3\n\
{{crafted}}Adds 5 Passive Skills\n\
{{crafted}}1 Added Passive Skill is a Jewel Socket\n\
{{crafted}}Added Small Passive Skills grant: Minions have 12% increased maximum Life\n\
1 Added Passive Skill is Dread March\n\
1 Added Passive Skill is Renewal\n\
</Item><Item id=\"2\">Rarity: MAGIC\n\
Small Cluster Jewel\n\
Implicits: 0\n\
Adds 2 Passive Skills\n\
</Item><ItemSet id=\"1\"/></Items></PathOfBuilding>"
    )
}

fn first_spec(doc: &BuildDocument) -> Result<&TreeSpec, Box<dyn std::error::Error>> {
    Ok(doc.specs.first().ok_or("the build has no spec")?)
}

/// Upstream at the pinned commit saves this build with 29712 in place of 16218, and the
/// cluster passives 65552, 65554, 65560, and 65562 as they are.
#[test]
fn a_version_1_cluster_socket_moves_to_its_current_id() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(socket_data()?);
    state.import_build(&medium_cluster_build(""))?;
    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
    assert_eq!(spec.cluster_hash_format, ClusterHashFormat::Current);
    let mut nodes = spec.nodes.clone();
    nodes.sort_unstable();
    assert_eq!(nodes, [1, 7960, 29712, 65552, 65554, 65560, 65562]);
    assert_eq!(spec.sockets.get(&29712), Some(&2));
    assert_eq!(spec.sockets.get(&16218), None);
    Ok(())
}

#[test]
fn a_spec_in_the_current_format_keeps_its_ids() -> TestResult {
    let mut doc = BuildDocument::parse(&medium_cluster_build("clusterHashFormatVersion=\"2\""))?;
    let before = first_spec(&doc)?.clone();
    convert_legacy_formats(&mut doc, &socket_data()?);
    assert_eq!(first_spec(&doc)?, &before);
    Ok(())
}

/// A build that `pobrs` saved has version 2, so a load with the rule of upstream keeps its
/// cluster nodes.
#[test]
fn a_saved_cluster_build_loads_with_its_ids() -> TestResult {
    let game_data = socket_data()?;
    let mut doc = BuildDocument::parse(&medium_cluster_build(""))?;
    assert_eq!(
        first_spec(&doc)?.cluster_hash_format,
        ClusterHashFormat::Legacy
    );
    convert_legacy_formats(&mut doc, &game_data);
    let saved = export_xml(&doc, Some(&game_data), Ok(None));
    assert!(saved.contains("clusterHashFormatVersion=\"2\""), "{saved}");
    let mut loaded = BuildDocument::parse(&saved)?;
    assert_eq!(
        first_spec(&loaded)?.cluster_hash_format,
        ClusterHashFormat::Current
    );
    convert_legacy_formats(&mut loaded, &game_data);
    assert_eq!(first_spec(&loaded)?.nodes, first_spec(&doc)?.nodes);
    assert_eq!(first_spec(&loaded)?.sockets, first_spec(&doc)?.sockets);
    Ok(())
}

#[test]
fn the_version_rule_of_upstream_reads_the_attribute_and_the_nodes() -> TestResult {
    let format = |attributes: &str| -> Result<ClusterHashFormat, Box<dyn std::error::Error>> {
        let xml = format!(
            "<PathOfBuilding><Build level=\"1\"/><Tree><Spec {attributes}/></Tree></PathOfBuilding>"
        );
        Ok(first_spec(&BuildDocument::parse(&xml)?)?.cluster_hash_format)
    };
    assert_eq!(format("nodes=\"1\"")?, ClusterHashFormat::Legacy);
    assert_eq!(format("")?, ClusterHashFormat::Current);
    assert_eq!(
        format("nodes=\"1\" clusterHashFormatVersion=\"1\"")?,
        ClusterHashFormat::Legacy
    );
    assert_eq!(
        format("nodes=\"1\" clusterHashFormatVersion=\"2\"")?,
        ClusterHashFormat::Current
    );
    Ok(())
}

#[test]
fn a_poe2_save_has_no_cluster_hash_version() -> TestResult {
    let doc = BuildDocument::parse(
        "<PathOfBuilding2><Build level=\"1\"/><Tree><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         </PathOfBuilding2>",
    )?;
    assert!(!export_xml(&doc, None, Ok(None)).contains("clusterHashFormatVersion"));
    Ok(())
}
