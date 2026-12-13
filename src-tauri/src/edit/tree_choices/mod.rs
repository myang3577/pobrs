//! Tauri commands for the choices that the user makes on passive tree nodes.

#[cfg(test)]
mod jewels_tests;
#[cfg(test)]
mod tests;

use pob_app::{ClassChange, NodeDiffPreview, PassiveAttribute};
use serde::Deserialize;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// A choice on the active passive tree.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum TreeChoice {
    /// Effect of an allocated mastery. `None` clears it.
    Mastery {
        node_id: u32,
        effect_id: Option<u32>,
    },
    /// Jewel in an allocated socket. `None` empties it.
    Jewel { node_id: u32, item_id: Option<u32> },
    /// Attribute that newly allocated attribute nodes give (`PoE` 2).
    PathAttribute { attribute: PassiveAttribute },
    /// Attribute of an allocated attribute node (`PoE` 2).
    NodeAttribute {
        node_id: u32,
        attribute: PassiveAttribute,
    },
    /// Variant of a multiple-choice variant node (`PoE` 2). An unallocated node is allocated
    /// with the nodes of `path` in the allocation mode `weapon_set`.
    NodeVariant {
        node_id: u32,
        effect_id: u32,
        path: Vec<u32>,
        weapon_set: u32,
    },
    /// Tattoo or runegraft of a node (`PoE` 1). `None` removes it.
    Tattoo { node_id: u32, name: Option<String> },
    /// Removes every tattoo and runegraft (`PoE` 1).
    RemoveAllTattoos,
    /// Author note of a node (`PoE` 2). Blank text removes it.
    NodeNote { node_id: u32, text: String },
    /// Class and ascendancy.
    Class {
        class_name: String,
        ascendancy_name: Option<String>,
        /// Whether to first allocate a path that keeps the allocated nodes linked.
        connect: bool,
        /// Ascendancy node to allocate afterwards.
        node_id: Option<u32>,
    },
    /// Secondary ascendancy (`PoE` 1 bloodline). `0` for none.
    SecondaryAscendancy {
        id: u32,
        /// Bloodline node to allocate afterwards.
        node_id: Option<u32>,
    },
}

/// A choice whose stat change the UI shows before the user makes it.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum TreeChoicePreview {
    /// Effect of a mastery.
    Mastery { node_id: u32, effect_id: u32 },
    /// Tattoo or runegraft of a node.
    Tattoo { node_id: u32, name: String },
}

impl DesktopState {
    pub(crate) fn make_tree_choice(&self, choice: &TreeChoice) -> Result<BuildView, String> {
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

    pub(crate) fn preview_tree_choice(
        &self,
        choice: &TreeChoicePreview,
    ) -> Result<NodeDiffPreview, String> {
        let state = self.lock()?;
        match *choice {
            TreeChoicePreview::Mastery { node_id, effect_id } => {
                state.preview_mastery_effect(node_id, effect_id)
            }
            TreeChoicePreview::Tattoo { node_id, ref name } => {
                state.preview_node_tattoo(node_id, name)
            }
        }
        .map_err(|err| err.to_string())
    }
}

#[tauri::command]
pub(crate) async fn make_tree_choice(
    choice: TreeChoice,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.make_tree_choice(&choice)).await
}

#[tauri::command]
pub(crate) async fn preview_tree_choice(
    choice: TreeChoicePreview,
    state: State<'_, DesktopState>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| desktop.preview_tree_choice(&choice)).await
}
