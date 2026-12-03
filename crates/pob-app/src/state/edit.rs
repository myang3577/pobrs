//! Edits of the active build and its export.

use pob_core::build_xml::{
    BuildDocument, ConfigInput, ConfigSet, CustomModifierBlock, GemSpec, ItemSet, RawItem,
    SkillGroup, SkillSet, SlotAssignment, TreeSpec,
};
use pob_core::codec::encode_share_code;

use super::AppState;
use super::passive_path::toggled_spec;
use crate::evaluate::{active_spec, diff_outputs};
use crate::export::build_to_xml;
use crate::{AppError, NodeDiffPreview, evaluate_build};

/// The config input that holds the custom modifier lines.
const CUSTOM_MODS_INPUT: &str = "customMods";

/// The active spec. Spec IDs are 1-based positions. An unknown ID selects the first spec.
pub(super) fn active_spec_mut(doc: &mut BuildDocument) -> Option<&mut TreeSpec> {
    let index = usize::try_from(doc.active_spec.saturating_sub(1))
        .ok()
        .filter(|&index| index < doc.specs.len())
        .unwrap_or(0);
    doc.specs.get_mut(index)
}

/// The active skill set. An unknown ID selects the first set.
fn active_skill_set_mut(doc: &mut BuildDocument) -> Option<&mut SkillSet> {
    let index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    doc.skill_sets.get_mut(index)
}

/// A skill group of the active skill set.
fn skill_group_mut(
    doc: &mut BuildDocument,
    group_index: usize,
) -> Result<&mut SkillGroup, AppError> {
    active_skill_set_mut(doc)
        .and_then(|set| set.groups.get_mut(group_index))
        .ok_or_else(|| not_found(format_args!("skill group {group_index}")))
}

/// The active skill set, creating an empty one if the build has none.
fn ensure_active_skill_set_mut(doc: &mut BuildDocument) -> &mut SkillSet {
    if doc.skill_sets.is_empty() {
        doc.skill_sets.push(SkillSet {
            id: doc.active_skill_set,
            title: None,
            groups: Vec::new(),
        });
    }
    let index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    &mut doc.skill_sets[index]
}

/// The active item set, creating an empty one if the build has none.
fn ensure_active_item_set_mut(doc: &mut BuildDocument) -> &mut ItemSet {
    if doc.item_sets.is_empty() {
        doc.item_sets.push(ItemSet {
            id: doc.active_item_set,
            title: None,
            use_second_weapon_set: false,
            slots: Vec::new(),
        });
    }
    let index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set)
        .unwrap_or(0);
    &mut doc.item_sets[index]
}

/// The active item set, if present.
fn active_item_set_mut(doc: &mut BuildDocument) -> Option<&mut ItemSet> {
    let index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set)
        .unwrap_or(0);
    doc.item_sets.get_mut(index)
}

/// The active config set. It creates an empty set when the build has none.
fn active_config_set_mut(doc: &mut BuildDocument) -> &mut ConfigSet {
    if doc.config_sets.is_empty() {
        doc.config_sets.push(ConfigSet {
            id: doc.active_config_set,
            title: None,
            inputs: Vec::new(),
            placeholders: Vec::new(),
            custom_modifier_blocks: Vec::new(),
        });
    }
    let index = doc
        .config_sets
        .iter()
        .position(|set| set.id == doc.active_config_set)
        .unwrap_or(0);
    &mut doc.config_sets[index]
}

pub(super) fn not_found(what: impl std::fmt::Display) -> AppError {
    AppError::NotFound(what.to_string())
}

pub(super) fn trim_non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

fn validate_slot_and_text<'a>(
    slot: &'a str,
    raw_text: &'a str,
) -> Result<(&'a str, &'a str), AppError> {
    let trimmed_slot = slot.trim();
    let trimmed_text = raw_text.trim();
    if trimmed_slot.is_empty() {
        return Err(AppError::InvalidInput("item slot is empty".to_owned()));
    }
    if trimmed_text.is_empty() {
        return Err(AppError::InvalidInput("item text is empty".to_owned()));
    }
    Ok((trimmed_slot, trimmed_text))
}

impl AppState {
    pub(super) fn active_build_mut(&mut self) -> Result<&mut BuildDocument, AppError> {
        self.build
            .as_mut()
            .map(|(doc, _)| doc)
            .ok_or(AppError::NoActiveBuild)
    }

    pub(super) fn active_build_ref(&self) -> Result<&BuildDocument, AppError> {
        self.active_build().ok_or(AppError::NoActiveBuild)
    }

    pub(super) fn validate_node_exists(
        &self,
        doc: &BuildDocument,
        node_id: u32,
    ) -> Result<(), AppError> {
        let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
        if let Some(bundle) = self.bundle(doc.game)
            && bundle
                .tree_for_version(spec_version)
                .node(node_id)
                .is_none()
        {
            return Err(not_found(format_args!("passive node {node_id}")));
        }
        Ok(())
    }

    /// Allocates a passive node of the active spec, or unallocates it. Returns the new state.
    ///
    /// Unallocating a node also unallocates the nodes that lose their link to the class start,
    /// and the effects of masteries among them. The class start cannot be unallocated. The
    /// allocation of a node does not check connectivity.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, loaded game
    /// data has no node with this ID, or the node is a class start.
    pub fn toggle_passive_node(&mut self, node_id: u32) -> Result<bool, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            state.validate_node_exists(doc, node_id)?;
            let (spec, allocated) = toggled_spec(state, doc, node_id)?;
            *active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))? = spec;
            Ok(allocated)
        })
    }

    /// Computes non-mutating stat deltas for toggling one passive node.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, no game data is loaded for the build's game,
    /// the build has no passive spec, or the node ID is unknown.
    pub fn preview_node_toggle(&self, node_id: u32) -> Result<NodeDiffPreview, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        self.validate_node_exists(doc, node_id)?;
        let before = evaluate_build(doc, bundle)?;
        let (spec, allocated) = toggled_spec(self, doc, node_id)?;
        let mut preview_doc = doc.clone();
        *active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))? = spec;
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(node_id, allocated, &before, &after))
    }

    /// Sets the 1-based main socket group of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the index is 0, or the group does not exist.
    pub fn set_main_socket_group(&mut self, main_socket_group: u32) -> Result<(), AppError> {
        self.recorded(|state| {
            let index = usize::try_from(main_socket_group)
                .ok()
                .and_then(|v| v.checked_sub(1))
                .ok_or_else(|| {
                    AppError::InvalidInput("main socket group must be at least 1".to_owned())
                })?;
            let doc = state.active_build_mut()?;
            let has_group = active_skill_set_mut(doc).is_some_and(|set| index < set.groups.len());
            if !has_group {
                return Err(not_found(format_args!("skill group {index}")));
            }
            doc.meta.main_socket_group = main_socket_group;
            Ok(())
        })
    }

    /// Adds a custom item from raw text and equips it into `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `slot` or `raw_text` is empty.
    pub fn equip_custom_item(&mut self, slot: &str, raw_text: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let (trimmed_slot, trimmed_text) = validate_slot_and_text(slot, raw_text)?;
            let doc = state.active_build_mut()?;
            let next_id = doc
                .items
                .iter()
                .map(|item| item.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            doc.items.push(RawItem {
                id: next_id,
                variant: None,
                variant_alt: None,
                variant_alt2: None,
                variant_alt3: None,
                variant_alt4: None,
                variant_alt5: None,
                text: trimmed_text.to_owned(),
                mod_ranges: Vec::new(),
            });
            let set = ensure_active_item_set_mut(doc);
            if let Some(existing) = set.slots.iter_mut().find(|s| s.name == trimmed_slot) {
                existing.item_id = next_id;
                existing.active = true;
            } else {
                set.slots.push(SlotAssignment {
                    name: trimmed_slot.to_owned(),
                    item_id: next_id,
                    active: true,
                });
            }
            Ok(())
        })
    }

    /// Updates the raw text of the item currently equipped in `slot` in place.
    ///
    /// Preserves the item's `id`, `variant`, `variant_alt*`, and `mod_ranges`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `slot` or `raw_text` is empty, or no item is
    /// equipped in `slot`.
    pub fn update_item_text(&mut self, slot: &str, raw_text: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let (trimmed_slot, trimmed_text) = validate_slot_and_text(slot, raw_text)?;
            let doc = state.active_build_mut()?;
            let item_id = active_item_set_mut(doc)
                .and_then(|set| set.slots.iter().find(|s| s.name == trimmed_slot))
                .map(|s| s.item_id)
                .filter(|&id| id != 0)
                .ok_or_else(|| not_found(format_args!("equipped item in slot {trimmed_slot}")))?;
            let item = doc
                .items
                .iter_mut()
                .find(|item| item.id == item_id)
                .ok_or_else(|| not_found(format_args!("item {item_id}")))?;
            trimmed_text.clone_into(&mut item.text);
            Ok(())
        })
    }

    /// Clears `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `slot` is empty, or the slot does not exist.
    pub fn unequip_slot(&mut self, slot: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed = slot.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("item slot is empty".to_owned()));
            }
            let assignment = active_item_set_mut(state.active_build_mut()?)
                .and_then(|set| set.slots.iter_mut().find(|s| s.name == trimmed))
                .ok_or_else(|| not_found(format_args!("item slot {trimmed}")))?;
            assignment.item_id = 0;
            assignment.active = false;
            Ok(())
        })
    }

    /// Appends a new enabled skill group to the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn add_skill_group(
        &mut self,
        label: Option<String>,
        slot: Option<String>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let set = ensure_active_skill_set_mut(state.active_build_mut()?);
            set.groups.push(SkillGroup {
                slot: trim_non_empty(slot),
                enabled: true,
                label: trim_non_empty(label),
                source: None,
                main_active_skill: 1,
                include_in_full_dps: false,
                gems: Vec::new(),
            });
            Ok(())
        })
    }

    /// Removes a skill group from the active skill set and adjusts `main_socket_group`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn remove_skill_group(&mut self, group_index: usize) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let set = active_skill_set_mut(doc)
                .filter(|set| group_index < set.groups.len())
                .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
            set.groups.remove(group_index);
            let group_count = set.groups.len();
            let current =
                usize::try_from(doc.meta.main_socket_group.saturating_sub(1)).unwrap_or(0);
            if group_count == 0 || group_index == current {
                doc.meta.main_socket_group = 1;
            } else if group_index < current {
                doc.meta.main_socket_group = doc.meta.main_socket_group.saturating_sub(1).max(1);
            }
            Ok(())
        })
    }

    /// Adds a gem to a skill group of the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `name_spec` is empty, or the group does not exist.
    pub fn add_gem(
        &mut self,
        group_index: usize,
        name_spec: &str,
        level: u32,
        quality: u32,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed = name_spec.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("gem name is empty".to_owned()));
            }
            let game = state.active_build_ref()?.game;
            let ids = state
                .bundle(game)
                .and_then(|bundle| bundle.data.gem_by_name(trimmed))
                .map(|def| (def.id.clone(), def.granted_effect_id.clone()));
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            let (gem_id, skill_id) = match ids {
                Some((gem, skill)) => (Some(gem), Some(skill)),
                None => (None, None),
            };
            group.gems.push(GemSpec {
                name_spec: trimmed.to_owned(),
                skill_id,
                gem_id,
                level: Some(level.clamp(1, 40)),
                quality: Some(quality.clamp(0, 100)),
                enabled: true,
                count: 1,
                enable_global1: true,
                ..GemSpec::default()
            });
            Ok(())
        })
    }

    /// Updates the level and/or quality of a gem of a skill group in the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, both `level` and `quality` are `None`, `level`
    /// is not in `1..=40`, `quality` is not in `0..=100`, or the group or gem does not exist.
    pub fn update_gem(
        &mut self,
        group_index: usize,
        gem_index: usize,
        level: Option<u32>,
        quality: Option<u32>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            if level.is_none() && quality.is_none() {
                return Err(AppError::InvalidInput(
                    "gem update requires level or quality".to_owned(),
                ));
            }
            if let Some(level) = level
                && !(1..=40).contains(&level)
            {
                return Err(AppError::InvalidInput(format!(
                    "gem level {level} is not in 1..=40"
                )));
            }
            if let Some(quality) = quality
                && quality > 100
            {
                return Err(AppError::InvalidInput(format!(
                    "gem quality {quality} is not in 0..=100"
                )));
            }
            let gem = skill_group_mut(state.active_build_mut()?, group_index)?
                .gems
                .get_mut(gem_index)
                .ok_or_else(|| not_found(format_args!("gem {gem_index}")))?;
            if let Some(level) = level {
                gem.level = Some(level);
            }
            if let Some(quality) = quality {
                gem.quality = Some(quality);
            }
            Ok(())
        })
    }

    /// Sets whether a skill group is included in Full DPS.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn set_skill_group_full_dps(
        &mut self,
        group_index: usize,
        include_in_full_dps: bool,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.include_in_full_dps = include_in_full_dps;
            Ok(())
        })
    }

    /// Enables or disables a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn toggle_skill_group(&mut self, group_index: usize) -> Result<bool, AppError> {
        self.recorded(|state| {
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.enabled = !group.enabled;
            Ok(group.enabled)
        })
    }

    /// Enables or disables a gem of a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group or gem does not exist.
    pub fn toggle_gem(&mut self, group_index: usize, gem_index: usize) -> Result<bool, AppError> {
        self.recorded(|state| {
            let gem = active_skill_set_mut(state.active_build_mut()?)
                .and_then(|set| set.groups.get_mut(group_index))
                .and_then(|group| group.gems.get_mut(gem_index))
                .ok_or_else(|| {
                    not_found(format_args!("gem {gem_index} of skill group {group_index}"))
                })?;
            gem.enabled = !gem.enabled;
            Ok(gem.enabled)
        })
    }

    /// Sets a boolean config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the name is empty.
    pub fn set_config_bool(&mut self, name: String, value: bool) -> Result<(), AppError> {
        self.recorded(|state| state.set_config_input(ConfigInput::Bool { name, value }))
    }

    /// Sets a number config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the name is empty, or the value is not finite.
    pub fn set_config_number(&mut self, name: String, value: f64) -> Result<(), AppError> {
        self.recorded(|state| {
            if !value.is_finite() {
                return Err(AppError::InvalidInput(format!(
                    "config value '{name}' must be a finite number"
                )));
            }
            state.set_config_input(ConfigInput::Number { name, value })
        })
    }

    /// Sets a text config input of the active config set. It adds the input when it is new.
    ///
    /// Calculations read `customMods` through [`ConfigSet::effective_custom_mods`]. Enabled
    /// custom modifier blocks take priority over the input. So an edit of `customMods` replaces
    /// them: the edited text is the full custom modifier text. Disabled blocks stay.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the name is empty.
    pub fn set_config_text(&mut self, name: &str, value: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            state.set_config_input(ConfigInput::Text {
                name: name.to_owned(),
                value: value.to_owned(),
            })?;
            if name == CUSTOM_MODS_INPUT {
                let blocks =
                    &mut active_config_set_mut(state.active_build_mut()?).custom_modifier_blocks;
                blocks.retain(|block| !block.enabled);
                // A set with blocks ignores the input, so the edited text needs an enabled block.
                if !value.is_empty() {
                    blocks.push(CustomModifierBlock {
                        title: "Default".to_owned(),
                        enabled: true,
                        text: value.to_owned(),
                    });
                }
            }
            Ok(())
        })
    }

    fn set_config_input(&mut self, input: ConfigInput) -> Result<(), AppError> {
        if input.name().trim().is_empty() {
            return Err(AppError::InvalidInput("config name is empty".to_owned()));
        }
        let set = active_config_set_mut(self.active_build_mut()?);
        match set.inputs.iter_mut().find(|old| old.name() == input.name()) {
            Some(old) => *old = input,
            None => set.inputs.push(input),
        }
        Ok(())
    }

    /// Replaces the notes of the active build. Blank notes remove them.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn update_notes(&mut self, notes: String) -> Result<(), AppError> {
        self.recorded(|state| {
            state.active_build_mut()?.notes = (!notes.trim().is_empty()).then_some(notes);
            Ok(())
        })
    }

    /// Writes the active build as `PoB` XML. `BuildDocument::parse` reads it back.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn export_build_xml(&self) -> Result<String, AppError> {
        Ok(build_to_xml(self.active_build_ref()?))
    }

    /// Writes the active build as a `PoB` share code.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the compression fails.
    pub fn export_build_share_code(&self) -> Result<String, AppError> {
        encode_share_code(&self.export_build_xml()?).map_err(AppError::ShareCode)
    }
}
