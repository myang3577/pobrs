//! Export and import of official passive skill tree URLs.

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_core::tree_url::{DecodedTreeUrl, TREE_URL_PREFIX, decode_poeplanner_url, decode_tree_url};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::class_switch::{spec_class, start_nodes};
use super::restore_variants_from_allocations;
use crate::build_state::edit::not_found;
use crate::build_state::sets::{push_tree_spec, require_title};
use crate::evaluate::active_spec;
use crate::game_data::tree_versions::{tree_url_path, tree_url_path_version};
use crate::{BuildError, BuildState};

/// Checks that `tree` has the class, ascendancy, and bloodline of `decoded`. A tree without
/// bloodlines ignores the bloodline.
fn check_class(decoded: &DecodedTreeUrl, tree: &PassiveTreeData) -> Result<(), BuildError> {
    let class = tree
        .classes
        .iter()
        .find(|class| class.id == u32::from(decoded.class_id))
        .ok_or_else(|| {
            BuildError::InvalidInput(format!("unknown class ID {} in tree URL", decoded.class_id))
        })?;
    if usize::from(decoded.ascend_class_id) > class.ascendancies.len() {
        return Err(BuildError::InvalidInput(format!(
            "unknown ascendancy ID {} for class '{}'",
            decoded.ascend_class_id, class.name
        )));
    }
    let bloodline = u32::from(decoded.secondary_ascend_class_id);
    let known = bloodline == 0
        || tree.alternate_ascendancies.is_empty()
        || tree.alternate_ascendancy(bloodline).is_some();
    if !known {
        return Err(BuildError::InvalidInput(format!(
            "unknown secondary ascendancy ID {bloodline} in tree URL"
        )));
    }
    Ok(())
}

fn mastery_effect_is_valid(tree: &PassiveTreeData, node_id: u32, effect_id: u32) -> bool {
    tree.node(node_id).is_some_and(|node| {
        node.kind == NodeKind::Mastery
            && (node.mastery_effect_ids.is_empty() || node.mastery_effect_ids.contains(&effect_id))
    })
}

/// The mastery effects of `decoded` on allocated masteries. The last effect of a node wins.
fn mastery_effects(
    decoded: &DecodedTreeUrl,
    nodes: &[u32],
    tree: &PassiveTreeData,
) -> Vec<(u32, u32)> {
    let mut effects: Vec<(u32, u32)> = Vec::new();
    for &(node_id, effect_id) in &decoded.mastery_effects {
        if nodes.contains(&node_id) && mastery_effect_is_valid(tree, node_id, effect_id) {
            effects.retain(|&(known, _)| known != node_id);
            effects.push((node_id, effect_id));
        }
    }
    effects
}

/// The tree spec that `decoded` describes. As in upstream, it has no jewels, so it cannot have
/// cluster jewel nodes.
fn spec_of(decoded: &DecodedTreeUrl, tree: &PassiveTreeData, title: String) -> TreeSpec {
    let mut spec = TreeSpec {
        title: Some(title),
        tree_version: Some(tree.tree_version.clone()),
        ..TreeSpec::default()
    };
    allocate_decoded(&mut spec, decoded, tree);
    spec.url = crate::export::encode_spec_url(&spec, Some(tree)).ok();
    spec
}

/// Decodes the `<URL>` of a legacy spec that has no `nodes` attribute, as a load of upstream
/// does (`PassiveSpec:DecodeURL`). Cluster jewel nodes are not allocated, because the subgraphs do
/// not exist yet. A URL that does not decode, or that has an unknown class, changes nothing.
pub(crate) fn decode_legacy_url(spec: &mut TreeSpec, game: Game, tree: &PassiveTreeData) {
    let Some(Ok(decoded)) = spec.url.as_deref().map(|url| decode_tree_url(game, url)) else {
        return;
    };
    if tree
        .classes
        .iter()
        .any(|class| class.id == u32::from(decoded.class_id))
    {
        allocate_decoded(spec, &decoded, tree);
    }
}

/// Sets the class, the ascendancies, the nodes, and the mastery effects of `decoded` on `spec`.
fn allocate_decoded(spec: &mut TreeSpec, decoded: &DecodedTreeUrl, tree: &PassiveTreeData) {
    let class_id = u32::from(decoded.class_id);
    spec.class_id = Some(class_id);
    spec.ascend_class_id = Some(u32::from(decoded.ascend_class_id));
    match tree.game {
        Game::Poe1 => {
            spec.secondary_ascend_class_id = u32::from(decoded.secondary_ascend_class_id);
        }
        Game::Poe2 => spec.class_internal_id = Some(class_id),
    }
    spec.nodes = start_nodes(tree, spec);
    for &id in &decoded.nodes {
        if tree.node(id).is_some() && !spec.nodes.contains(&id) {
            spec.nodes.push(id);
        }
    }
    spec.mastery_effects = mastery_effects(decoded, &spec.nodes, tree);
    restore_variants_from_allocations(spec, tree);
}

/// The tree version in the URL, such as `3_15` for `.../passive-skill-tree/3.15.0/...` and
/// `3_30_ruthless` for `.../passive-skill-tree/ruthless/...` with the target tree `3_30`.
fn url_version(url: &str, target: &str) -> Option<String> {
    let (_, path) = url.split_once("tree/")?;
    let (version, _) = path.split_once('/')?;
    tree_url_path_version(version, target)
}

/// `url` without the version query of upstream `gsub("/%?v=.+#", "/")`: the link
/// `https://poeskilltree.com/?v=3.6.0#AAAA` becomes `https://poeskilltree.com/AAAA`.
fn without_version_query(url: &str) -> String {
    match (url.find("/?v="), url.rfind('#')) {
        (Some(start), Some(hash)) if hash > start => {
            format!("{}/{}", &url[..start], &url[hash + 1..])
        }
        _ => url.to_owned(),
    }
}

/// The tree version of a poeskilltree.com link, such as `3_6` for `?v=3.6.0#`, with the tree type
/// of `?v=3.25.0-ruthless#` as upstream reads it.
fn poeskilltree_version(url: &str) -> Option<String> {
    let (_, query) = url.split_once("/?v=")?;
    let (version, _) = query.split_once('#')?;
    let (number, kind) = version.split_once('-').unwrap_or((version, ""));
    let mut parts = number.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    let suffix = if kind.is_empty() {
        String::new()
    } else {
        format!("_{}", kind.replace('-', "_"))
    };
    Some(format!("{major}_{minor}{suffix}"))
}

/// Decodes a tree link of a site of upstream `TreeTab:OpenImportPopup`, and returns its tree
/// version when the link has one.
fn decode_tree_link(
    game: Game,
    url: &str,
    target: &str,
) -> Result<(DecodedTreeUrl, Option<String>), BuildError> {
    if url.contains("poeplanner.com/") {
        let tree = decode_poeplanner_url(game, &without_version_query(url))?;
        return Ok((tree.decoded, Some(tree.tree_version)));
    }
    if url.contains("poeskilltree.com/") {
        let decoded = decode_tree_url(game, &without_version_query(url))?;
        return Ok((decoded, poeskilltree_version(url)));
    }
    Ok((decode_tree_url(game, url)?, url_version(url, target)))
}

/// `url` with the tree version, such as `.../passive-skill-tree/3.30.0/...` for `3_30` and
/// `.../passive-skill-tree/ruthless/...` for `3_30_ruthless`.
fn url_with_version(url: &str, version: &str) -> String {
    let prefix = format!("{TREE_URL_PREFIX}{}/", tree_url_path(version));
    url.replacen(TREE_URL_PREFIX, &prefix, 1)
}

impl BuildState {
    /// Encodes the active passive tree spec into an official passive skill tree URL. As in
    /// upstream, only a `PoE` 1 URL has the tree version, and the class ID is that of the tree.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, or the spec cannot
    /// be encoded into a tree URL (for example, missing `class_id`).
    pub fn export_active_tree_url(&self) -> Result<String, BuildError> {
        let doc = self.active_build_ref()?;
        let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
        let tree = self
            .game_data(doc.game)
            .map(|game_data| game_data.tree_for_version(spec.tree_version.as_deref()))
            .transpose()?;
        let mut spec = spec.clone();
        if let Some(class) = tree.and_then(|tree| spec_class(tree, &spec)) {
            spec.class_id = Some(class.id);
        }
        let url = crate::export::encode_spec_url(&spec, tree)?;
        let version = tree.map_or(spec.tree_version.as_deref(), |tree| {
            Some(tree.tree_version.as_str())
        });
        Ok(match (doc.game, version) {
            (Game::Poe1, Some(version)) => url_with_version(&url, version),
            _ => url,
        })
    }

    /// Adds a tree spec from an official passive skill tree URL and makes it the active one. The
    /// spec has the tree version in the URL, or the version of the previous active spec.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, `title`
    /// is blank, the URL cannot be decoded, its tree version is not loaded, or the tree does not
    /// have its class, ascendancy, or secondary ascendancy.
    pub fn import_tree_url(&mut self, url: &str, title: String) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game_data = state.active_game_data()?;
            let title = require_title(title)?;
            let target = &game_data.tree.tree_version;
            let (decoded, link_version) = decode_tree_link(game_data.game, url, target)?;
            let version = link_version.or_else(|| {
                let spec = active_spec(state.active_build()?)?;
                spec.tree_version.clone()
            });
            let tree = game_data.tree_for_version(version.as_deref())?;
            check_class(&decoded, tree)?;
            push_tree_spec(state, spec_of(&decoded, tree, title), true)?;
            Ok(())
        })
    }
}
