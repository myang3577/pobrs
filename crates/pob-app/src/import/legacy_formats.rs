//! Conversion of the legacy formats of a loaded build: config options (`ConfigTab:Load`) and
//! passive tree specs (`PassiveSpec:Load` and `PassiveSpec:PostLoad`).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};

use super::legacy_config::convert_legacy_config;
use crate::GameBundle;
use crate::state::{convert_legacy_cluster_ids, decode_legacy_url, settle_loaded_choices};

/// Converts `doc` to the current format, as a load of upstream does: renamed config options get
/// their current names, a spec with only a `<URL>` gets the class and the nodes of the URL, the
/// cluster jewel nodes of a version 1 spec get their current IDs, and a `PoE` 2 spec keeps only
/// the node choices that upstream keeps. A spec of a tree version that `bundle` does not have
/// stays as it is.
pub fn convert_legacy_formats(doc: &mut BuildDocument, bundle: &GameBundle) {
    convert_legacy_config(doc);
    for index in 0..doc.specs.len() {
        let version = doc.specs[index].tree_version.as_deref();
        let Ok(tree) = bundle.tree_for_version(version) else {
            continue;
        };
        if is_url_only(&doc.specs[index]) {
            decode_legacy_url(&mut doc.specs[index], doc.game, tree);
        }
        convert_legacy_cluster_ids(doc, index, tree);
        if doc.game == Game::Poe2 {
            settle_loaded_choices(&mut doc.specs[index], tree);
        }
    }
}

/// Whether a spec is a legacy one that has a URL in place of a class and nodes.
pub(crate) const fn is_url_only(spec: &TreeSpec) -> bool {
    spec.url.is_some() && spec.class_id.is_none() && spec.nodes.is_empty()
}
