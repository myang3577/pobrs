//! Tattoos and runegrafts on `PoE` 1 passive nodes.

use pob_core::build_xml::{BuildDocument, NodeOverride, TreeSpec, Unmodelled};
use pob_data_gen::game_data::TattooDef;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use crate::evaluate::{active_spec, diff_outputs};
use crate::state::edit::{active_spec_mut, not_found};
use crate::state::passive::preview_bundle_and_tree;
use crate::{AppError, AppState, GameBundle, NodeDiffPreview, evaluate_build};

const ATTRIBUTES: [&str; 3] = ["Strength", "Dexterity", "Intelligence"];

/// Whether a tattoo or a runegraft can replace `node` (`PassiveTreeView.lua:535-551`).
#[must_use]
pub fn accepts_tattoos(node: &TreeNode) -> bool {
    match node.kind {
        NodeKind::Normal => ATTRIBUTES.contains(&node.name.as_str()),
        NodeKind::Notable => ATTRIBUTES.iter().any(|attribute| {
            node.stats
                .first()
                .is_some_and(|line| line.contains(&format!("+30 to {attribute}")))
        }),
        NodeKind::Keystone => true,
        NodeKind::Mastery => !node.mastery_effect_ids.is_empty(),
        NodeKind::JewelSocket | NodeKind::ClassStart | NodeKind::AscendancyStart => false,
    }
}

/// Whether `tattoo` can replace `node`, which has `links` links (`TreeTab.lua:868-874`).
fn fits(tattoo: &TattooDef, node: &TreeNode, links: usize) -> bool {
    let target = tattoo.target_type.as_str();
    let has_value = !tattoo.target_value.is_empty()
        && node
            .stats
            .first()
            .is_some_and(|line| line.contains(&tattoo.target_value));
    let fits_node = node
        .name
        .contains(target.strip_prefix("Small ").unwrap_or(target))
        || has_value
        || (target == "Small Attribute" && ATTRIBUTES.contains(&node.name.as_str()))
        || (target == "Keystone" && node.kind == NodeKind::Keystone);
    fits_node && usize::try_from(tattoo.min_connected).is_ok_and(|min| min <= links)
}

/// The tattoos or runegrafts that can replace `node` of `tree`, including the legacy ones.
#[must_use]
pub fn node_tattoos<'a>(
    tattoos: &'a [TattooDef],
    tree: &PassiveTreeData,
    node: &TreeNode,
) -> Vec<&'a TattooDef> {
    if !accepts_tattoos(node) {
        return Vec::new();
    }
    let links = tree.neighbors(node.id).len();
    tattoos
        .iter()
        .filter(|tattoo| fits(tattoo, node, links))
        .collect()
}

/// The override of `node_id` by the tattoo named `name`.
fn tattoo_override(
    bundle: &GameBundle,
    tree: &PassiveTreeData,
    node_id: u32,
    name: &str,
) -> Result<NodeOverride, AppError> {
    let node = tree
        .node(node_id)
        .ok_or_else(|| not_found(format_args!("passive node {node_id}")))?;
    let tattoo = node_tattoos(&bundle.data.tattoos, tree, node)
        .into_iter()
        .find(|tattoo| tattoo.name == name)
        .ok_or_else(|| {
            AppError::InvalidInput(format!(
                "node {node_id} does not accept the tattoo '{name}'"
            ))
        })?;
    Ok(NodeOverride {
        node_id,
        name: Some(tattoo.name.clone()),
        icon: Some(tattoo.icon.clone()),
        active_effect_image: Some(tattoo.active_effect_image.clone()),
        lines: tattoo.stats.clone(),
        unmodelled: Unmodelled::default(),
    })
}

/// Replaces the tattoo of `node_id`. Upstream saves the overrides by node ID.
fn apply_tattoo(spec: &mut TreeSpec, node_id: u32, tattoo: Option<NodeOverride>) {
    spec.overrides.retain(|entry| entry.node_id != node_id);
    spec.overrides.extend(tattoo);
    spec.overrides.sort_by_key(|entry| entry.node_id);
}

pub(super) fn spec_of(doc: &mut BuildDocument) -> Result<&mut TreeSpec, AppError> {
    active_spec_mut(doc).ok_or_else(|| not_found("passive tree spec"))
}

impl AppState {
    /// Puts the tattoo or runegraft named `tattoo` on a node of the active spec, or removes the
    /// one that the node has. The node does not have to be allocated.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// build has no passive spec, or the node does not accept the tattoo.
    pub fn set_node_tattoo(&mut self, node_id: u32, tattoo: Option<&str>) -> Result<(), AppError> {
        self.recorded(|state| {
            let entry = match tattoo {
                Some(name) => {
                    let (_, bundle, tree) = preview_bundle_and_tree(state, 0)?;
                    Some(tattoo_override(bundle, tree, node_id, name)?)
                }
                None => None,
            };
            apply_tattoo(spec_of(state.active_build_mut()?)?, node_id, entry);
            Ok(())
        })
    }

    /// Computes non-mutating stat deltas for [`AppState::set_node_tattoo`].
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// build has no passive spec, or the node does not accept the tattoo.
    pub fn preview_node_tattoo(
        &self,
        node_id: u32,
        tattoo: &str,
    ) -> Result<NodeDiffPreview, AppError> {
        let (doc, bundle, tree) = preview_bundle_and_tree(self, 0)?;
        let entry = tattoo_override(bundle, tree, node_id, tattoo)?;
        let allocated = active_spec(doc).is_some_and(|spec| spec.nodes.contains(&node_id));
        let before = self.evaluate_cached_output(doc, bundle)?;
        let mut preview_doc = doc.clone();
        apply_tattoo(spec_of(&mut preview_doc)?, node_id, Some(entry));
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(
            node_id,
            allocated,
            Vec::new(),
            &bundle.display,
            (&before, &after),
        ))
    }

    /// Removes every tattoo and runegraft of the active spec.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the build has no passive spec.
    pub fn remove_all_tattoos(&mut self) -> Result<(), AppError> {
        self.recorded(|state| {
            spec_of(state.active_build_mut()?)?.overrides.clear();
            Ok(())
        })
    }
}
