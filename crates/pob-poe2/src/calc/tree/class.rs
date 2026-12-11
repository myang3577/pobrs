//! Class of a passive tree spec.

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

/// The class ID in the tree for a `classId` from a file without `classInternalId` (upstream
/// `legacyClassIdMap`).
fn current_class_id(tree_version: &str, class_id: u32) -> u32 {
    let ids: &[u32] = match tree_version {
        "0_1" => &[2, 6, 9, 1, 7, 10],
        "0_2" | "0_3" => &[2, 8, 6, 9, 1, 7, 10],
        _ => &[],
    };
    usize::try_from(class_id)
        .ok()
        .and_then(|position| ids.get(position))
        .copied()
        .unwrap_or(class_id)
}

/// Class of `spec` (upstream `PassiveSpec:Load`). `classInternalId` goes first, because upstream
/// numbered `classId` in another way before.
#[must_use]
pub fn spec_class<'a>(tree: &'a PassiveTreeData, spec: &TreeSpec) -> Option<&'a TreeClass> {
    let by_id = |id: u32| tree.classes.iter().find(|class| class.id == id);
    match spec.class_internal_id {
        Some(id) => by_id(id).or_else(|| by_id(spec.class_id?)),
        None => by_id(current_class_id(&tree.tree_version, spec.class_id?)),
    }
}
