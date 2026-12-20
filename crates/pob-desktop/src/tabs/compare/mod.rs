//! The Compare tab of upstream `CompareTab.lua`: other builds beside the active build, with their
//! sets, main skill, and the Summary, Tree, Skills, Items, Calcs, and Config views.

pub(crate) mod bars;
mod calcs;
pub(crate) mod config;
mod import;
mod item_diffs;
mod items;
pub(crate) mod model;
mod skills;
pub(crate) mod summary;
#[cfg(test)]
mod tests;
mod tree;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, IntoElement, Render, Subscription,
    Window, div, prelude::*, px,
};
use rubigo::{Tab, Tabs, Theme};

pub use model::{ComparedBuilds, ComparedBuildsChanged};

use self::bars::CompareBars;
use self::calcs::CompareCalcs;
use self::config::CompareConfig;
use self::import::{ImportCompare, ImportCompareClosed};
use self::items::{BuySimilarRequest, CompareItems};
use self::skills::CompareSkills;
use self::summary::CompareSummary;
use self::tree::CompareTree;
use crate::dialogs::trade::{BuySimilarDialog, TradeDialogClosed};
use crate::session::SessionController;
use crate::tabs::tree::{TreeTab, TreeTabEvent};
use crate::widgets::form;

/// Side padding of a view button (`0.5rem`).
const TAB_X: f32 = 8.;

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
    session: Entity<SessionController>,
    model: Entity<ComparedBuilds>,
    shown: CompareSubView,
    visible: bool,
    bars: CompareBars,
    import: Option<(Entity<ImportCompare>, Subscription)>,
    /// Buy Similar of a compared item.
    buy: Option<(Entity<BuySimilarDialog>, Subscription)>,
    pub(crate) summary: Entity<CompareSummary>,
    tree: Entity<CompareTree>,
    skills: Entity<CompareSkills>,
    items: Entity<CompareItems>,
    calcs: Entity<CompareCalcs>,
    config: Entity<CompareConfig>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TreeTabEvent> for CompareTab {}

impl CompareTab {
    /// The Compare tab of the build of `session`. `passive_tree` draws the tree of the active build
    /// around a jewel socket.
    pub fn new(
        session: Entity<SessionController>,
        passive_tree: Entity<TreeTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let model = cx.new(|cx| ComparedBuilds::new(session.clone(), cx));
        let summary = cx.new(|cx| CompareSummary::new(model.clone(), window, cx));
        let tree = cx.new(|cx| CompareTree::new(model.clone(), window, cx));
        let skills = cx.new(|cx| CompareSkills::new(model.clone(), cx));
        let items = cx.new(|cx| CompareItems::new(model.clone(), passive_tree, window, cx));
        let calcs = cx.new(|cx| CompareCalcs::new(model.clone(), window, cx));
        let config = cx.new(|cx| CompareConfig::new(model.clone(), window, cx));
        let (bars, mut subscriptions) = CompareBars::new(&model, window, cx);
        subscriptions.push(cx.observe(&model, |tab, model, cx| {
            tab.bars.sync(&model, cx);
            cx.notify();
        }));
        subscriptions.push(cx.observe(&session, |_, _, cx| cx.notify()));
        subscriptions.push(cx.subscribe(&tree, |_, _, event: &TreeTabEvent, cx| {
            cx.emit(event.clone());
        }));
        subscriptions.push(cx.subscribe_in(
            &items,
            window,
            |tab, _, request: &BuySimilarRequest, window, cx| {
                tab.open_buy_similar(request.clone(), window, cx);
            },
        ));
        Self {
            session,
            model,
            shown: CompareSubView::Summary,
            visible: false,
            bars,
            import: None,
            buy: None,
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
        self.sync_views(cx);
        cx.notify();
    }

    /// Sets whether the tab shows, so that the compared builds load while it shows.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.visible = shown;
        self.model
            .update(cx, |model, cx| model.set_shown(shown, cx));
        self.sync_views(cx);
    }

    /// Lets the shown view calculate what it shows.
    fn sync_views(&self, cx: &mut Context<Self>) {
        let calcs = self.visible && self.shown == CompareSubView::Calcs;
        self.calcs.update(cx, |view, cx| view.set_active(calcs, cx));
        let summary = self.visible && self.shown == CompareSubView::Summary;
        self.summary
            .update(cx, |view, cx| view.set_active(summary, cx));
    }

    /// The search of the Config view while it shows, for Ctrl+F.
    pub(crate) fn config_search(&self, cx: &App) -> Option<FocusHandle> {
        (self.shown == CompareSubView::Config && self.model.read(cx).compared().is_some())
            .then(|| self.config.read(cx).search_focus(cx))
    }

    /// Whether a dialog of the tab is open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &App) -> bool {
        self.import.is_some() || self.buy.is_some() || self.tree.read(cx).has_open_modal(cx)
    }

    /// Opens Buy Similar of a compared item.
    fn open_buy_similar(
        &mut self,
        request: BuySimilarRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.session.read(cx).build().map(|build| build.game) else {
            return;
        };
        let session = self.session.clone();
        let BuySimilarRequest { raw, slot } = request;
        let dialog = cx.new(|cx| BuySimilarDialog::new(&session, raw, slot, game, window, cx));
        let subscription = cx.subscribe(&dialog, |tab, _, _: &TradeDialogClosed, cx| {
            tab.buy = None;
            cx.notify();
        });
        self.buy = Some((dialog, subscription));
        cx.notify();
    }

    /// Whether the "Import Comparison Build" popup is open.
    #[must_use]
    pub const fn is_import_open(&self) -> bool {
        self.import.is_some()
    }

    /// Opens the "Import Comparison Build" popup for the game of the active build.
    pub fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.session.read(cx).build().map(|build| build.game) else {
            return;
        };
        let model = self.model.clone();
        let popup = cx.new(|cx| ImportCompare::new(model, game, window, cx));
        let subscription = cx.subscribe(&popup, |tab, _, _: &ImportCompareClosed, cx| {
            tab.import = None;
            cx.notify();
        });
        self.import = Some((popup, subscription));
        cx.notify();
    }

    /// The dialog of the tab, which the shell draws over the whole window.
    #[must_use]
    pub fn dialog(&self) -> Option<AnyElement> {
        let import = self
            .import
            .as_ref()
            .map(|(popup, _)| popup.clone().into_any_element());
        import.or_else(|| {
            self.buy
                .as_ref()
                .map(|(dialog, _)| dialog.clone().into_any_element())
        })
    }

    /// The passive trees that the tab shows.
    pub(crate) fn shown_trees(&self, cx: &App) -> Vec<Entity<TreeTab>> {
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
                .px(px(TAB_X))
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
            .py(px(32.))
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
        let has_build = self.session.read(cx).build().is_some();
        let shows = has_build && model.compared().is_some();
        let has_compared = model.active().is_some();
        let error = model.error().map(str::to_owned);
        div()
            .id("compare-tab")
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .p(px(16.))
            .gap(px(8.))
            .text_color(theme.colors.text)
            .child(self.bars.render_builds(has_build, has_compared, cx))
            .when_some(error, |tab, error| tab.child(form::error_banner(error)))
            .when(!shows, |tab| tab.child(Self::render_empty(cx)))
            .when(shows, |tab| {
                tab.children(self.bars.render_compared(cx))
                    .child(self.render_view_tabs(cx))
                    .child(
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
