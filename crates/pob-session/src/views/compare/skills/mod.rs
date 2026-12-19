//! The Skills view of the Compare tab (upstream `CompareTab:DrawSkills`): the socket groups of both
//! builds matched by their gems, the aligned gem lists, and the gems that a hovered gem supports.

mod matching;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use pob_build::GroupGemStates;
use pob_core::Game;

use crate::views::skill_views::display::supports_by_active;
use crate::views::skill_views::{GemView, SkillGroupView};

pub use matching::group_pairs;

/// How a gem of one group relates to the other group of its pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemStatus {
    /// Both groups have the gem.
    Common,
    /// Only this group has the gem.
    Additional,
    /// Only the other group has the gem.
    Missing,
}

/// A gem in an aligned list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemEntry {
    /// Name of the gem.
    pub name: String,
    /// How the gem relates to the other group.
    pub status: GemStatus,
    /// Index of the gem in its group. `None` for a missing gem and for the imbued support.
    pub gem: Option<usize>,
}

impl GemEntry {
    /// Whether the entry is the imbued support of its group, which supports each active gem.
    #[must_use]
    pub fn is_imbued(&self) -> bool {
        self.status != GemStatus::Missing && self.gem.is_none()
    }
}

/// A group of each build, or of one build only, with the gems aligned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupPair {
    /// 0-based position of the group of the active build.
    pub primary_index: Option<usize>,
    /// 0-based position of the group of the compared build.
    pub compared_index: Option<usize>,
    /// The gems of the group of the active build.
    pub primary_gems: Vec<GemEntry>,
    /// The gems of the group of the compared build.
    pub compared_gems: Vec<GemEntry>,
}

/// `DisplayLabel (Slot)`, the heading of a group.
#[must_use]
pub fn group_heading(group: &SkillGroupView) -> String {
    match group.slot.as_deref().filter(|slot| !slot.is_empty()) {
        Some(slot) => format!("{} ({slot})", group.display_label),
        None => group.display_label.clone(),
    }
}

/// The level and quality after a gem name: ` 20/20`, or ` 20` (the quality) for a `PoE` 2
/// support gem.
#[must_use]
pub fn level_text(gem: &GemView, game: Game) -> String {
    let poe2_support = game == Game::Poe2 && gem.is_support;
    let level = gem
        .level
        .filter(|_| !poe2_support)
        .map_or_else(String::new, |level| format!(" {level}"));
    let quality = gem.quality.map_or_else(String::new, |quality| {
        if poe2_support {
            format!(" {quality}")
        } else {
            format!("/{quality}")
        }
    });
    format!("{level}{quality}")
}

fn is_active(entry: &GemEntry, gems: &[GemView]) -> bool {
    entry
        .gem
        .and_then(|index| gems.get(index))
        .is_some_and(|gem| !gem.is_support)
}

/// The positions in `entries` to highlight while the user hovers the entry at `hovered`: it and
/// the gems of its group that it supports or that support it (`checkSupporting`). Empty when no
/// other gem is in the relation.
#[must_use]
pub fn support_highlight(
    entries: &[GemEntry],
    gems: &[GemView],
    states: &GroupGemStates,
    hovered: usize,
) -> Vec<usize> {
    let Some(hovered_entry) = entries.get(hovered) else {
        return Vec::new();
    };
    let by_active = supports_by_active(states);
    let supports = |support: &GemEntry, active: &GemEntry| {
        if support.is_imbued() {
            return is_active(active, gems);
        }
        let (Some(support), Some(active)) = (support.gem, active.gem) else {
            return false;
        };
        by_active
            .get(&active)
            .is_some_and(|supports: &HashSet<usize>| supports.contains(&support))
    };
    let related: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(index, entry)| {
            *index != hovered
                && entry.status != GemStatus::Missing
                && (supports(hovered_entry, entry) || supports(entry, hovered_entry))
        })
        .map(|(index, _)| index)
        .collect();
    if related.is_empty() {
        return Vec::new();
    }
    std::iter::once(hovered).chain(related).collect()
}
