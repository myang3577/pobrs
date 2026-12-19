//! The title line of the Preview tab: level, class or ascendancy, main skill, and tree version.

use pob_core::Game;

use crate::views::BuildView;
use crate::views::calcs_tab::{clamped_group_index, clamped_index};

/// Ascendancy names that stand for an unascended character.
const NO_ASCENDANCY: [&str; 3] = ["", "none", "unascended"];

/// The title line of the Preview tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewHeader {
    /// For example `Level 90 Juggernaut Cleave`.
    pub title: String,
    /// Game of the build.
    pub game: Game,
    /// Passive tree version, for example `3.28`. `None` when the build has no tree.
    pub tree_version: Option<String>,
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// The ascendancy of the build, or the class of an unascended build.
fn role(build: &BuildView) -> Option<&str> {
    let ascendancy = build.ascend_class_name.as_deref().map(str::trim);
    ascendancy
        .filter(|name| !NO_ASCENDANCY.contains(&name.to_ascii_lowercase().as_str()))
        .or_else(|| non_empty(build.class_name.as_deref()))
}

/// The active skill of the main skill group, as the sidebar selects it.
fn main_skill(build: &BuildView) -> Option<&str> {
    let group = build
        .skills
        .get(clamped_group_index(build, build.main_socket_group)?)?;
    let active = clamped_index(group.main_active_skill, group.active_skills.len())?;
    non_empty(group.active_skills.get(active).map(String::as_str))
}

fn tree_version(build: &BuildView) -> Option<String> {
    let version = non_empty(build.tree_version.as_deref()).or_else(|| {
        build
            .sets
            .tree_versions
            .as_ref()
            .and_then(|versions| non_empty(Some(&versions.target)))
    })?;
    Some(version.replace('_', "."))
}

/// The title line of `build`.
#[must_use]
pub fn preview_header(build: &BuildView) -> PreviewHeader {
    let level = format!("Level {}", build.level);
    let title = [Some(level.as_str()), role(build), main_skill(build)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    PreviewHeader {
        title,
        game: build.game,
        tree_version: tree_version(build),
    }
}
