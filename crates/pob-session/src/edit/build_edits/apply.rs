//! Each build edit as a call of an existing edit of the build.

use pob_build::{BuildError, BuildState, GemPick, GemUpdate, active_spec, group_display_label};
use pob_core::build_xml::{BuildDocument, SkillGroup};

use super::allocate::allocate_paths;
use super::{BuildEdit, GroupRef, NodeRef};
use crate::SessionError;
use crate::edit::ConfigValue;
use crate::edit::config::set_config;
use crate::views::active_by_id;

/// Applies `edits` to `state` as one undo step. When an edit fails, `state` does not change.
pub(super) fn apply_edits(state: &mut BuildState, edits: &[BuildEdit]) -> Result<(), SessionError> {
    let mut failed = None;
    state
        .edit_batch(|state| {
            for (number, edit) in (1..).zip(edits) {
                failed = Some((number, edit.op()));
                apply_edit(state, edit)?;
            }
            Ok(())
        })
        .map_err(|source| {
            let (number, op) = failed.unwrap_or((0, ""));
            SessionError::BuildEdit { number, op, source }
        })
}

fn apply_edit(state: &mut BuildState, edit: &BuildEdit) -> Result<(), BuildError> {
    match edit {
        BuildEdit::AllocateNodes { nodes } => {
            let ids = node_ids(state, nodes, false)?;
            allocate_paths(state, &ids)
        }
        BuildEdit::DeallocateNodes { nodes } => {
            for id in node_ids(state, nodes, true)? {
                // Removing a node also removes the nodes after it, which may be in the list.
                if allocated(doc(state)?).contains(&id) {
                    state.toggle_passive_node(id, 0)?;
                }
            }
            Ok(())
        }
        BuildEdit::SetLevel { level } => {
            let header = Header::of(doc(state)?)?;
            state.set_build_header(
                Some(*level),
                &header.class,
                header.ascendancy.as_deref(),
                header.bandit,
            )
        }
        BuildEdit::SetClass { class, ascendancy } => {
            let header = Header::of(doc(state)?)?;
            state.set_build_header(header.level, class, ascendancy.as_deref(), header.bandit)
        }
        BuildEdit::SetAscendancy { ascendancy } => {
            let header = Header::of(doc(state)?)?;
            state.set_build_header(
                header.level,
                &header.class,
                ascendancy.as_deref(),
                header.bandit,
            )
        }
        BuildEdit::SetCharacterChoices {
            bandit,
            pantheon_major,
            pantheon_minor,
        } => state.set_character_choices(
            bandit.as_deref(),
            pantheon_major.as_deref(),
            pantheon_minor.as_deref(),
        ),
        BuildEdit::AddSkillGroup { label, slot } => {
            state.add_skill_group(label.clone(), slot.clone())
        }
        BuildEdit::RemoveSkillGroup { group } => {
            let group = group_index(state, group)?;
            state.remove_skill_group(group)
        }
        BuildEdit::AddGem { group, gem } => {
            let group = group_index(state, group)?;
            state.add_gem(group, &GemPick::named(gem))
        }
        BuildEdit::RemoveGem { group, gem } => {
            let group = group_index(state, group)?;
            state.remove_gem(group, gem_index(*gem)?)
        }
        BuildEdit::ReplaceGem { group, gem, with } => {
            let group = group_index(state, group)?;
            state.replace_gem(group, gem_index(*gem)?, &GemPick::named(with))
        }
        BuildEdit::SetGem {
            group,
            gem,
            level,
            quality,
            enabled,
        } => set_gem(state, group, *gem, (*level, *quality), *enabled),
        BuildEdit::SetMainSkill { group } => {
            group_index(state, group)?;
            state.set_main_socket_group(group.index)
        }
        BuildEdit::EquipItem { slot, item_text } => state.equip_custom_item(slot, item_text),
        BuildEdit::UnequipSlot { slot } => state.unequip_slot(slot),
        BuildEdit::SetConfig { key, value } => match value {
            Some(value) => set_config(state, key.clone(), value.clone().into()),
            None => state.remove_config_input(key),
        },
        BuildEdit::SetCustomModifiers { blocks } => state.set_custom_modifier_blocks(
            blocks
                .iter()
                .map(|block| pob_build::CustomModifierInput {
                    title: block.title.clone(),
                    enabled: block.enabled,
                    text: block.text.clone(),
                })
                .collect(),
        ),
        BuildEdit::SetNotes { notes } => state.update_notes(notes.clone()),
    }
}

impl From<super::ConfigEditValue> for ConfigValue {
    fn from(value: super::ConfigEditValue) -> Self {
        match value {
            super::ConfigEditValue::Bool(value) => Self::Bool { value },
            super::ConfigEditValue::Number(value) => Self::Number { value },
            super::ConfigEditValue::Text(value) => Self::Text { value },
        }
    }
}

fn set_gem(
    state: &mut BuildState,
    group: &GroupRef,
    gem: u32,
    (level, quality): (Option<u32>, Option<u32>),
    enabled: Option<bool>,
) -> Result<(), BuildError> {
    if level.is_none() && quality.is_none() && enabled.is_none() {
        return Err(invalid(
            "set_gem needs a level, a quality, or enabled".to_owned(),
        ));
    }
    let group = group_index(state, group)?;
    let gem = gem_index(gem)?;
    if level.is_some() || quality.is_some() {
        state.update_gem(
            group,
            gem,
            GemUpdate {
                level,
                quality,
                ..GemUpdate::default()
            },
        )?;
    }
    let is_enabled = skill_group(doc(state)?, group)
        .and_then(|found| found.gems.get(gem))
        .is_some_and(|found| found.enabled);
    if enabled.is_some_and(|enabled| enabled != is_enabled) {
        state.toggle_gem(group, gem)?;
    }
    Ok(())
}

/// The level, class, ascendancy, and bandit of a build, for an edit of one of them.
struct Header {
    /// `None` when the level follows the allocated points.
    level: Option<u32>,
    class: String,
    ascendancy: Option<String>,
    bandit: Option<String>,
}

impl Header {
    fn of(doc: &BuildDocument) -> Result<Self, BuildError> {
        let meta = &doc.meta;
        Ok(Self {
            level: (!meta.character_level_auto_mode).then_some(meta.level),
            class: meta.class_name.clone().ok_or_else(|| {
                invalid("the build has no class. Set one with set_class".to_owned())
            })?,
            ascendancy: meta.ascend_class_name.clone(),
            bandit: meta.bandit.clone(),
        })
    }
}

/// The IDs of `nodes` in the passive tree of the active spec. With `allocated_only`, a name
/// names an allocated node, and each node must be allocated.
fn node_ids(
    state: &BuildState,
    nodes: &[NodeRef],
    allocated_only: bool,
) -> Result<Vec<u32>, BuildError> {
    let doc = doc(state)?;
    let tree = state
        .active_tree()?
        .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
    let allocated = allocated(doc);
    let ids = nodes
        .iter()
        .map(|node| match node {
            NodeRef::Id(id) => Ok(*id),
            NodeRef::Name(name) => {
                let named: Vec<u32> = tree
                    .nodes
                    .iter()
                    .filter(|node| node.name.eq_ignore_ascii_case(name.trim()))
                    .filter(|node| !allocated_only || allocated.contains(&node.id))
                    .map(|node| node.id)
                    .collect();
                match named.as_slice() {
                    [id] => Ok(*id),
                    [] if allocated_only => Err(invalid(format!(
                        "no allocated passive node is named `{name}`"
                    ))),
                    [] => Err(invalid(format!("no passive node is named `{name}`"))),
                    ids => Err(invalid(format!(
                        "{} passive nodes are named `{name}`. Give the ID of one: {ids:?}",
                        ids.len()
                    ))),
                }
            }
        })
        .collect::<Result<Vec<u32>, BuildError>>()?;
    if allocated_only && let Some(id) = ids.iter().find(|id| !allocated.contains(id)) {
        return Err(invalid(format!("passive node {id} is not allocated")));
    }
    Ok(ids)
}

/// The allocated nodes of the active spec of `doc`.
fn allocated(doc: &BuildDocument) -> &[u32] {
    active_spec(doc).map_or(&[], |spec| spec.nodes.as_slice())
}

/// The 0-based index of `group` in the active skill set of `state`. Fails when the group at its
/// index has another label.
pub(crate) fn group_index(state: &BuildState, group: &GroupRef) -> Result<usize, BuildError> {
    let doc = doc(state)?;
    let index = usize::try_from(group.index)
        .ok()
        .and_then(|index| index.checked_sub(1))
        .ok_or_else(|| invalid("a skill group index starts at 1".to_owned()))?;
    let found = skill_group(doc, index)
        .ok_or_else(|| BuildError::NotFound(format!("skill group {}", group.index)))?;
    let data = state.game_data(doc.game).map(|game_data| &game_data.data);
    let label = group_display_label(doc.game, data, found);
    if label != group.label {
        return Err(invalid(format!(
            "the label of skill group {} is `{label}`, not `{}`",
            group.index, group.label
        )));
    }
    Ok(index)
}

/// The group at the 0-based `index` of the active skill set of `doc`.
pub(crate) fn skill_group(doc: &BuildDocument, index: usize) -> Option<&SkillGroup> {
    active_by_id(&doc.skill_sets, doc.active_skill_set, |set| set.id)
        .and_then(|set| set.groups.get(index))
}

/// The 0-based index of the 1-based gem position `gem`.
fn gem_index(gem: u32) -> Result<usize, BuildError> {
    usize::try_from(gem)
        .ok()
        .and_then(|gem| gem.checked_sub(1))
        .ok_or_else(|| invalid("a gem position starts at 1".to_owned()))
}

fn doc(state: &BuildState) -> Result<&BuildDocument, BuildError> {
    state.active_build().ok_or(BuildError::NoActiveBuild)
}

const fn invalid(message: String) -> BuildError {
    BuildError::InvalidInput(message)
}
