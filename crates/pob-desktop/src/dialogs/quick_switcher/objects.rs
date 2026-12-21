//! The rows of the active build: its loadouts, socket groups, equipped items, allocated keystones
//! and notables, stats of the Calcs tab, and configuration options, from the views that the header
//! and the tabs show.

use pob_build::LoadoutSelection;
use pob_session::BuildView;

use super::rows::{SwitcherGroup, SwitcherRow, SwitcherTarget};

/// An allocated keystone or notable of the passive tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedNode {
    /// The node ID.
    pub id: u32,
    /// The node name.
    pub name: String,
    /// "Keystone" or "Notable".
    pub kind: &'static str,
}

/// A configuration option of the Configuration tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigOptionEntry {
    /// The option ID.
    pub id: String,
    /// The option label.
    pub label: String,
    /// The name of the section of the option.
    pub section: String,
}

/// A labelled row of a section of the Calcs tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalcStat {
    /// The section ID.
    pub section: String,
    /// The sub-section ID.
    pub sub_section: String,
    /// The row label.
    pub label: String,
    /// The number of earlier rows of the sub-section with the same label.
    pub occurrence: usize,
}

/// A stat of the Calcs tab with its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatEntry {
    /// The row.
    pub stat: CalcStat,
    /// The header of the sub-section.
    pub heading: String,
    /// The text of the values, empty when the row has none.
    pub value: String,
}

/// The things of the build that a switcher row can go to.
#[derive(Debug, Default)]
pub struct BuildObjects {
    /// The allocated keystones and notables.
    pub nodes: Vec<NamedNode>,
    /// The stats of the Calcs tab.
    pub stats: Vec<StatEntry>,
    /// The configuration options.
    pub config: Vec<ConfigOptionEntry>,
}

/// The rows of `build` and its `objects`: loadouts, socket groups, equipped items, passives, stats,
/// then configuration options.
#[must_use]
pub fn object_rows(build: &BuildView, objects: BuildObjects) -> Vec<SwitcherRow> {
    let loadouts = build.sets.loadouts.iter().map(|loadout| {
        row(
            format!("loadout:{}", loadout.name),
            loadout.name.clone(),
            Some(loadout.class_label.clone()),
            SwitcherGroup::Loadout,
            SwitcherTarget::Loadout(LoadoutSelection {
                tree_spec: Some(loadout.tree_spec),
                item_set: Some(loadout.item_set),
                skill_set: Some(loadout.skill_set),
                config_set: Some(loadout.config_set),
            }),
        )
    });
    let skills = build.skills.iter().enumerate().map(|(index, group)| {
        row(
            format!("skill:{index}"),
            group.display_label.clone(),
            group.slot.clone(),
            SwitcherGroup::Skill,
            SwitcherTarget::SkillGroup(index),
        )
    });
    // The name of the Items tab, else the title of the slot; a slot without either has no row.
    let items = build.items.iter().filter_map(|item| {
        let name = build
            .all_items
            .iter()
            .find(|built| built.id == item.id)
            .map(|built| built.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| Some(item.title.clone()).filter(|title| !title.is_empty()))?;
        Some(row(
            format!("item:{}", item.id),
            name,
            Some(item.slot.clone()),
            SwitcherGroup::Item,
            SwitcherTarget::Item(item.id),
        ))
    });
    let nodes = objects.nodes.into_iter().map(|node| {
        row(
            format!("passive:{}", node.id),
            node.name,
            Some(node.kind.to_owned()),
            SwitcherGroup::Passive,
            SwitcherTarget::Node(node.id),
        )
    });
    // The header names a label such as "Total", as the tab shows "Life:" above it.
    let stats = objects.stats.into_iter().map(|entry| {
        let stat = entry.stat;
        row(
            format!(
                "stat:{}:{}:{}:{}",
                stat.section, stat.sub_section, stat.label, stat.occurrence
            ),
            format!("{}: {}", entry.heading, stat.label),
            Some(entry.value).filter(|value| !value.is_empty()),
            SwitcherGroup::Stat,
            SwitcherTarget::Stat(stat),
        )
    });
    let config = objects.config.into_iter().map(|option| {
        row(
            format!("config:{}", option.id),
            option.label.clone(),
            Some(option.section),
            SwitcherGroup::Config,
            SwitcherTarget::ConfigOption {
                id: option.id,
                label: option.label,
            },
        )
    });
    loadouts
        .chain(skills)
        .chain(items)
        .chain(nodes)
        .chain(stats)
        .chain(config)
        .collect()
}

fn row(
    key: String,
    title: String,
    detail: Option<String>,
    group: SwitcherGroup,
    target: SwitcherTarget,
) -> SwitcherRow {
    SwitcherRow {
        key: key.into(),
        title: title.into(),
        detail: detail.map(Into::into),
        keys: None,
        group,
        target,
    }
}
