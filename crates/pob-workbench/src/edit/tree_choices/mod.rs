//! The choices that the user makes on passive tree nodes.

#[cfg(test)]
mod jewels_tests;
#[cfg(test)]
mod tests;

use crate::WorkbenchError;

use pob_app::{ClassChange, NodeDiffPreview, PassiveAttribute};
use serde::Deserialize;

use crate::{BuildView, Workbench};

/// A choice on the active passive tree.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TreeChoice {
    /// Effect of an allocated mastery. `None` clears it.
    Mastery {
        /// Passive node ID.
        node_id: u32,
        /// ID of the effect to select. `None` clears the selected effect.
        effect_id: Option<u32>,
    },
    /// Jewel in an allocated socket. `None` empties it.
    Jewel {
        /// Passive node ID.
        node_id: u32,
        /// Item ID to socket. `None` clears the socket.
        item_id: Option<u32>,
    },
    /// Attribute that newly allocated attribute nodes give (`PoE` 2).
    PathAttribute {
        /// Attribute that the passive grants.
        attribute: PassiveAttribute,
    },
    /// Attribute of an allocated attribute node (`PoE` 2).
    NodeAttribute {
        /// Passive node ID.
        node_id: u32,
        /// Attribute that the passive grants.
        attribute: PassiveAttribute,
    },
    /// Variant of a multiple-choice variant node (`PoE` 2). An unallocated node is allocated
    /// with the nodes of `path` in the allocation mode `weapon_set`.
    NodeVariant {
        /// Passive node ID.
        node_id: u32,
        /// ID of the effect to select.
        effect_id: u32,
        /// Path of passive node IDs to allocate.
        path: Vec<u32>,
        /// Weapon set for the allocation.
        weapon_set: u32,
    },
    /// Tattoo or runegraft of a node (`PoE` 1). `None` removes it.
    Tattoo {
        /// Passive node ID.
        node_id: u32,
        /// Tattoo name. `None` removes the tattoo.
        name: Option<String>,
    },
    /// Removes every tattoo and runegraft (`PoE` 1).
    RemoveAllTattoos,
    /// Author note of a node (`PoE` 2). Blank text removes it.
    NodeNote {
        /// Passive node ID.
        node_id: u32,
        /// Note to show on the passive node.
        text: String,
    },
    /// Class and ascendancy.
    Class {
        /// Name of the character class.
        class_name: String,
        /// Name of the ascendancy to select.
        ascendancy_name: Option<String>,
        /// Whether to first allocate a path that keeps the allocated nodes linked.
        connect: bool,
        /// Ascendancy node to allocate afterwards.
        node_id: Option<u32>,
    },
    /// Secondary ascendancy (`PoE` 1 bloodline). `0` for none.
    SecondaryAscendancy {
        /// ID of the selected entry.
        id: u32,
        /// Bloodline node to allocate afterwards.
        node_id: Option<u32>,
    },
}

/// A choice whose stat change the UI shows before the user makes it.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TreeChoicePreview {
    /// Effect of a mastery.
    Mastery {
        /// Passive node ID.
        node_id: u32,
        /// ID of the effect to select.
        effect_id: u32,
    },
}

impl Workbench {
    /// Applies a choice on the active passive tree.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn make_tree_choice(&self, choice: &TreeChoice) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| match *choice {
            TreeChoice::Mastery { node_id, effect_id } => {
                state.set_mastery_effect(node_id, effect_id)
            }
            TreeChoice::Jewel { node_id, item_id } => state.set_tree_jewel(node_id, item_id),
            TreeChoice::PathAttribute { attribute } => {
                state.set_path_attribute(attribute);
                Ok(())
            }
            TreeChoice::NodeAttribute { node_id, attribute } => {
                state.set_node_attribute(node_id, attribute)
            }
            TreeChoice::NodeVariant {
                node_id,
                effect_id,
                ref path,
                weapon_set,
            } => state.set_node_variant(node_id, effect_id, path, weapon_set),
            TreeChoice::Tattoo { node_id, ref name } => {
                state.set_node_tattoo(node_id, name.as_deref())
            }
            TreeChoice::RemoveAllTattoos => state.remove_all_tattoos(),
            TreeChoice::NodeNote { node_id, ref text } => state.set_node_note(node_id, text),
            TreeChoice::Class {
                ref class_name,
                ref ascendancy_name,
                connect,
                node_id,
            } => state.change_class(&ClassChange {
                class_name,
                ascendancy_name: ascendancy_name.as_deref(),
                connect,
                node_id,
            }),
            TreeChoice::SecondaryAscendancy { id, node_id } => {
                state.select_secondary_ascendancy(id, node_id)
            }
        })
    }

    /// Calculates the stat changes from a proposed passive tree choice.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_tree_choice(
        &self,
        choice: &TreeChoicePreview,
    ) -> Result<NodeDiffPreview, WorkbenchError> {
        let state = self.lock()?;
        match *choice {
            TreeChoicePreview::Mastery { node_id, effect_id } => {
                state.preview_mastery_effect(node_id, effect_id)
            }
        }
        .map_err(WorkbenchError::from)
    }
}
