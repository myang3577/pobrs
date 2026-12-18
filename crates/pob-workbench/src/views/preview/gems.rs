//! The Gems section of the Preview tab: the socket groups of the active skill set.

use crate::BuildView;
use crate::views::calcs_tab::clamped_group_index;
use crate::views::skill_views::{GemView, SkillGroupView};

/// A gem row of a socket group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewGem<'a> {
    /// Gem name.
    pub name: &'a str,
    /// Gem color: `str`, `dex`, `int`, or `none`. `None` when the game data does not know it.
    pub color: Option<&'a str>,
    /// `level/quality`, `level`, or `quality%`. `None` without both.
    pub level_quality: Option<String>,
    /// Whether it is a support gem.
    pub is_support: bool,
    /// Whether the gem is enabled.
    pub enabled: bool,
}

/// A socket group block of the Gems section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewGemGroup<'a> {
    /// The group label, else its slot, else the name of its first gem.
    pub title: &'a str,
    /// The slot of a labelled group, when it is not the label.
    pub slot_badge: Option<&'a str>,
    /// The name of the item or passive that grants the group.
    pub source: Option<&'a str>,
    /// The imbued support gem (`PoE` 1).
    pub imbued_support: Option<&'a str>,
    /// Whether it is the main socket group of the build.
    pub is_main: bool,
    /// Whether the group is enabled.
    pub enabled: bool,
    /// Active gems, then supports, each in group order.
    pub gems: Vec<PreviewGem<'a>>,
}

fn non_empty(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.trim().is_empty())
}

/// The name of the first active skill that the gem at `gem_index` grants.
fn active_skill_name(group: &SkillGroupView, gem_index: usize) -> Option<&str> {
    group
        .active_skill_gems
        .iter()
        .zip(&group.active_skills)
        .filter(|(owner, _)| **owner == gem_index)
        .find_map(|(_, name)| non_empty(Some(name)))
}

/// The name of a gem without one of its own, such as a granted skill: the name of its active
/// skill, or its skill ID.
fn resolved_gem_name<'a>(
    group: &'a SkillGroupView,
    gem: &'a GemView,
    index: usize,
) -> Option<&'a str> {
    non_empty(Some(&gem.name_spec))
        .or_else(|| active_skill_name(group, index))
        .or_else(|| non_empty(gem.skill_id.as_deref()))
}

fn level_quality(level: Option<u32>, quality: Option<u32>) -> Option<String> {
    match (level, quality) {
        (Some(level), Some(quality)) => Some(format!("{level}/{quality}")),
        (Some(level), None) => Some(level.to_string()),
        (None, Some(quality)) => Some(format!("{quality}%")),
        (None, None) => None,
    }
}

fn gems(group: &SkillGroupView) -> Vec<PreviewGem<'_>> {
    let indexed = || group.gems.iter().enumerate();
    let actives = indexed().filter(|(_, gem)| !gem.is_support);
    let supports = indexed().filter(|(_, gem)| gem.is_support);
    actives
        .chain(supports)
        .map(|(index, gem)| PreviewGem {
            name: resolved_gem_name(group, gem, index)
                .or_else(|| non_empty(group.label.as_deref()))
                .unwrap_or("Skill"),
            color: gem.color.as_deref(),
            level_quality: level_quality(gem.level, gem.quality),
            is_support: gem.is_support,
            enabled: gem.enabled,
        })
        .collect()
}

/// The title and slot badge of a group.
fn title(group: &SkillGroupView) -> (&str, Option<&str>) {
    let label = non_empty(group.label.as_deref());
    let slot = non_empty(group.slot.as_deref());
    match (label, slot) {
        (Some(label), slot) => (label, slot.filter(|slot| *slot != label)),
        (None, Some(slot)) => (slot, None),
        (None, None) => {
            let first_gem = group
                .gems
                .first()
                .and_then(|gem| resolved_gem_name(group, gem, 0));
            let first_skill = || non_empty(group.active_skills.first().map(String::as_str));
            (
                first_gem.or_else(first_skill).unwrap_or("Skill group"),
                None,
            )
        }
    }
}

/// The socket groups of the active skill set of `build`, in build order.
#[must_use]
pub fn preview_gem_groups(build: &BuildView) -> Vec<PreviewGemGroup<'_>> {
    let main = clamped_group_index(build, build.main_socket_group);
    build
        .skills
        .iter()
        .enumerate()
        .map(|(index, group)| {
            let (title, slot_badge) = title(group);
            PreviewGemGroup {
                title,
                slot_badge,
                source: group.granted_by.as_ref().map(|source| source.name.as_str()),
                imbued_support: non_empty(group.imbued_support.as_deref()),
                is_main: main == Some(index),
                enabled: group.enabled,
                gems: gems(group),
            }
        })
        .collect()
}
