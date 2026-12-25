//! The Compare page (upstream `CompareTab.lua`): the pinned build or another build beside the
//! active build, with its sets, its main skill, and one view for each subject.

pub(crate) mod bars;
pub(crate) mod builds;
mod calcs;
pub(crate) mod config;
mod import;
mod item_diffs;
mod items;
mod layout;
pub(crate) mod model;
pub(crate) mod power;
mod skills;
mod summary;
#[cfg(test)]
mod tests;
mod tree;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Pixels, ScrollHandle,
    Subscription, Window, prelude::*, px,
};
use rubigo::IconName;

pub use model::{ComparedBuilds, ComparedBuildsChanged};

use self::bars::CompareBars;
use self::calcs::CompareCalcs;
use self::config::CompareConfig;
use self::import::{ImportCompare, ImportCompareClosed};
use self::items::{BuySimilarRequest, CompareItems};
use self::power::ComparePower;
use self::skills::CompareSkills;
use self::summary::CompareSummary;
use self::tree::CompareTree;
use crate::dialogs::trade::{BuySimilarDialog, TradeDialogClosed};
use crate::session::SessionController;
use crate::sidebar::SidebarPanel;
use crate::tabs::tree::{TreeTab, TreeTabEvent};

/// A view of the Compare page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareSubView {
    /// The stats of both builds.
    Summary,
    /// The passive trees.
    Tree,
    /// The items of each slot.
    Items,
    /// The socket groups.
    Skills,
    /// The calculation sections.
    Calcs,
    /// The configuration options.
    Config,
    /// The change of one stat from each part of the compared build.
    Power,
}

impl CompareSubView {
    /// Every view, in the order of the buttons.
    pub const ALL: [Self; 7] = [
        Self::Summary,
        Self::Tree,
        Self::Items,
        Self::Skills,
        Self::Calcs,
        Self::Config,
        Self::Power,
    ];

    /// Label of the button of the view.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Summary => "Stats",
            Self::Tree => "Tree",
            Self::Items => "Gear",
            Self::Skills => "Skills",
            Self::Calcs => "Calcs",
            Self::Config => "Config",
            Self::Power => "Power",
        }
    }

    const fn icon(self) -> IconName {
        match self {
            Self::Summary => IconName::Activity,
            Self::Tree => IconName::Waypoints,
            Self::Items => IconName::Shirt,
            Self::Skills => IconName::Gem,
            Self::Calcs => IconName::Calculator,
            Self::Config => IconName::SlidersHorizontal,
            Self::Power => IconName::BicepsFlexed,
        }
    }

    const fn id(self) -> &'static str {
        match self {
            Self::Summary => "compare-view-summary",
            Self::Tree => "compare-view-tree",
            Self::Items => "compare-view-items",
            Self::Skills => "compare-view-skills",
            Self::Calcs => "compare-view-calcs",
            Self::Config => "compare-view-config",
            Self::Power => "compare-view-power",
        }
    }
}

/// The Compare tab view. The views keep their state while another view shows.
pub struct CompareTab {
    session: Entity<SessionController>,
    model: Entity<ComparedBuilds>,
    shown: CompareSubView,
    visible: bool,
    /// Width of the page in the last frame.
    page_width: Pixels,
    side_scroll: ScrollHandle,
    bars: CompareBars,
    import: Option<(Entity<ImportCompare>, Subscription)>,
    /// Buy Similar of a compared item.
    buy: Option<(Entity<BuySimilarDialog>, Subscription)>,
    summary: Entity<CompareSummary>,
    pub(crate) power: Entity<ComparePower>,
    tree: Entity<CompareTree>,
    skills: Entity<CompareSkills>,
    items: Entity<CompareItems>,
    calcs: Entity<CompareCalcs>,
    config: Entity<CompareConfig>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TreeTabEvent> for CompareTab {}

impl CompareTab {
    /// The Compare page of the build of `session`. `sidebar` keeps the pinned build.
    /// `passive_tree` draws the tree of the active build around a jewel socket.
    pub fn new(
        session: Entity<SessionController>,
        sidebar: Entity<SidebarPanel>,
        passive_tree: Entity<TreeTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let model = cx.new(|cx| ComparedBuilds::new(session.clone(), sidebar, cx));
        let summary = cx.new(|cx| CompareSummary::new(model.clone(), cx));
        let power = cx.new(|cx| ComparePower::new(model.clone(), window, cx));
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
            page_width: px(0.),
            side_scroll: ScrollHandle::new(),
            bars,
            import: None,
            buy: None,
            summary,
            power,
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
        for tree in self.shown_trees(cx) {
            tree.update(cx, TreeTab::dismiss_popups);
        }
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
        let power = self.visible && self.shown == CompareSubView::Power;
        self.power.update(cx, |view, cx| view.set_active(power, cx));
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

    /// Whether the "Add a build to compare" dialog is open.
    #[must_use]
    pub const fn is_import_open(&self) -> bool {
        self.import.is_some()
    }

    /// Opens the "Add a build to compare" dialog for the game of the active build.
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
}
