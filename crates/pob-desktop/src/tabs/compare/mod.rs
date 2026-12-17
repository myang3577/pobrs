//! The Compare tab of upstream `CompareTab.lua`: other builds beside the active build, with their
//! sets, main skill, and the Summary, Tree, Skills, Items, Calcs, and Config views.

mod calcs;
mod config;
mod items;
pub(crate) mod model;
mod skills;
mod summary;
mod tree;

use gpui::{AnyElement, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use rubigo::{Tab, Tabs, Theme};

pub use model::{ComparedBuilds, ComparedBuildsChanged};

use self::calcs::CompareCalcs;
use self::config::CompareConfig;
use self::items::CompareItems;
use self::skills::CompareSkills;
use self::summary::CompareSummary;
use self::tree::CompareTree;
use crate::widgets::form;
use crate::workbench::WorkbenchStore;

/// A view of the Compare tab, in the order of upstream's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareSubView {
    /// The stats of both builds and the compare power report.
    Summary,
    /// The passive trees.
    Tree,
    /// The socket groups.
    Skills,
    /// The items of each slot.
    Items,
    /// The calculation sections.
    Calcs,
    /// The configuration options.
    Config,
}

impl CompareSubView {
    /// Every view, in the order of the buttons.
    pub const ALL: [Self; 6] = [
        Self::Summary,
        Self::Tree,
        Self::Skills,
        Self::Items,
        Self::Calcs,
        Self::Config,
    ];

    /// Label of the button of the view.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Summary => "Summary",
            Self::Tree => "Tree",
            Self::Skills => "Skills",
            Self::Items => "Items",
            Self::Calcs => "Calcs",
            Self::Config => "Config",
        }
    }
}

/// The Compare tab view. The views keep their state while another view shows.
pub struct CompareTab {
    store: Entity<WorkbenchStore>,
    model: Entity<ComparedBuilds>,
    shown: CompareSubView,
    summary: Entity<CompareSummary>,
    tree: Entity<CompareTree>,
    skills: Entity<CompareSkills>,
    items: Entity<CompareItems>,
    calcs: Entity<CompareCalcs>,
    config: Entity<CompareConfig>,
    _subscriptions: Vec<gpui::Subscription>,
}

impl CompareTab {
    /// The Compare tab of the build of `store`.
    pub fn new(store: Entity<WorkbenchStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let model = cx.new(|cx| ComparedBuilds::new(store.clone(), cx));
        let summary = cx.new(|cx| CompareSummary::new(model.clone(), window, cx));
        let tree = cx.new(|cx| CompareTree::new(model.clone(), window, cx));
        let skills = cx.new(|cx| CompareSkills::new(model.clone(), window, cx));
        let items = cx.new(|cx| CompareItems::new(model.clone(), window, cx));
        let calcs = cx.new(|cx| CompareCalcs::new(model.clone(), window, cx));
        let config = cx.new(|cx| CompareConfig::new(model.clone(), window, cx));
        let subscriptions = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe(&store, |_, _, cx| cx.notify()),
        ];
        Self {
            store,
            model,
            shown: CompareSubView::Summary,
            summary,
            tree,
            skills,
            items,
            calcs,
            config,
            _subscriptions: subscriptions,
        }
    }

    /// The compared builds.
    #[must_use]
    pub const fn model(&self) -> &Entity<ComparedBuilds> {
        &self.model
    }

    /// The shown view.
    #[must_use]
    pub const fn shown(&self) -> CompareSubView {
        self.shown
    }

    /// Shows `view`.
    pub fn show(&mut self, view: CompareSubView, cx: &mut Context<Self>) {
        self.shown = view;
        cx.notify();
    }

    /// Sets whether the tab shows, so that the compared builds load while it shows.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.model
            .update(cx, |model, cx| model.set_shown(shown, cx));
    }

    /// Whether a dialog of the tab is open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &gpui::App) -> bool {
        self.tree.read(cx).has_open_modal(cx)
    }

    /// The passive trees that the tab shows.
    pub(crate) fn shown_trees(&self, cx: &gpui::App) -> Vec<Entity<crate::tabs::tree::TreeTab>> {
        if self.shown == CompareSubView::Tree && self.model.read(cx).compared().is_some() {
            self.tree.read(cx).trees()
        } else {
            Vec::new()
        }
    }

    /// The open dialogs of the shown Tree view, which the shell draws over the whole window.
    pub(crate) fn tree_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.shown_trees(cx).is_empty() {
            return Vec::new();
        }
        self.tree.update(cx, CompareTree::render_dialogs)
    }

    fn render_view_tabs(&self, cx: &Context<Self>) -> impl IntoElement {
        Tabs::new("compare-views").children(CompareSubView::ALL.into_iter().map(|view| {
            Tab::new(("compare-view", view as usize), view.label())
                .selected(self.shown == view)
                .on_click(cx.listener(move |tab, _, _, cx| tab.show(view, cx)))
        }))
    }

    fn render_view(&self) -> AnyElement {
        match self.shown {
            CompareSubView::Summary => self.summary.clone().into_any_element(),
            CompareSubView::Tree => self.tree.clone().into_any_element(),
            CompareSubView::Skills => self.skills.clone().into_any_element(),
            CompareSubView::Items => self.items.clone().into_any_element(),
            CompareSubView::Calcs => self.calcs.clone().into_any_element(),
            CompareSubView::Config => self.config.clone().into_any_element(),
        }
    }

    fn render_empty(cx: &Context<Self>) -> impl IntoElement {
        div()
            .py(px(28.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.))
            .child("No comparison build loaded.")
            .child(form::muted(
                "Click Import... above to import a build to compare against.",
                cx,
            ))
    }
}

impl Render for CompareTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let model = self.model.read(cx);
        let shows = self.store.read(cx).build().is_some() && model.compared().is_some();
        let error = model.error().map(str::to_owned);
        div()
            .id("compare-tab")
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .p(px(14.))
            .gap(px(7.))
            .text_color(theme.colors.text)
            .when_some(error, |tab, error| tab.child(form::error_banner(error)))
            .when(!shows, |tab| tab.child(Self::render_empty(cx)))
            .when(shows, |tab| {
                tab.child(self.render_view_tabs(cx)).child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .child(self.render_view()),
                )
            })
    }
}
