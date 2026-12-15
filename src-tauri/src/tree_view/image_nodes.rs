//! The image-only nodes of a `PoE` 2 tree. Upstream draws their art faintly behind the groups.

use std::collections::HashMap;

use pob_data_gen::tree::{PassiveTreeData, TreeGroup};
use serde::Serialize;

use super::orbit_position;

/// The art of an image-only node (`PoE` 2), at its position on the tree.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeImageNodeView {
    /// World-space X coordinate on the tree canvas.
    pub x: f64,
    /// World-space Y coordinate on the tree canvas.
    pub y: f64,
    /// Upstream sprite key of the art.
    pub image: String,
    /// Nodes that must all be allocated before the art shows. Empty when it always shows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlock_nodes: Vec<u32>,
}

/// The image-only nodes of `tree`, at their positions.
pub(super) fn image_node_views(
    tree: &PassiveTreeData,
    groups: &HashMap<u32, &TreeGroup>,
) -> Vec<TreeImageNodeView> {
    tree.image_nodes
        .iter()
        .filter_map(|image| {
            let group = groups.get(&image.group_id)?;
            let (x, y) = orbit_position(tree.game, group, image.orbit, image.orbit_index);
            Some(TreeImageNodeView {
                x,
                y,
                image: image.image.clone(),
                unlock_nodes: image.unlock_nodes.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::TreeImageNodeView;
    use crate::tree_view::tree_graph_view;

    #[test]
    fn places_image_nodes_on_their_group_orbit() -> Result<(), serde_json::Error> {
        let tree = serde_json::from_value(json!({
            "mastery_effects": {},
            "game": "poe2", "tree_version": "1_0", "upstream_commit": "test",
            "classes": [],
            "groups": [{"id": 3, "x": 100.0, "y": 200.0, "orbits": [0, 1], "nodes": []}],
            "nodes": [],
            "image_nodes": [
                {"id": 9, "group_id": 3, "orbit": 0, "orbit_index": 0,
                 "image": "Art/Center.png", "unlock_nodes": []},
                {"id": 10, "group_id": 3, "orbit": 1, "orbit_index": 0,
                 "image": "Art/Oracle.png", "unlock_nodes": [5571]}
            ]
        }))?;
        let graph = tree_graph_view(&tree);
        assert_eq!(
            graph.image_nodes,
            vec![
                TreeImageNodeView {
                    x: 100.0,
                    y: 200.0,
                    image: "Art/Center.png".to_owned(),
                    unlock_nodes: Vec::new(),
                },
                // Slot 0 of orbit 1 is straight above the group center.
                TreeImageNodeView {
                    x: 100.0,
                    y: 118.0,
                    image: "Art/Oracle.png".to_owned(),
                    unlock_nodes: vec![5571],
                },
            ]
        );
        Ok(())
    }
}
