//! Attribute choices of `PoE` 2 `+N to any Attribute` passive nodes.

use pob_core::build_xml::{AttributeOverride, TreeSpec};
use pob_data_gen::tree::{PassiveTreeData, TreeNode};
use serde::{Deserialize, Serialize};

use crate::state::edit::{active_spec_mut, not_found};
use crate::{AppError, AppState};

/// Text of the stat line of a `PoE` 2 node whose attribute the user chooses.
const ANY_ATTRIBUTE: &str = "to any Attribute";

/// Attribute that a `PoE` 2 `+N to any Attribute` node gives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassiveAttribute {
    /// Strength. New nodes give it until the user chooses another attribute, as in upstream.
    #[default]
    Strength,
    /// Dexterity.
    Dexterity,
    /// Intelligence.
    Intelligence,
}

impl PassiveAttribute {
    /// Display name, which is also the name of a node that gives the attribute.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Strength => "Strength",
            Self::Dexterity => "Dexterity",
            Self::Intelligence => "Intelligence",
        }
    }

    /// The attribute that the override lists of `spec` choose for `node_id`.
    #[must_use]
    pub fn chosen(spec: &TreeSpec, node_id: u32) -> Option<Self> {
        spec.attribute_overrides.iter().find_map(|entry| {
            [Self::Strength, Self::Dexterity, Self::Intelligence]
                .into_iter()
                .find(|attribute| attribute.ids(entry).contains(&node_id))
        })
    }

    const fn ids(self, entry: &AttributeOverride) -> &Vec<u32> {
        match self {
            Self::Strength => &entry.str_nodes,
            Self::Dexterity => &entry.dex_nodes,
            Self::Intelligence => &entry.int_nodes,
        }
    }

    const fn ids_mut(self, entry: &mut AttributeOverride) -> &mut Vec<u32> {
        match self {
            Self::Strength => &mut entry.str_nodes,
            Self::Dexterity => &mut entry.dex_nodes,
            Self::Intelligence => &mut entry.int_nodes,
        }
    }
}

/// Whether the user chooses the attribute of `node`.
#[must_use]
pub fn is_attribute_node(node: &TreeNode) -> bool {
    node.stats.iter().any(|line| line.contains(ANY_ATTRIBUTE))
}

/// Removes the attribute choices of `ids`, and the override lists that this makes empty.
pub(in crate::state::passive) fn clear_attributes(spec: &mut TreeSpec, ids: &[u32]) {
    for entry in &mut spec.attribute_overrides {
        for nodes in [
            &mut entry.str_nodes,
            &mut entry.dex_nodes,
            &mut entry.int_nodes,
        ] {
            nodes.retain(|id| !ids.contains(id));
        }
    }
    spec.attribute_overrides
        .retain(|entry| *entry != AttributeOverride::default());
}

/// Makes the attribute nodes among `ids` give `attribute`.
pub(in crate::state::passive) fn choose_attribute(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    ids: &[u32],
    attribute: PassiveAttribute,
) {
    let Some(tree) = tree else {
        return;
    };
    let chosen: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|&id| tree.node(id).is_some_and(is_attribute_node))
        .collect();
    assign_attribute(spec, &chosen, attribute);
}

/// Like upstream, a spec has one `<AttributeOverride>` with sorted node lists.
fn assign_attribute(spec: &mut TreeSpec, attribute_nodes: &[u32], attribute: PassiveAttribute) {
    if attribute_nodes.is_empty() {
        return;
    }
    clear_attributes(spec, attribute_nodes);
    if spec.attribute_overrides.is_empty() {
        spec.attribute_overrides.push(AttributeOverride::default());
    }
    if let Some(entry) = spec.attribute_overrides.first_mut() {
        let nodes = attribute.ids_mut(entry);
        nodes.extend(attribute_nodes);
        nodes.sort_unstable();
        nodes.dedup();
    }
}

impl AppState {
    /// The attribute that newly allocated `PoE` 2 attribute nodes give: the last attribute that
    /// the user chose in this build.
    #[must_use]
    pub const fn path_attribute(&self) -> PassiveAttribute {
        self.path_attribute
    }

    /// Sets the attribute that newly allocated `PoE` 2 attribute nodes give. The build does not
    /// change.
    pub const fn set_path_attribute(&mut self, attribute: PassiveAttribute) {
        self.path_attribute = attribute;
    }

    /// Makes an allocated `PoE` 2 attribute node give `attribute`, and newly allocated ones too.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// build has no passive spec, or the node is not an allocated attribute node.
    pub fn set_node_attribute(
        &mut self,
        node_id: u32,
        attribute: PassiveAttribute,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let tree = state
                .active_tree()?
                .ok_or(AppError::BundleNotLoaded(game))?;
            if !tree.node(node_id).is_some_and(is_attribute_node) {
                return Err(AppError::InvalidInput(format!(
                    "node {node_id} is not an attribute node"
                )));
            }
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            if !spec.nodes.contains(&node_id) {
                return Err(AppError::InvalidInput(format!(
                    "attribute node {node_id} is not allocated"
                )));
            }
            assign_attribute(spec, &[node_id], attribute);
            Ok(())
        })?;
        self.path_attribute = attribute;
        Ok(())
    }
}
