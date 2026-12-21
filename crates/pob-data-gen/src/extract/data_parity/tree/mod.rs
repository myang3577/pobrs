//! Data parity for the `PoE` 2 passive skill tree extracted from local game files against
//! upstream `src/TreeData/<version>/tree.json`.

mod upstream;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::Serialize;
use serde_json::{Value, json};

use self::upstream::{
    UpstreamTree, attribute_options, convert_class, convert_group, convert_image, convert_node,
};
use super::compare::{Rows, compare_json_rows_approx};
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;
use crate::tree::{AttributeOption, PassiveTreeData, TreeNode};

/// Compares `extracted` `PoE` 2 passive tree against upstream `tree.json` at `upstream_path`
/// using the shrink-only ledger in `ledger_root`.
pub(in crate::extract) fn check_tree_parity(
    extracted: &PassiveTreeData,
    upstream_path: &Path,
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    const EPSILON: f64 = 1e-6;
    let bytes = fs::read(upstream_path)
        .map_err(|err| format!("failed to read {}: {err}", upstream_path.display()))?;
    let upstream: UpstreamTree = serde_json::from_slice(&bytes).map_err(|err| {
        format!(
            "invalid upstream tree JSON {}: {err}",
            upstream_path.display()
        )
    })?;
    let ext_rows = project_extracted(extracted)?;
    let up_rows = project_upstream(&upstream)?;
    let diffs = compare_json_rows_approx(&ext_rows, &up_rows, EPSILON);
    check_table_parity(
        Game::Poe2,
        ExtractedTable::Tree,
        [ext_rows.len(), up_rows.len()],
        diffs,
        ledger_root,
        repository,
    )
}

fn project_extracted(tree: &PassiveTreeData) -> Result<Rows, String> {
    let mut rows = Rows::new();
    insert_row(
        &mut rows,
        "poe2/tree/attribute_options",
        encode_attribute_options(&tree.attribute_options),
    )?;
    for class in &tree.classes {
        insert_row(
            &mut rows,
            &format!("poe2/tree/classes/{}", class.id),
            encode_sorted(class)?,
        )?;
    }
    for group in &tree.groups {
        insert_row(
            &mut rows,
            &format!("poe2/tree/groups/{}", group.id),
            encode_sorted(group)?,
        )?;
    }
    for image in &tree.image_nodes {
        insert_row(
            &mut rows,
            &format!("poe2/tree/images/{}", image.id),
            encode_sorted(image)?,
        )?;
    }
    for node in &tree.nodes {
        insert_row(
            &mut rows,
            &format!("poe2/tree/nodes/{}", node.id),
            encode_node(node)?,
        )?;
    }
    Ok(rows)
}

fn project_upstream(tree: &UpstreamTree) -> Result<Rows, String> {
    let mut rows = Rows::new();
    let graph_ids: BTreeSet<u32> = tree
        .nodes
        .values()
        .filter(|node| !node.is_only_image)
        .map(|node| node.skill)
        .collect();
    let mut class_starts: BTreeMap<String, u32> = BTreeMap::new();
    for node in tree.nodes.values().filter(|node| !node.is_only_image) {
        for class_name in &node.classes_start {
            class_starts.entry(class_name.clone()).or_insert(node.skill);
        }
    }

    insert_row(
        &mut rows,
        "poe2/tree/attribute_options",
        encode_attribute_options(&attribute_options(tree)),
    )?;
    for class in &tree.classes {
        let converted = convert_class(class, class_starts.get(&class.name).copied());
        insert_row(
            &mut rows,
            &format!("poe2/tree/classes/{}", converted.id),
            encode_sorted(&converted)?,
        )?;
    }
    for (id, group) in tree.groups.entries() {
        let converted = convert_group(id, group, &graph_ids);
        insert_row(
            &mut rows,
            &format!("poe2/tree/groups/{id}"),
            encode_sorted(&converted)?,
        )?;
    }
    for node in tree.nodes.values() {
        if node.is_only_image {
            if let Some(converted) = convert_image(node) {
                insert_row(
                    &mut rows,
                    &format!("poe2/tree/images/{}", converted.id),
                    encode_sorted(&converted)?,
                )?;
            }
            continue;
        }
        let converted = convert_node(node, &graph_ids);
        insert_row(
            &mut rows,
            &format!("poe2/tree/nodes/{}", converted.id),
            encode_node(&converted)?,
        )?;
    }
    Ok(rows)
}

fn encode_attribute_options(options: &[AttributeOption]) -> Value {
    let mut val = json!({ "options": options });
    val.sort_all_objects();
    val
}

fn encode_sorted(value: &impl Serialize) -> Result<Value, String> {
    let mut val = serde_json::to_value(value).map_err(|err| err.to_string())?;
    val.sort_all_objects();
    Ok(val)
}

fn encode_node(node: &TreeNode) -> Result<Value, String> {
    // Compare all fields except `in_edges` (derived from `out_edges` across the graph).
    let mut val = encode_sorted(node)?;
    if let Some(obj) = val.as_object_mut() {
        obj.remove("in_edges");
    }
    Ok(val)
}

fn insert_row(rows: &mut Rows, id: &str, value: Value) -> Result<(), String> {
    if rows.insert(id.to_owned(), value).is_some() {
        return Err(format!("duplicate tree parity row '{id}'"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_extracted_and_upstream_tree_with_ledger() -> Result<(), String> {
        let dir =
            std::env::temp_dir().join(format!("pob-data-gen-tree-parity-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let ledger_dir = dir.join("ledger");
        fs::create_dir_all(ledger_dir.join("poe2")).map_err(|err| err.to_string())?;

        let upstream_json = json!({
            "classes": [],
            "groups": { "1": { "x": 10.0, "y": 20.0, "orbits": [0], "nodes": [100] } },
            "nodes": {
                "100": {
                    "skill": 100,
                    "name": "Test Node",
                    "stringId": "test_100",
                    "group": 1,
                    "orbit": 0,
                    "orbitIndex": 0,
                    "connections": [],
                    "stats": ["nSkills used by Totems"],
                    "icon": ""
                }
            }
        });
        let upstream_path = dir.join("tree.json");
        fs::write(
            &upstream_path,
            serde_json::to_string(&upstream_json).map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())?;

        let extracted: PassiveTreeData = serde_json::from_value(json!({
            "game": "poe2",
            "tree_version": "1_0",
            "upstream_commit": "test",
            "classes": [],
            "groups": [{ "id": 1, "x": 10.0, "y": 20.0, "orbits": [0], "nodes": [100] }],
            "nodes": [{
                "id": 100,
                "name": "Test Node",
                "kind": "normal",
                "ascendancy_name": null,
                "class_start_index": null,
                "group_id": 1,
                "orbit": 0,
                "orbit_index": 0,
                "out_edges": [],
                "in_edges": [],
                "stats": ["Skills used by Totems"],
                "grant_passive_points": 0,
                "mastery_effect_ids": [],
                "unlock_nodes": [],
                "string_id": "test_100",
                "free_allocate": false
            }],
            "mastery_effects": {}
        }))
        .map_err(|err| err.to_string())?;

        let report = check_tree_parity(&extracted, &upstream_path, &ledger_dir, None)?;
        assert!(!report.is_clean());
        assert_eq!(report.ledger.new_failures, ["poe2/tree/nodes/100"]);

        fs::write(
            ledger_dir.join("poe2/tree.txt"),
            "# known upstream CSD bug\npoe2/tree/nodes/100\t{\"stats\":[[\"Skills used by Totems\"],[\"nSkills used by Totems\"]]}\n",
        )
        .map_err(|err| err.to_string())?;
        let waived = check_tree_parity(&extracted, &upstream_path, &ledger_dir, None)?;
        assert!(waived.is_clean());
        assert_eq!(waived.ledger.ledgered, ["poe2/tree/nodes/100"]);

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
