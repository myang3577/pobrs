//! Skill groups that an item or the passive tree grants (`SkillsTab.lua` and
//! `SkillListControl.lua`). The user cannot delete them or change the gems that they grant.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::tree::PassiveTreeData;
use serde::Serialize;

use crate::AppError;
use crate::evaluate::active_spec;
use crate::state::AppState;
use crate::state::edit::{active_skill_set_ref, not_found};
use crate::state::items::active_item_set_ref;

/// What grants a skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupSource {
    /// Name of the item or the passive, or what else grants the group.
    pub name: String,
    /// Whether the build still has the item or the passive in use. The user can delete a group
    /// that nothing grants any more.
    pub in_use: bool,
}

/// What grants `group`. `None` for a group of the user.
#[must_use]
pub fn group_source(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    group: &SkillGroup,
) -> Option<GroupSource> {
    let source = group.source.as_deref()?;
    if let Some((id, name)) = source
        .strip_prefix("Item:")
        .and_then(|item| item.split_once(':'))
    {
        let in_use = id.parse().is_ok_and(|id| uses_item(doc, id));
        return Some(GroupSource {
            name: name.to_owned(),
            in_use,
        });
    }
    if let Some(id) = source.strip_prefix("Tree:") {
        let node = id.parse::<u32>().ok();
        let name = node
            .and_then(|id| tree?.nodes.iter().find(|node| node.id == id))
            .map_or_else(|| source.to_owned(), |node| node.name.clone());
        let in_use = node
            .zip(active_spec(doc))
            .is_some_and(|(id, spec)| spec.nodes.contains(&id));
        return Some(GroupSource { name, in_use });
    }
    Some(GroupSource {
        name: match source {
            "Config" => "Custom Modifiers",
            "Explode" => "Enemy explosions",
            other => other,
        }
        .to_owned(),
        in_use: true,
    })
}

/// Whether the active item set or the active tree of `doc` has the item `id`.
fn uses_item(doc: &BuildDocument, id: u32) -> bool {
    active_item_set_ref(doc).is_some_and(|set| set.slots.iter().any(|slot| slot.item_id == id))
        || active_spec(doc).is_some_and(|spec| spec.sockets.values().any(|item| *item == id))
}

/// Whether the source of `group` grants the gem at `index`. In `PoE` 2, the user can add supports
/// to such a group.
#[must_use]
pub fn is_granted_gem(game: Game, group: &SkillGroup, index: usize) -> bool {
    group.source.is_some() && (game == Game::Poe1 || index == 0)
}

impl AppState {
    fn group_ref(&self, group_index: usize) -> Result<(&BuildDocument, &SkillGroup), AppError> {
        let doc = self.active_build_ref()?;
        let group = active_skill_set_ref(doc)
            .and_then(|set| set.groups.get(group_index))
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
        Ok((doc, group))
    }

    /// Returns an error when the user cannot delete the skill group.
    pub(in crate::state) fn check_deletable(&self, group_index: usize) -> Result<(), AppError> {
        let (doc, group) = self.group_ref(group_index)?;
        match group_source(doc, self.active_tree().ok().flatten(), group) {
            Some(source) if source.in_use => Err(AppError::InvalidInput(format!(
                "{} grants the skill group, so it cannot be deleted",
                source.name
            ))),
            _ => Ok(()),
        }
    }

    /// Returns an error when the source of the skill group grants the gem at `gem_index`, or the
    /// gem that the user adds there.
    pub(in crate::state) fn check_gem_editable(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<(), AppError> {
        let (doc, group) = self.group_ref(group_index)?;
        if is_granted_gem(doc.game, group, gem_index) {
            return Err(AppError::InvalidInput(
                "the gems of a skill group that an item or a passive grants cannot change"
                    .to_owned(),
            ));
        }
        Ok(())
    }
}
