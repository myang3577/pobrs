//! The art of `PoE 2` nodes: the frames and connectors of a node, jewel notables, and the
//! image-only nodes.

use pob_data_gen::tree::{NodeOverlay, PassiveTreeData, TreeImageNode};

/// Node 2 has its own frames and connector art, and holds a jewel. Image node 9 shows once node 2
/// is allocated.
const FIXTURE: &str = r#"{
  "mastery_effects": {},
  "game": "poe2",
  "tree_version": "1_0",
  "upstream_commit": "abc123",
  "classes": [],
  "groups": [{"id": 4, "x": 10.0, "y": 20.0, "orbits": [0], "nodes": [2]}],
  "nodes": [
    {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2,
     "name": "Oracle Notable", "kind": "notable", "ascendancy_name": null,
     "class_start_index": null, "group_id": 4, "orbit": 0, "orbit_index": 0,
     "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0,
     "contain_jewel_socket": true, "connection_art": "CharacterPlanned",
     "node_overlay": {"alloc": "OracleFrameAllocated", "path": "OracleFrameCanAllocate",
                      "unalloc": "OracleFrameUnallocated"}}
  ],
  "image_nodes": [
    {"id": 9, "group_id": 4, "orbit": 0, "orbit_index": 0,
     "image": "Art/MasteryLightningPattern.png", "unlock_nodes": [2]}
  ]
}"#;

fn load(json: &str) -> Result<PassiveTreeData, String> {
    serde_json::from_str(json).map_err(|err| err.to_string())
}

#[test]
fn loads_node_frames_and_image_nodes() -> Result<(), String> {
    let tree = load(FIXTURE)?;
    let node = tree.node(2).ok_or("missing node 2")?;
    assert_eq!(
        node.node_overlay,
        Some(NodeOverlay {
            alloc: "OracleFrameAllocated".to_owned(),
            path: "OracleFrameCanAllocate".to_owned(),
            unalloc: "OracleFrameUnallocated".to_owned(),
        })
    );
    assert!(node.contain_jewel_socket);
    assert_eq!(node.connection_art.as_deref(), Some("CharacterPlanned"));
    assert_eq!(
        tree.image_nodes,
        vec![TreeImageNode {
            id: 9,
            group_id: 4,
            orbit: 0,
            orbit_index: 0,
            image: "Art/MasteryLightningPattern.png".to_owned(),
            unlock_nodes: vec![2],
        }]
    );
    assert!(tree.node(9).is_none(), "an image node is not a graph node");
    Ok(())
}

#[test]
fn rejects_image_nodes_in_unknown_groups() {
    let unknown = FIXTURE.replace(r#""id": 9, "group_id": 4"#, r#""id": 9, "group_id": 5"#);
    let err = load(&unknown).err().unwrap_or_default();
    assert!(err.contains("image node 9 is in unknown group 5"), "{err}");
}
