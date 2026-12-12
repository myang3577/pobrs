//! Edits of the notes and of the setting that the build planner file reads: the note editors of
//! item slots, gems, and passive nodes (`ItemSlotControl.lua:43-56`, `GemSelectControl.lua:796`,
//! and `PassiveTreeView.lua:577`), and the check box of generated item text (`ImportTab.lua:385`).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SlotAssignment, Unmodelled};
use pob_poe2::calc::build_planner_item_text;
use serde::{Deserialize, Serialize};

use super::content::INVENTORY_SLOTS;
use super::notes::{
    gem_note, node_note, set_gem_note, set_generated_item_text, set_node_note, set_slot_note,
    slot_note,
};
use crate::evaluate::active_spec_index;
use crate::{AppError, AppState};

/// What a note of the build planner belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlannerNoteTarget {
    /// A gem of a group of the active skill set.
    Gem {
        /// Index of the group.
        group_index: usize,
        /// Index of the gem in the group.
        gem_index: usize,
    },
    /// An item slot of the active item set that the game inventory has.
    Slot {
        /// Name of the slot, for example `Helmet`.
        slot: String,
    },
    /// A passive node of the active tree spec.
    Node {
        /// ID of the node.
        node_id: u32,
    },
}

/// A note of the build planner, as its editor shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannerNote {
    /// Text of the note. Empty when there is none.
    pub note: String,
    /// Generated text of the item in the slot, which the editor can insert. `None` for other
    /// targets and for an empty slot.
    pub generated_text: Option<String>,
}

fn not_found(what: &str) -> AppError {
    AppError::NotFound(what.to_owned())
}

fn active_index<T>(items: &[T], is_active: impl Fn(&T) -> bool) -> usize {
    items.iter().position(is_active).unwrap_or(0)
}

/// The slot of the active item set. A slot of the game inventory that the set does not have yet
/// is added empty.
fn slot_mut<'a>(
    doc: &'a mut BuildDocument,
    name: &str,
) -> Result<&'a mut SlotAssignment, AppError> {
    if !INVENTORY_SLOTS.iter().any(|(slot, _, _)| *slot == name) {
        return Err(AppError::InvalidInput(format!(
            "the build planner has no item slot {name}"
        )));
    }
    let active = doc.active_item_set;
    let index = active_index(&doc.item_sets, |set| set.id == active);
    let set = doc
        .item_sets
        .get_mut(index)
        .ok_or_else(|| not_found("item set"))?;
    let position = set.slots.iter().position(|slot| slot.name == name);
    let position = position.unwrap_or_else(|| {
        set.slots.push(SlotAssignment {
            name: name.to_owned(),
            item_id: 0,
            active: false,
            unmodelled: Unmodelled::default(),
        });
        set.slots.len() - 1
    });
    Ok(&mut set.slots[position])
}

fn check_poe2(doc: &BuildDocument) -> Result<(), AppError> {
    if doc.game == Game::Poe2 {
        Ok(())
    } else {
        Err(AppError::InvalidInput(
            "only Path of Exile 2 builds have build planner notes".to_owned(),
        ))
    }
}

impl AppState {
    /// The note of `target`, with the generated text of the item in a slot.
    ///
    /// # Errors
    ///
    /// Returns an error when no build is active, the build is not a `PoE` 2 build, or the target
    /// does not exist.
    pub fn build_planner_note(&self, target: &PlannerNoteTarget) -> Result<PlannerNote, AppError> {
        let doc = self.active_build_ref()?;
        check_poe2(doc)?;
        let mut generated_text = None;
        let note = match target {
            PlannerNoteTarget::Gem {
                group_index,
                gem_index,
            } => {
                let sets = &doc.skill_sets;
                let set = sets.get(active_index(sets, |set| set.id == doc.active_skill_set));
                let gem = set
                    .and_then(|set| set.groups.get(*group_index))
                    .and_then(|group| group.gems.get(*gem_index))
                    .ok_or_else(|| not_found("gem"))?;
                gem_note(gem)
            }
            PlannerNoteTarget::Slot { slot } => {
                let sets = &doc.item_sets;
                let set = sets.get(active_index(sets, |set| set.id == doc.active_item_set));
                let slot = set.and_then(|set| set.slots.iter().find(|s| &s.name == slot));
                let item = slot
                    .filter(|slot| slot.item_id != 0)
                    .and_then(|slot| doc.items.iter().find(|item| item.id == slot.item_id));
                if let (Some(item), Some(bundle)) = (item, self.bundle(Game::Poe2)) {
                    generated_text = Some(build_planner_item_text(item, &bundle.data));
                }
                slot.and_then(slot_note)
            }
            PlannerNoteTarget::Node { node_id } => {
                let spec = active_spec_index(doc).and_then(|index| doc.specs.get(index));
                spec.and_then(|spec| node_note(spec, *node_id))
            }
        };
        Ok(PlannerNote {
            note: note.unwrap_or_default().to_owned(),
            generated_text,
        })
    }

    /// Sets the note of `target`. An empty note removes it.
    ///
    /// # Errors
    ///
    /// Returns an error when no build is active, the build is not a `PoE` 2 build, or the target
    /// does not exist.
    pub fn set_build_planner_note(
        &mut self,
        target: &PlannerNoteTarget,
        note: String,
    ) -> Result<(), AppError> {
        check_poe2(self.active_build_ref()?)?;
        let note = Some(note).filter(|note| !note.is_empty());
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            match target {
                PlannerNoteTarget::Gem {
                    group_index,
                    gem_index,
                } => {
                    let active = doc.active_skill_set;
                    let index = active_index(&doc.skill_sets, |set| set.id == active);
                    let gem = doc
                        .skill_sets
                        .get_mut(index)
                        .and_then(|set| set.groups.get_mut(*group_index))
                        .and_then(|group| group.gems.get_mut(*gem_index))
                        .ok_or_else(|| not_found("gem"))?;
                    set_gem_note(gem, note);
                }
                PlannerNoteTarget::Slot { slot } => set_slot_note(slot_mut(doc, slot)?, note),
                PlannerNoteTarget::Node { node_id } => {
                    let index = active_spec_index(doc).ok_or_else(|| not_found("tree spec"))?;
                    set_node_note(&mut doc.specs[index], *node_id, note);
                }
            }
            Ok(())
        })
    }

    /// Sets whether an item slot without a note gets generated item text. The build keeps the
    /// setting.
    ///
    /// # Errors
    ///
    /// Returns an error when no build is active or the build is not a `PoE` 2 build.
    pub fn set_build_planner_generated_item_text(&mut self, on: bool) -> Result<(), AppError> {
        check_poe2(self.active_build_ref()?)?;
        self.recorded(|state| {
            set_generated_item_text(state.active_build_mut()?, on);
            Ok(())
        })
    }
}
