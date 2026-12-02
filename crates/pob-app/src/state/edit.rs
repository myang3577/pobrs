//! Edits of the active build and its export.

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, ConfigInput, ConfigSet, GemSpec, ItemSet, RawItem, SkillGroup, SkillSet,
    SlotAssignment, TreeSpec,
};
use pob_core::codec::encode_share_code;

use super::AppState;
use crate::evaluate::{active_spec, diff_outputs};
use crate::export::build_to_xml;
use crate::{AppError, BuildSummary, NodeDiffPreview, evaluate_build};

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

fn trim_non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

fn normalize_ascendancy(value: Option<String>) -> Option<String> {
    trim_non_empty(value).filter(|name| name != "None")
}

fn normalize_bandit(game: Game, value: Option<String>) -> Result<Option<String>, AppError> {
    if game != Game::Poe1 {
        return Ok(None);
    }
    let Some(trimmed) = trim_non_empty(value) else {
        return Ok(None);
    };
    match trimmed.as_str() {
        "None" | "Eramir" => Ok(None),
        "Alira" | "Kraityn" | "Oak" => Ok(Some(trimmed)),
        other => Err(AppError::InvalidInput(format!("unknown bandit '{other}'"))),
    }
}

fn toggle_spec_node(spec: &mut TreeSpec, node_id: u32) -> bool {
    if let Some(position) = spec.nodes.iter().position(|&id| id == node_id) {
        spec.nodes.remove(position);
        spec.mastery_effects
            .retain(|&(mastery, _)| mastery != node_id);
        return false;
    }
    spec.nodes.push(node_id);
    true
}

struct ResolvedHeaderClass {
    class_name: String,
    ascendancy_name: Option<String>,
    class_id: u32,
    ascend_class_id: u32,
}

fn resolve_header_class(
    bundle: &crate::GameBundle,
    spec_version: Option<&str>,
    class_name: &str,
    ascendancy: Option<&str>,
) -> Result<ResolvedHeaderClass, AppError> {
    let tree = bundle.tree_for_version(spec_version);
    let cls = tree
        .classes
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(class_name))
        .ok_or_else(|| AppError::InvalidInput(format!("unknown class '{class_name}'")))?;
    let (ascendancy_name, ascend_class_id) = match ascendancy {
        Some(name) => {
            let (pos, asc) = cls
                .ascendancies
                .iter()
                .enumerate()
                .find(|(_, a)| a.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    AppError::InvalidInput(format!(
                        "unknown ascendancy '{name}' for class '{}'",
                        cls.name
                    ))
                })?;
            let id = u32::try_from(pos + 1).unwrap_or(0);
            (Some(asc.name.clone()), id)
        }
        None => (None, 0),
    };
    Ok(ResolvedHeaderClass {
        class_name: cls.name.clone(),
        ascendancy_name,
        class_id: cls.id,
        ascend_class_id,
    })
}

fn apply_header_spec_ids(
    spec: &mut TreeSpec,
    game: Game,
    resolved: Option<&ResolvedHeaderClass>,
    class_changed: bool,
    asc_changed: bool,
) {
    if let Some(info) = resolved {
        spec.class_id = Some(info.class_id);
        spec.ascend_class_id = Some(info.ascend_class_id);
        if game == Game::Poe2 {
            spec.class_internal_id = Some(info.class_id);
            if info.ascendancy_name.is_none() || class_changed || asc_changed {
                spec.ascendancy_internal_id = None;
            }
        }
    } else if class_changed {
        spec.class_id = None;
        spec.ascend_class_id = None;
        spec.class_internal_id = None;
        spec.ascendancy_internal_id = None;
    } else if asc_changed {
        spec.ascend_class_id = None;
        spec.ascendancy_internal_id = None;
    }
}

fn sync_bandit_config(doc: &mut BuildDocument, bandit: Option<&str>) {
    let set_idx = doc
        .config_sets
        .iter()
        .position(|set| set.id == doc.active_config_set)
        .unwrap_or(0);
    if let Some(ConfigInput::Text { value, .. }) = doc
        .config_sets
        .get_mut(set_idx)
        .and_then(|set| set.inputs.iter_mut().find(|i| i.name() == "bandit"))
    {
        bandit.unwrap_or("None").clone_into(value);
    }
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
    /// Unallocating a mastery node removes its effect. The call does not check connectivity.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, or loaded game
    /// data has no node with this ID.
    pub fn toggle_passive_node(&mut self, node_id: u32) -> Result<bool, AppError> {
        let doc = self.active_build_ref()?;
        self.validate_node_exists(doc, node_id)?;
        let spec = active_spec_mut(self.active_build_mut()?)
            .ok_or_else(|| not_found("passive tree spec"))?;
        Ok(toggle_spec_node(spec, node_id))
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
        let mut preview_doc = doc.clone();
        let spec =
            active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))?;
        let allocated = toggle_spec_node(spec, node_id);
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(node_id, allocated, &before, &after))
    }

    /// Updates character level, class, ascendancy, and `PoE` 1 bandit choice.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `class_name` is empty or unknown in the loaded
    /// tree, `ascendancy_name` is unknown for the class, or `bandit` is invalid.
    pub fn set_build_header(
        &mut self,
        level: u32,
        class_name: &str,
        ascendancy_name: Option<String>,
        bandit: Option<String>,
    ) -> Result<(), AppError> {
        let trimmed_class = class_name.trim();
        if trimmed_class.is_empty() {
            return Err(AppError::InvalidInput("class name is empty".to_owned()));
        }
        let doc_ref = self.active_build_ref()?;
        let game = doc_ref.game;
        let ascendancy = normalize_ascendancy(ascendancy_name);
        let bandit_val = normalize_bandit(game, bandit)?;
        let spec_version = active_spec(doc_ref).and_then(|s| s.tree_version.as_deref());
        let resolved = self
            .bundle(game)
            .map(|bundle| {
                resolve_header_class(bundle, spec_version, trimmed_class, ascendancy.as_deref())
            })
            .transpose()?;

        let (doc, summary) = self.build.as_mut().ok_or(AppError::NoActiveBuild)?;
        let canon_class = resolved
            .as_ref()
            .map_or_else(|| trimmed_class.to_owned(), |r| r.class_name.clone());
        let canon_asc = resolved
            .as_ref()
            .map_or(ascendancy, |r| r.ascendancy_name.clone());
        let class_changed = doc.meta.class_name.as_deref() != Some(canon_class.as_str());
        let asc_changed = doc.meta.ascend_class_name != canon_asc;

        doc.meta.level = level.clamp(1, 100);
        doc.meta.class_name = Some(canon_class);
        doc.meta.ascend_class_name = canon_asc;
        doc.meta.bandit.clone_from(&bandit_val);
        if let Some(spec) = active_spec_mut(doc) {
            apply_header_spec_ids(spec, game, resolved.as_ref(), class_changed, asc_changed);
        }
        if game == Game::Poe1 {
            sync_bandit_config(doc, bandit_val.as_deref());
        }
        *summary = BuildSummary::from_document(doc);
        Ok(())
    }

    /// Sets the 1-based main socket group of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the index is 0, or the group does not exist.
    pub fn set_main_socket_group(&mut self, main_socket_group: u32) -> Result<(), AppError> {
        let index = usize::try_from(main_socket_group)
            .ok()
            .and_then(|v| v.checked_sub(1))
            .ok_or_else(|| {
                AppError::InvalidInput("main socket group must be at least 1".to_owned())
            })?;
        let doc = self.active_build_mut()?;
        let has_group = active_skill_set_mut(doc).is_some_and(|set| index < set.groups.len());
        if !has_group {
            return Err(not_found(format_args!("skill group {index}")));
        }
        doc.meta.main_socket_group = main_socket_group;
        Ok(())
    }

    /// Adds a custom item from raw text and equips it into `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `slot` or `raw_text` is empty.
    pub fn equip_custom_item(&mut self, slot: &str, raw_text: &str) -> Result<(), AppError> {
        let trimmed_slot = slot.trim();
        let trimmed_text = raw_text.trim();
        if trimmed_slot.is_empty() {
            return Err(AppError::InvalidInput("item slot is empty".to_owned()));
        }
        if trimmed_text.is_empty() {
            return Err(AppError::InvalidInput("item text is empty".to_owned()));
        }
        let doc = self.active_build_mut()?;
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
    }

    /// Clears `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `slot` is empty, or the slot does not exist.
    pub fn unequip_slot(&mut self, slot: &str) -> Result<(), AppError> {
        let trimmed = slot.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("item slot is empty".to_owned()));
        }
        let assignment = active_item_set_mut(self.active_build_mut()?)
            .and_then(|set| set.slots.iter_mut().find(|s| s.name == trimmed))
            .ok_or_else(|| not_found(format_args!("item slot {trimmed}")))?;
        assignment.item_id = 0;
        assignment.active = false;
        Ok(())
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
        let set = ensure_active_skill_set_mut(self.active_build_mut()?);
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
    }

    /// Removes a skill group from the active skill set and adjusts `main_socket_group`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn remove_skill_group(&mut self, group_index: usize) -> Result<(), AppError> {
        let doc = self.active_build_mut()?;
        let set = active_skill_set_mut(doc)
            .filter(|set| group_index < set.groups.len())
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
        set.groups.remove(group_index);
        let group_count = set.groups.len();
        let current = usize::try_from(doc.meta.main_socket_group.saturating_sub(1)).unwrap_or(0);
        if group_count == 0 || group_index == current {
            doc.meta.main_socket_group = 1;
        } else if group_index < current {
            doc.meta.main_socket_group = doc.meta.main_socket_group.saturating_sub(1).max(1);
        }
        Ok(())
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
        let trimmed = name_spec.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("gem name is empty".to_owned()));
        }
        let game = self.active_build_ref()?.game;
        let ids = self
            .bundle(game)
            .and_then(|bundle| bundle.data.gem_by_name(trimmed))
            .map(|def| (def.id.clone(), def.granted_effect_id.clone()));
        let group = active_skill_set_mut(self.active_build_mut()?)
            .and_then(|set| set.groups.get_mut(group_index))
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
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
        let group = active_skill_set_mut(self.active_build_mut()?)
            .and_then(|set| set.groups.get_mut(group_index))
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
        group.include_in_full_dps = include_in_full_dps;
        Ok(())
    }

    /// Enables or disables a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn toggle_skill_group(&mut self, group_index: usize) -> Result<bool, AppError> {
        let group = active_skill_set_mut(self.active_build_mut()?)
            .and_then(|set| set.groups.get_mut(group_index))
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
        group.enabled = !group.enabled;
        Ok(group.enabled)
    }

    /// Enables or disables a gem of a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group or gem does not exist.
    pub fn toggle_gem(&mut self, group_index: usize, gem_index: usize) -> Result<bool, AppError> {
        let gem = active_skill_set_mut(self.active_build_mut()?)
            .and_then(|set| set.groups.get_mut(group_index))
            .and_then(|group| group.gems.get_mut(gem_index))
            .ok_or_else(|| {
                not_found(format_args!("gem {gem_index} of skill group {group_index}"))
            })?;
        gem.enabled = !gem.enabled;
        Ok(gem.enabled)
    }

    /// Sets a boolean config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the name is empty.
    pub fn set_config_bool(&mut self, name: String, value: bool) -> Result<(), AppError> {
        self.set_config_input(ConfigInput::Bool { name, value })
    }

    /// Sets a number config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the name is empty, or the value is not finite.
    pub fn set_config_number(&mut self, name: String, value: f64) -> Result<(), AppError> {
        if !value.is_finite() {
            return Err(AppError::InvalidInput(format!(
                "config value '{name}' must be a finite number"
            )));
        }
        self.set_config_input(ConfigInput::Number { name, value })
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
        self.set_config_input(ConfigInput::Text {
            name: name.to_owned(),
            value: value.to_owned(),
        })?;
        if name == CUSTOM_MODS_INPUT {
            active_config_set_mut(self.active_build_mut()?)
                .custom_modifier_blocks
                .retain(|block| !block.enabled);
        }
        Ok(())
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
        self.active_build_mut()?.notes = (!notes.trim().is_empty()).then_some(notes);
        Ok(())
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
