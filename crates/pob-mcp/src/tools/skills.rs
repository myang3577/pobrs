//! The skill groups and gems of a build.

use pob_session::views::skill_views::{GemView, SkillGroupView};
use schemars::JsonSchema;
use serde::Serialize;

use super::{NamedSet, SessionRead, ToolResult, Tools};

/// The skills of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Skills {
    /// ID of the active skill set.
    pub(crate) active_skill_set: u32,
    /// Skill sets.
    pub(crate) skill_sets: Vec<NamedSet>,
    /// 1-based index of the main skill group, which the sidebar calculates.
    pub(crate) main_group: u32,
    /// Skill groups of the active skill set.
    pub(crate) groups: Vec<SkillGroup>,
}

/// A skill group.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SkillGroup {
    /// 1-based index of the group.
    pub(crate) index: u32,
    /// Label of the group, or the names of its active skills.
    pub(crate) label: String,
    /// Item slot of the group.
    pub(crate) slot: Option<String>,
    /// Whether the group is enabled.
    pub(crate) enabled: bool,
    /// Whether Full DPS includes the group.
    pub(crate) include_in_full_dps: bool,
    /// Whether an item or a passive grants the group.
    pub(crate) granted: bool,
    /// Names of the enabled active skills of the group.
    pub(crate) active_skills: Vec<String>,
    /// Gems in group order.
    pub(crate) gems: Vec<Gem>,
}

/// A gem of a skill group.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Gem {
    /// Name of the gem.
    pub(crate) name: String,
    /// Gem level.
    pub(crate) level: Option<u32>,
    /// Gem quality.
    pub(crate) quality: Option<u32>,
    /// Whether the gem is enabled.
    pub(crate) enabled: bool,
    /// Whether the gem is a support gem.
    pub(crate) support: bool,
    /// Whether an item or a passive grants the gem.
    pub(crate) granted: bool,
    /// Why pobrs cannot use the gem. `null` when it can.
    pub(crate) error: Option<String>,
}

impl Tools {
    /// The skills of the build of the session `id`.
    pub(crate) fn get_skills(&self, id: &str) -> ToolResult<SessionRead<Skills>> {
        self.read_view(id, |_, view| {
            Ok(Skills {
                active_skill_set: view.sets.active_skill_set,
                skill_sets: view
                    .sets
                    .skill_sets
                    .into_iter()
                    .map(|set| NamedSet {
                        id: set.id,
                        title: set.title,
                    })
                    .collect(),
                main_group: view.main_socket_group,
                groups: (1..)
                    .zip(view.skills)
                    .map(|(index, group)| skill_group(index, group))
                    .collect(),
            })
        })
    }
}

fn skill_group(index: u32, group: SkillGroupView) -> SkillGroup {
    SkillGroup {
        index,
        label: group.display_label,
        slot: group.slot,
        enabled: group.enabled,
        include_in_full_dps: group.include_in_full_dps,
        granted: group.granted_by.is_some(),
        active_skills: group.active_skills,
        gems: group.gems.into_iter().map(gem).collect(),
    }
}

fn gem(gem: GemView) -> Gem {
    Gem {
        name: gem.name_spec,
        level: gem.level,
        quality: gem.quality,
        enabled: gem.enabled,
        support: gem.is_support,
        granted: gem.is_granted,
        error: gem.err_msg,
    }
}
