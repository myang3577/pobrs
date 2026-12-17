//! The item set and tree set selects of each build, as upstream's set rows of the Items view.

use gpui::{App, AppContext, Context, Entity, IntoElement, Subscription, div, prelude::*, px};
use pob_app::LoadoutSelection;
use pob_workbench::BuildView;
use pob_workbench::edit::sets::compare::ComparedEdit;
use rubigo::{Select, SelectEntry, SelectEvent, Theme};

use super::CompareItems;

/// Which sets a select lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SetKind {
    Item,
    Tree,
}

impl SetKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Item => "Item set",
            Self::Tree => "Tree set",
        }
    }

    /// The IDs and the titles of the sets of `build`, and the ID of the active one.
    fn sets(self, build: &BuildView) -> (Vec<(u32, String)>, u32) {
        let sets = &build.sets;
        match self {
            Self::Item => (
                sets.item_sets
                    .iter()
                    .map(|set| (set.id, set.title.clone()))
                    .collect(),
                sets.active_item_set,
            ),
            Self::Tree => (
                sets.tree_specs
                    .iter()
                    .map(|spec| (spec.id, spec.title.clone()))
                    .collect(),
                sets.active_spec,
            ),
        }
    }
}

/// A set select of one build.
pub(super) struct SetSelect {
    kind: SetKind,
    primary: bool,
    select: Entity<Select>,
    ids: Vec<u32>,
}

impl SetSelect {
    fn new(kind: SetKind, primary: bool, cx: &mut Context<CompareItems>) -> Self {
        let side = if primary { "Primary" } else { "Compared build" };
        let aria = format!("{side} {}", kind.label().to_lowercase());
        let id = format!("compare-items-{}-{}", kind.label(), u8::from(primary));
        let select = cx.new(|cx| Select::new(id, Vec::new(), cx).aria_label(aria).compact());
        Self {
            kind,
            primary,
            select,
            ids: Vec::new(),
        }
    }

    /// Lists the sets of `build` with its active set selected.
    fn sync(&mut self, build: &BuildView, cx: &mut App) {
        let (sets, active) = self.kind.sets(build);
        let entries = sets
            .iter()
            .map(|(_, title)| SelectEntry::option(title.clone()))
            .collect();
        self.ids = sets.iter().map(|(id, _)| *id).collect();
        let selected = self.ids.iter().position(|id| *id == active);
        self.select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(selected, cx);
        });
    }

    /// The select of the set, after its `Item set:` label.
    fn render(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let selector = format!(
            "compare-items-{}-{}",
            self.kind.label().to_lowercase().replace(' ', "-"),
            if self.primary { "primary" } else { "compared" }
        );
        div()
            .flex()
            .items_center()
            .gap(px(4.9))
            .text_size(theme.text.compact)
            .child(format!("{}:", self.kind.label()))
            .child(
                div()
                    .debug_selector(move || selector.clone())
                    .min_w(px(160.))
                    .child(self.select.clone()),
            )
    }
}

/// The four set selects of the view.
pub(super) struct SideSets {
    selects: [SetSelect; 4],
}

impl SideSets {
    pub(super) fn new(cx: &mut Context<CompareItems>) -> (Self, Vec<Subscription>) {
        let selects = [
            SetSelect::new(SetKind::Item, true, cx),
            SetSelect::new(SetKind::Item, false, cx),
            SetSelect::new(SetKind::Tree, true, cx),
            SetSelect::new(SetKind::Tree, false, cx),
        ];
        let subscriptions = (0..selects.len())
            .map(|at| {
                cx.subscribe(&selects[at].select, move |view, _, event, cx| {
                    if let SelectEvent::Change(index) = *event {
                        view.select_set(at, index, cx);
                    }
                })
            })
            .collect();
        (Self { selects }, subscriptions)
    }

    pub(super) fn sync(&mut self, primary: &BuildView, compared: &BuildView, cx: &mut App) {
        for select in &mut self.selects {
            let build = if select.primary { primary } else { compared };
            select.sync(build, cx);
        }
    }

    /// The row of the selects of `kind`: the active build left, the compared build right.
    pub(super) fn render_row(&self, kind: SetKind, cx: &App) -> impl IntoElement + use<> {
        let mut row = super::columns();
        for select in self.selects.iter().filter(|select| select.kind == kind) {
            row = row.child(select.render(cx));
        }
        row
    }
}

impl CompareItems {
    /// Selects the set at `index` of the select at `at`: an edit of the active build or of the
    /// compared build.
    fn select_set(&mut self, at: usize, index: usize, cx: &mut Context<Self>) {
        let Some(select) = self.sets.selects.get(at) else {
            return;
        };
        let Some(&id) = select.ids.get(index) else {
            return;
        };
        match (select.kind, select.primary) {
            (SetKind::Item, true) => self.store(cx).update(cx, |store, cx| {
                store.run_edit(move |wb| wb.set_active_item_set(id), cx);
            }),
            (SetKind::Tree, true) => self.store(cx).update(cx, |store, cx| {
                store.run_edit(move |wb| wb.set_active_spec(id), cx);
            }),
            (kind, false) => {
                let selection = match kind {
                    SetKind::Item => LoadoutSelection {
                        item_set: Some(id),
                        ..LoadoutSelection::default()
                    },
                    SetKind::Tree => LoadoutSelection {
                        tree_spec: Some(id),
                        ..LoadoutSelection::default()
                    },
                };
                self.model.update(cx, |model, cx| {
                    model.edit(ComparedEdit::Sets { selection }, cx);
                });
            }
        }
    }
}
