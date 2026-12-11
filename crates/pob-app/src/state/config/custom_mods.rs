//! Multi-block custom modifier edits on the active config set.

use std::collections::{HashMap, VecDeque};

use pob_core::build_xml::{CustomModifierBlock, Unmodelled};
use serde::Deserialize;

use super::{CUSTOM_MODS_INPUT, active_config_set_mut, existing_active_config_set_mut};
use crate::AppError;
use crate::state::AppState;

/// A custom modifier block as the UI edits it. It has no unmodelled XML data: an edit keeps the
/// data of the old block.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CustomModifierInput {
    /// Block title.
    pub title: String,
    /// Whether calculations use the block.
    pub enabled: bool,
    /// Modifier lines, separated by newlines.
    pub text: String,
}

impl AppState {
    /// Replaces the custom modifier blocks of the active config set and clears any legacy
    /// `customMods` input so calculations read the blocks via `effective_custom_mods`.
    ///
    /// A block keeps the unmodelled data of an old block. See `docs/architecture.md`.
    ///
    /// An unchanged block list with no legacy `customMods` input records no undo history entry.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_custom_modifier_blocks(
        &mut self,
        blocks: Vec<CustomModifierInput>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            if blocks.is_empty() {
                if let Some(set) = existing_active_config_set_mut(doc) {
                    set.custom_modifier_blocks.clear();
                    set.inputs.retain(|input| input.name() != CUSTOM_MODS_INPUT);
                }
                return Ok(());
            }
            let set = active_config_set_mut(doc);
            set.custom_modifier_blocks =
                merge_blocks(std::mem::take(&mut set.custom_modifier_blocks), blocks);
            set.inputs.retain(|input| input.name() != CUSTOM_MODS_INPUT);
            Ok(())
        })
    }
}

/// Builds the new blocks and moves the unmodelled data of each old block to one new block at
/// most. The title decides first, then the position.
fn merge_blocks(
    old: Vec<CustomModifierBlock>,
    new: Vec<CustomModifierInput>,
) -> Vec<CustomModifierBlock> {
    let mut by_title: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (index, block) in old.iter().enumerate() {
        by_title
            .entry(block.title.clone())
            .or_default()
            .push_back(index);
    }
    let mut source: Vec<Option<usize>> = new
        .iter()
        .map(|block| by_title.get_mut(&block.title)?.pop_front())
        .collect();
    let mut taken = vec![false; old.len()];
    for index in source.iter().flatten() {
        taken[*index] = true;
    }
    for (position, slot) in source.iter_mut().enumerate() {
        if slot.is_none() && taken.get(position) == Some(&false) {
            taken[position] = true;
            *slot = Some(position);
        }
    }
    let mut old: Vec<Unmodelled> = old.into_iter().map(|block| block.unmodelled).collect();
    new.into_iter()
        .zip(source)
        .map(|(block, source)| CustomModifierBlock {
            title: block.title,
            enabled: block.enabled,
            text: block.text,
            unmodelled: source.map_or_default(|index| std::mem::take(&mut old[index])),
        })
        .collect()
}
