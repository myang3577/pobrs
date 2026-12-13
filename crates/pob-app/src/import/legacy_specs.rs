//! Conversion of the legacy formats of the passive tree specs of a loaded build
//! (`PassiveSpec:Load` and `PassiveSpec:PostLoad`).

use pob_core::build_xml::{BuildDocument, TreeSpec};

use crate::GameBundle;
use crate::state::{convert_legacy_cluster_ids, decode_legacy_url};

/// Converts the specs of `doc` to the current format, as a load of upstream does: a spec with
/// only a `<URL>` gets the class and the nodes of the URL, and the cluster jewel nodes of a
/// version 1 spec get their current IDs. A spec of a tree version that `bundle` does not have
/// stays as it is.
pub fn convert_legacy_specs(doc: &mut BuildDocument, bundle: &GameBundle) {
    for index in 0..doc.specs.len() {
        let version = doc.specs[index].tree_version.as_deref();
        let Ok(tree) = bundle.tree_for_version(version) else {
            continue;
        };
        if is_url_only(&doc.specs[index]) {
            decode_legacy_url(&mut doc.specs[index], doc.game, tree);
        }
        convert_legacy_cluster_ids(doc, index, tree);
    }
}

/// Whether a spec is a legacy one that has a URL in place of a class and nodes.
pub(crate) const fn is_url_only(spec: &TreeSpec) -> bool {
    spec.url.is_some() && spec.class_id.is_none() && spec.nodes.is_empty()
}
