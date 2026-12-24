//! The Tree view of the Compare tab (`CompareTab.lua`): the tree set and the tree version of each
//! build, the copies of the compared tree, and the trees. The overlay mode draws the compared
//! build on the tree of the active build; the other mode shows both trees side by side.

mod header;
mod version;

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, IntoElement, Render, Subscription, Window, div,
    prelude::*, px,
};
use pob_build::{LoadoutSelection, SetKind};
use pob_session::BuildView;
use pob_session::edit::sets::compare::ComparedEdit;
use rubigo::{Select, SelectEntry, SelectEvent};

use self::version::TreeVersionState;
use super::ComparedBuilds;
use crate::session::SessionController;
use crate::tabs::tree::{TreeTab, TreeTabEvent};

/// The tree set drop-down of one build, with the IDs of its entries.
struct SpecSelect {
    select: Entity<Select>,
    ids: Vec<u32>,
}

impl SpecSelect {
    fn new(id: &'static str, aria_label: &'static str, cx: &mut Context<CompareTree>) -> Self {
        let select = cx.new(|cx| {
            Select::new(id, Vec::new(), cx)
                .aria_label(aria_label)
                .compact()
        });
        Self {
            select,
            ids: Vec::new(),
        }
    }

    /// Shows the tree specs of `build`, with its active spec selected.
    fn sync(&mut self, build: Option<&BuildView>, cx: &mut App) {
        let specs = build.map_or(&[][..], |build| &build.sets.tree_specs);
        let entries = specs
            .iter()
            .map(|spec| SelectEntry::option(spec.title.clone()))
            .collect();
        self.ids = specs.iter().map(|spec| spec.id).collect();
        let active =
            build.and_then(|build| self.ids.iter().position(|&id| id == build.sets.active_spec));
        self.select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(active, cx);
        });
    }
}

/// The tree of the active build and the tree of the compared build.
struct Trees {
    active: Entity<TreeTab>,
    compared: Entity<TreeTab>,
    _subscriptions: [Subscription; 3],
}

/// The Tree view of the Compare tab. Its trees load when the view first shows.
pub(crate) struct CompareTree {
    model: Entity<ComparedBuilds>,
    session: Entity<SessionController>,
    pub(in crate::tabs::compare) overlay: bool,
    trees: Option<Trees>,
    primary_spec: SpecSelect,
    compared_spec: SpecSelect,
    primary_version: TreeVersionState,
    compared_version: TreeVersionState,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TreeTabEvent> for CompareTree {}

impl CompareTree {
    /// The view of the builds of `model`.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let session = model.read(cx).session().clone();
        let primary_spec =
            SpecSelect::new("compare-tree-primary-spec", "Active build tree set", cx);
        let compared_spec =
            SpecSelect::new("compare-tree-compared-spec", "Compared build tree set", cx);
        let primary_version = TreeVersionState::new(
            "compare-tree-primary-version",
            "Active build tree version",
            |view: &mut Self| &mut view.primary_version,
            cx,
        );
        let compared_version = TreeVersionState::new(
            "compare-tree-compared-version",
            "Compared build tree version",
            |view: &mut Self| &mut view.compared_version,
            cx,
        );
        let subscriptions = vec![
            cx.observe(&session, |view, _, cx| view.sync(cx)),
            cx.observe(&model, |view, _, cx| view.sync(cx)),
            cx.subscribe(&primary_spec.select, |view, _, event, cx| {
                if let SelectEvent::Change(index) = *event
                    && let Some(&id) = view.primary_spec.ids.get(index)
                {
                    view.session.update(cx, |session, cx| {
                        session.select_set(SetKind::TreeSpec, id, cx);
                    });
                }
            }),
            cx.subscribe(&compared_spec.select, |view, _, event, cx| {
                if let SelectEvent::Change(index) = *event
                    && let Some(&id) = view.compared_spec.ids.get(index)
                {
                    let selection = LoadoutSelection {
                        tree_spec: Some(id),
                        ..LoadoutSelection::default()
                    };
                    view.model.update(cx, |model, cx| {
                        model.edit(ComparedEdit::Sets { selection }, cx);
                    });
                }
            }),
        ];
        let mut view = Self {
            model,
            session,
            overlay: true,
            trees: None,
            primary_spec,
            compared_spec,
            primary_version,
            compared_version,
            _subscriptions: subscriptions,
        };
        view.sync(cx);
        view
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let primary = self.session.read(cx).build().cloned();
        let compared = self.model.read(cx).compared().cloned();
        self.primary_spec.sync(primary.as_ref(), cx);
        self.compared_spec.sync(compared.as_ref(), cx);
        self.primary_version.sync(
            primary.as_ref().and_then(|b| b.sets.tree_versions.as_ref()),
            cx,
        );
        self.compared_version.sync(
            compared
                .as_ref()
                .and_then(|b| b.sets.tree_versions.as_ref()),
            cx,
        );
        cx.notify();
    }

    fn ensure_trees(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.trees.is_some() {
            return;
        }
        let (session, model) = (self.session.clone(), self.model.clone());
        let active = cx.new(|cx| TreeTab::compare(session.clone(), model.clone(), window, cx));
        let compared = cx.new(|cx| TreeTab::compared(session, model, window, cx));
        let overlay = self.overlay;
        active.update(cx, |tree, cx| tree.set_compare_overlay(overlay, cx));
        self.trees = Some(Trees {
            _subscriptions: [
                cx.observe(&active, |_, _, cx| cx.notify()),
                cx.observe(&compared, |_, _, cx| cx.notify()),
                cx.subscribe(&active, |_, _, event: &TreeTabEvent, cx| {
                    cx.emit(event.clone());
                }),
            ],
            active,
            compared,
        });
    }

    /// Shows the compared build over the tree of the active build, or both trees side by side.
    pub(crate) fn set_overlay(&mut self, overlay: bool, cx: &mut Context<Self>) {
        self.overlay = overlay;
        if let Some(trees) = &self.trees {
            trees
                .active
                .update(cx, |tree, cx| tree.set_compare_overlay(overlay, cx));
        }
        cx.notify();
    }

    /// The shown trees: the tree of the active build, then the tree of the compared build.
    pub(crate) fn trees(&self) -> Vec<Entity<TreeTab>> {
        match &self.trees {
            None => Vec::new(),
            Some(trees) if self.overlay => vec![trees.active.clone()],
            Some(trees) => vec![trees.active.clone(), trees.compared.clone()],
        }
    }

    /// Whether a dialog of the view is open.
    pub(crate) fn has_open_modal(&self, cx: &App) -> bool {
        self.primary_version.has_open_modal()
            || self.compared_version.has_open_modal()
            || self
                .trees()
                .iter()
                .any(|tree| tree.read(cx).has_open_modal())
    }

    /// The open dialogs of the view, which the shell draws over the whole window.
    pub(crate) fn render_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut dialogs = Vec::new();
        let session = self.session.clone();
        let convert = Rc::new(move |version: String, keep_original, cx: &mut App| {
            session.update(cx, |session, cx| {
                session.run_edit(
                    move |session| session.convert_tree_spec(&version, keep_original),
                    cx,
                );
            });
        });
        dialogs.extend(self.primary_version.render_convert_modal(
            convert,
            |view: &mut Self| &mut view.primary_version,
            cx,
        ));
        let model = self.model.clone();
        let convert = Rc::new(move |version, keep_original, cx: &mut App| {
            let edit = ComparedEdit::ConvertTreeSpec {
                version,
                keep_original,
            };
            model.update(cx, |model, cx| model.edit(edit, cx));
        });
        dialogs.extend(self.compared_version.render_convert_modal(
            convert,
            |view: &mut Self| &mut view.compared_version,
            cx,
        ));
        for tree in self.trees() {
            dialogs.extend(tree.update(cx, |tree, cx| tree.render_dialogs(cx)));
        }
        dialogs
    }

    fn render_trees(&self) -> AnyElement {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(4.))
            .children(self.trees().into_iter().enumerate().map(|(index, tree)| {
                div()
                    .id(("compare-tree-side", index))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(tree)
            }))
            .into_any_element()
    }
}

impl Render for CompareTree {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_trees(window, cx);
        div()
            .id("compare-tree")
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .child(self.render_header(cx))
            .child(self.render_trees())
    }
}
