//! Skill groups that an item or the passive tree grants (`SkillsTab.lua` and
//! `SkillListControl.lua`). The user cannot delete them or change the gems that they grant. The
//! build has exactly the groups that the calculation uses.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::tree::PassiveTreeData;

use crate::build_state::BuildState;
use crate::build_state::edit::{active_skill_set_ref, not_found};
use crate::evaluate::sync_granted_groups;
use crate::{BuildError, BuildSummary};

/// What grants a skill group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSource {
    /// Name of the item or the passive, or what else grants the group.
    pub name: String,
}

/// What grants `group`. `None` for a group of the user.
#[must_use]
pub fn group_source(tree: Option<&PassiveTreeData>, group: &SkillGroup) -> Option<GroupSource> {
    let source = group.source.as_deref()?;
    let name = if let Some((_, name)) = source
        .strip_prefix("Item:")
        .and_then(|item| item.split_once(':'))
    {
        name.to_owned()
    } else if let Some(id) = source.strip_prefix("Tree:") {
        let node = id.parse::<u32>().ok();
        node.and_then(|id| tree?.nodes.iter().find(|node| node.id == id))
            .map_or_else(|| source.to_owned(), |node| node.name.clone())
    } else {
        match source {
            "Config" => "Custom Modifiers",
            "Explode" => "Enemy explosions",
            other => other,
        }
        .to_owned()
    };
    Some(GroupSource { name })
}

/// Whether the source of `group` grants the gem at `index`. In `PoE` 2, the user can add supports
/// to such a group.
#[must_use]
pub fn is_granted_gem(game: Game, group: &SkillGroup, index: usize) -> bool {
    group.source.is_some() && (game == Game::Poe1 || index == 0)
}

impl BuildState {
    /// Gives the active build the socket groups of its granted skills, as upstream does when it
    /// calculates the build. A build that the engine cannot set up stays as it is.
    pub(in crate::build_state) fn sync_granted_groups(&mut self) {
        let Some(game_data) = self
            .active_build()
            .and_then(|doc| self.game_data_shared(doc.game))
        else {
            return;
        };
        if let Some((doc, summary)) = &mut self.open.build
            && sync_granted_groups(doc, &game_data).unwrap_or(false)
        {
            *summary = BuildSummary::from_document(doc);
        }
    }

    #[doc(hidden)]
    pub fn probe_sync(&mut self) {
        self.sync_granted_groups();
    }

    pub(super) fn group_ref(
        &self,
        group_index: usize,
    ) -> Result<(&BuildDocument, &SkillGroup), BuildError> {
        let doc = self.active_build_ref()?;
        let group = active_skill_set_ref(doc)
            .and_then(|set| set.groups.get(group_index))
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
        Ok((doc, group))
    }

    /// Returns an error when the user cannot delete the skill group. A group that an item or a
    /// passive grants goes when the build loses its source (`SkillListControl.lua:43`).
    pub(in crate::build_state) fn check_deletable(
        &self,
        group_index: usize,
    ) -> Result<(), BuildError> {
        let (_, group) = self.group_ref(group_index)?;
        match group_source(self.active_tree().ok().flatten(), group) {
            Some(source) => Err(BuildError::InvalidInput(format!(
                "{} grants the skill group, so it cannot be deleted",
                source.name
            ))),
            None => Ok(()),
        }
    }

    /// Returns an error when the source of the skill group grants the gem at `gem_index`, or the
    /// gem that the user adds there.
    pub(in crate::build_state) fn check_gem_editable(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<(), BuildError> {
        let (doc, group) = self.group_ref(group_index)?;
        if is_granted_gem(doc.game, group, gem_index) {
            return Err(BuildError::InvalidInput(
                "the gems of a skill group that an item or a passive grants cannot change"
                    .to_owned(),
            ));
        }
        Ok(())
    }
}
