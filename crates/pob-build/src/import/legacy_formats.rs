//! Conversion of the legacy formats of a loaded build: config options (`ConfigTab:Load`), passive
//! tree specs (`PassiveSpec:Load` and `PassiveSpec:PostLoad`), and renamed item bases
//! (`Item:ParseRaw`).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};

use super::legacy_config::convert_legacy_config;
use super::legacy_items::convert_renamed_bases;
use crate::GameData;
use crate::build_state::{convert_legacy_cluster_ids, decode_legacy_url, settle_loaded_choices};
use crate::game_data::tree_versions::unversioned_spec_tree;

/// Converts `doc` to the current format, as a load of upstream does: renamed config options get
/// their current names, a spec without a tree version gets upstream `defaultTreeVersion`, a spec
/// with only a `<URL>` gets the class and the nodes of the URL, the cluster jewel nodes of a
/// version 1 spec get their current IDs, and a `PoE` 2 spec keeps only the node choices that
/// upstream keeps, and the items get the 1.0 names of renamed bases. A spec of a tree version that
/// `game_data` does not have stays as it is.
pub fn convert_legacy_formats(doc: &mut BuildDocument, game_data: &GameData) {
    convert_legacy_config(doc);
    convert_renamed_bases(doc, &game_data.data);
    for spec in &mut doc.specs {
        spec.tree_version
            .get_or_insert_with(|| unversioned_spec_tree(doc.game).to_owned());
    }
    for index in 0..doc.specs.len() {
        let version = doc.specs[index].tree_version.as_deref();
        let Ok(tree) = game_data.tree_for_version(version) else {
            continue;
        };
        if is_url_only(&doc.specs[index]) {
            decode_legacy_url(&mut doc.specs[index], doc.game, tree);
        }
        convert_legacy_cluster_ids(doc, index, tree, game_data);
        if doc.game == Game::Poe2 {
            settle_loaded_choices(&mut doc.specs[index], tree);
        }
    }
}

/// Whether a spec is a legacy one that has a URL in place of a class and nodes.
pub(crate) const fn is_url_only(spec: &TreeSpec) -> bool {
    spec.url.is_some() && spec.class_id.is_none() && spec.nodes.is_empty()
}
