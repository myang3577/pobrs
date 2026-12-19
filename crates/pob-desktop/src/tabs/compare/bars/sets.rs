//! The tree, skill, item, and config set of the compared build, as upstream's set row.

use gpui::{App, Context, Entity, IntoElement, Subscription, prelude::*};
use pob_build::LoadoutSelection;
use pob_workbench::BuildView;
use pob_workbench::edit::sets::compare::ComparedEdit;
use rubigo::{Select, SelectEntry, SelectEvent};

use super::{bar, bar_select, field, probe};
use crate::tabs::compare::CompareTab;

/// A set kind of the row.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::tabs::compare) enum SetKind {
    /// Passive tree specs.
    Tree,
    /// Skill sets.
    Skill,
    /// Item sets.
    Item,
    /// Config sets.
    Config,
}

impl SetKind {
    const ALL: [Self; 4] = [Self::Tree, Self::Skill, Self::Item, Self::Config];

    const fn label(self) -> &'static str {
        match self {
            Self::Tree => "Tree set:",
            Self::Skill => "Skill set:",
            Self::Item => "Item set:",
            Self::Config => "Config set:",
        }
    }

    const fn id(self) -> &'static str {
        match self {
            Self::Tree => "compare-tree-set",
            Self::Skill => "compare-skill-set",
            Self::Item => "compare-item-set",
            Self::Config => "compare-config-set",
        }
    }

    const fn aria_label(self) -> &'static str {
        match self {
            Self::Tree => "Compared tree set",
            Self::Skill => "Compared skill set",
            Self::Item => "Compared item set",
            Self::Config => "Compared config set",
        }
    }

    /// The IDs and titles of the sets of `build`, and the ID of the active one.
    fn sets(self, build: &BuildView) -> (Vec<(u32, String)>, u32) {
        let sets = &build.sets;
        match self {
            Self::Tree => (
                sets.tree_specs
                    .iter()
                    .map(|s| (s.id, s.title.clone()))
                    .collect(),
                sets.active_spec,
            ),
            Self::Skill => (
                sets.skill_sets
                    .iter()
                    .map(|s| (s.id, s.title.clone()))
                    .collect(),
                sets.active_skill_set,
            ),
            Self::Item => (
                sets.item_sets
                    .iter()
                    .map(|s| (s.id, s.title.clone()))
                    .collect(),
                sets.active_item_set,
            ),
            Self::Config => (
                sets.config_sets
                    .iter()
                    .map(|s| (s.id, s.title.clone()))
                    .collect(),
                sets.active_config_set,
            ),
        }
    }

    /// The selection of the set `id`, which keeps the other sets.
    pub(in crate::tabs::compare) fn selection(self, id: u32) -> LoadoutSelection {
        let mut selection = LoadoutSelection::default();
        match self {
            Self::Tree => selection.tree_spec = Some(id),
            Self::Skill => selection.skill_set = Some(id),
            Self::Item => selection.item_set = Some(id),
            Self::Config => selection.config_set = Some(id),
        }
        selection
    }
}

/// Lists the sets of `kind` of `build` in `select`, with the active set selected. Returns the IDs
/// of the options.
pub(in crate::tabs::compare) fn sync_set_list(
    select: &Entity<Select>,
    kind: SetKind,
    build: &BuildView,
    cx: &mut App,
) -> Vec<u32> {
    let (sets, active) = kind.sets(build);
    let selected = sets.iter().position(|(id, _)| *id == active);
    let entries = sets
        .iter()
        .map(|(_, title)| SelectEntry::option(title.clone()))
        .collect();
    select.update(cx, |select, cx| {
        select.set_entries(entries, cx);
        select.set_selected(selected, cx);
    });
    sets.into_iter().map(|(id, _)| id).collect()
}

/// A set list and the IDs of its options.
struct SetSelect {
    kind: SetKind,
    select: Entity<Select>,
    ids: Vec<u32>,
}

/// The set lists of the compared build.
pub(in crate::tabs::compare) struct SetSelects {
    selects: Vec<SetSelect>,
}

impl SetSelects {
    pub(super) fn new(cx: &mut Context<CompareTab>) -> (Self, Vec<Subscription>) {
        let mut subscriptions = Vec::new();
        let selects = SetKind::ALL
            .into_iter()
            .enumerate()
            .map(|(position, kind)| {
                let select = bar_select(kind.id(), kind.aria_label(), cx);
                subscriptions.push(cx.subscribe(&select, move |tab, _, event, cx| {
                    let SelectEvent::Change(index) = *event else {
                        return;
                    };
                    let Some(&id) = tab.bars.sets.selects[position].ids.get(index) else {
                        return;
                    };
                    let selection = kind.selection(id);
                    tab.model.update(cx, |model, cx| {
                        model.edit(ComparedEdit::Sets { selection }, cx);
                    });
                }));
                SetSelect {
                    kind,
                    select,
                    ids: Vec::new(),
                }
            })
            .collect();
        (Self { selects }, subscriptions)
    }

    /// The list at `position`: tree, skill, item, then config set.
    #[cfg(test)]
    pub(in crate::tabs::compare) fn select(&self, position: usize) -> &Entity<Select> {
        &self.selects[position].select
    }

    pub(super) fn sync(&mut self, build: &BuildView, cx: &mut App) {
        for set in &mut self.selects {
            set.ids = sync_set_list(&set.select, set.kind, build, cx);
        }
    }

    pub(super) fn render(&self, cx: &Context<CompareTab>) -> impl IntoElement {
        bar(cx)
            .id("compare-sets-bar")
            .children(self.selects.iter().map(|set| {
                field(
                    set.kind.label(),
                    probe(set.kind.id(), set.select.clone()),
                    cx,
                )
            }))
    }
}
