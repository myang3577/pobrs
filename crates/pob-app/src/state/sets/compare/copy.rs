//! "Copy tree", "Copy and use", item copies, and "Copy Config from Compare Build" of upstream
//! `CompareTab.lua`.

use pob_core::build_xml::{BuildDocument, ConfigInput, RawItem};

use super::super::push_tree_spec;
use crate::evaluate::active_spec;
use crate::state::config::active_config_set_mut;
use crate::state::edit::{active_spec_mut, not_found};
use crate::state::items::{active_item_set_ref, assign_item_slot, next_item_id};
use crate::{AppError, AppState};

/// Where an item of the compared build is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparedItemPlace {
    /// An equipment slot of the active item set, for example `Ring 1`.
    Slot(String),
    /// A jewel socket of the active tree spec, by node ID.
    Socket(u32),
}

/// The item of the compared build at `place`.
pub(super) fn compared_item<'a>(
    doc: &'a BuildDocument,
    place: &ComparedItemPlace,
) -> Option<&'a RawItem> {
    let item_id = match place {
        ComparedItemPlace::Slot(slot) => active_item_set_ref(doc)?
            .slots
            .iter()
            .find(|assignment| assignment.name == *slot)
            .map(|assignment| assignment.item_id),
        ComparedItemPlace::Socket(node) => active_spec(doc)?.sockets.get(node).copied(),
    }?;
    doc.items
        .iter()
        .find(|item| item.id == item_id && item_id != 0)
}

impl AppState {
    /// Copies the active tree spec of the compared build at `index` to the end of the specs of
    /// the active build, titled `<title> (Compared)`. `activate` also makes it the active spec.
    /// Like upstream, the copy has no jewels, because their items belong to the compared build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or there is no compared build at `index`.
    pub fn copy_compared_spec(&mut self, index: usize, activate: bool) -> Result<(), AppError> {
        let source = active_spec(self.compared_build(index)?.active_build_ref()?)
            .cloned()
            .ok_or_else(|| not_found("passive tree spec"))?;
        let title = source
            .title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .unwrap_or("Default");
        let mut spec = source.clone();
        spec.title = Some(format!("{title} (Compared)"));
        spec.sockets.clear();
        self.recorded(|state| push_tree_spec(state, spec, activate).map(|_| ()))
    }

    /// Adds a copy of the item at `place` of the compared build at `index` to the items of the
    /// active build. `equip` also puts it in the same slot or jewel socket of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, there is no compared build at `index`, or the
    /// compared build has no item at `place`.
    pub fn copy_compared_item(
        &mut self,
        index: usize,
        place: &ComparedItemPlace,
        equip: bool,
    ) -> Result<(), AppError> {
        let compared = self.compared_build(index)?.active_build_ref()?;
        let item = compared_item(compared, place)
            .cloned()
            .ok_or_else(|| not_found("item of the compared build"))?;
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let id = next_item_id(doc);
            doc.items.push(RawItem { id, ..item });
            if !equip {
                return Ok(());
            }
            match place {
                ComparedItemPlace::Slot(slot) => assign_item_slot(doc, slot, id),
                ComparedItemPlace::Socket(node) => {
                    let spec = active_spec_mut(doc).ok_or_else(|| not_found("tree spec"))?;
                    spec.sockets.insert(*node, id);
                }
            }
            Ok(())
        })
    }

    /// Copies every config input of the active config set of the compared build at `index` to
    /// the active config set of the active build. Inputs that only the active build has stay.
    /// Custom modifiers of the compared build replace those of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or there is no compared build at `index`.
    pub fn copy_compared_config(&mut self, index: usize) -> Result<(), AppError> {
        let compared = self.compared_build(index)?.active_build_ref()?;
        let set = compared
            .config_sets
            .iter()
            .find(|set| set.id == compared.active_config_set)
            .or_else(|| compared.config_sets.first());
        let (inputs, blocks) = set.map_or_else(
            || (Vec::new(), Vec::new()),
            |set| (set.inputs.clone(), set.custom_modifier_blocks.clone()),
        );
        self.recorded(|state| {
            let set = active_config_set_mut(state.active_build_mut()?);
            for input in inputs {
                set_input(&mut set.inputs, input);
            }
            if !blocks.is_empty() {
                set.custom_modifier_blocks = blocks;
            }
            Ok(())
        })
    }
}

/// Replaces the input of the same name, or adds it.
fn set_input(inputs: &mut Vec<ConfigInput>, input: ConfigInput) {
    match inputs
        .iter_mut()
        .find(|existing| existing.name() == input.name())
    {
        Some(existing) => *existing = input,
        None => inputs.push(input),
    }
}
