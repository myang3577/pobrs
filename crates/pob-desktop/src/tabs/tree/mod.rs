//! The Tree tab: the passive tree in the in-game art, with pan, zoom, the hover tooltip,
//! allocation with path and Shift-trace previews, toolbar tools, overlays, node choice pickers,
//! Power Report drawer, and the `PoE` 1 Timeless Jewel Finder.

pub mod canvas;
pub(crate) mod choices;
mod frame;
pub(crate) mod interaction;
pub(crate) mod model;
pub(crate) mod overlay;
pub(crate) mod raster;
mod recipe;
pub(crate) mod role;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
pub(in crate::tabs) mod tests;
pub(crate) mod tiles;
pub(crate) mod timeless;
pub(crate) mod toolbar;

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Task, Window,
    prelude::*,
};
use pob_core::Game;
use pob_tree_model::scene::PointerMarks;
use pob_tree_model::search::MatchStep;
use rubigo::{TextInput, TextInputEvent};

use self::canvas::CanvasLayers;
use self::canvas::view::TreeView;
use self::choices::ChoicesState;
use self::interaction::PointerState;
use self::interaction::diff::DiffState;
pub use self::interaction::keys::{
    ClearPointer, PanLeft, PanRight, ResetView, SEARCH_CONTEXT, SearchPrev, TREE_CONTEXT, ZoomIn,
    ZoomInFast, ZoomOut, ZoomOutFast, bind_keys,
};
use self::interaction::saved_view::SavedViewSync;
use self::interaction::search::SearchState;
use self::model::{BuildTree, OverlayMarks, TreeData};
use self::overlay::mastery::MasterySelectorState;
use self::overlay::power_report::PowerReportState;
use self::overlay::socket_popover::SocketPopoverState;
use self::overlay::tooltip::LockedTreeTooltip;
use self::raster::art_cache::TreeArtCache;
use self::recipe::EmotionIcons;
use self::role::{ComparedMarks, TreeRole};
use self::timeless::TimelessFinderHost;
use self::toolbar::alloc_mode::{AllocModeSelectState, DEFAULT_WEAPON_SET_COUNT};
use self::toolbar::power::NodePowerState;
use self::toolbar::reset::ResetTreeState;
use self::toolbar::spec_compare::SpecCompareState;
use self::toolbar::spec_select::SpecSelectState;
use self::toolbar::version::TreeVersionState;
use crate::dialogs::sets::{SetManagerEvent, TreeSpecManagerModal};
use crate::header::PendingClassChange;
use crate::session::SessionController;
use crate::widgets::keywords::TooltipLock;

pub(crate) const EMPTY_TEXT: &str =
    "Game data is unavailable for the active game. See Import/Export for details.";

/// Events emitted by [`TreeTab`] to the root shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeTabEvent {
    /// User changed the `PoE` 2 passive allocation mode on the tree toolbar.
    AllocModeChanged(u32),
    /// User clicked a class start or ascendancy node that requires confirmation before switching.
    RequestClassChange(PendingClassChange),
    /// User chose "Edit jewel" in the menu of a socket: edit the build item with this ID.
    EditItem(u32),
}

pub(crate) struct LoadedTree {
    pub(crate) data: Arc<TreeData>,
    pub(crate) build: BuildTree,
}

/// The Tree tab view.
pub struct TreeTab {
    pub(crate) session: Entity<SessionController>,
    pub(crate) role: TreeRole,
    compared_marks: Option<ComparedMarks>,
    pub(crate) tree: Option<LoadedTree>,
    wanted: Option<(Game, Option<String>)>,
    pub(crate) loading: Option<Task<()>>,
    build_revision: u64,
    shown_generation: Option<u64>,
    pub(crate) view: TreeView,
    pub(crate) pending_focus: Option<u32>,
    pub(crate) saved_view: SavedViewSync,
    /// The node that the next frame centers, after it restores the saved camera of a new build.
    pending_center: Option<u32>,
    pub(crate) pointer: PointerState,
    pub(crate) tooltip_lock: TooltipLock<LockedTreeTooltip>,
    pub(crate) marks: Arc<PointerMarks>,
    pub(crate) base_revision: u64,
    pub(crate) overlay_revision: u64,
    layers: CanvasLayers,
    clock_start: Instant,
    ring_clock: f64,
    ring_timer: Option<Task<()>>,
    pub(crate) alloc_mode: u32,
    pub(crate) alloc_mode_select: AllocModeSelectState,
    pub(crate) emotion_icons: EmotionIcons,

    pub(crate) search: SearchState,
    pub(crate) search_input: Entity<TextInput>,
    pub(crate) diff: DiffState,
    pub(crate) specs: SpecSelectState,
    pub(crate) compare: SpecCompareState,
    pub(crate) reset: ResetTreeState,
    pub(crate) version: TreeVersionState,
    pub(crate) power: NodePowerState,
    pub(crate) power_report: PowerReportState,
    pub(crate) mastery: MasterySelectorState,
    pub(crate) socket_popover: SocketPopoverState,
    pub(crate) choices: ChoicesState,
    pub(crate) timeless: TimelessFinderHost,
    pub(crate) spec_manager: Option<(Entity<TreeSpecManagerModal>, Subscription)>,

    pub(crate) focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TreeTabEvent> for TreeTab {}

impl TreeTab {
    /// The Tree tab of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_role(session, TreeRole::Tab, window, cx)
    }

    pub(crate) fn with_role(
        session: Entity<SessionController>,
        role: TreeRole,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_game = session.read(cx).active_game();
        let search_input = cx.new(|cx| TextInput::search(window, cx).compact());
        let specs = SpecSelectState::new(&session, Self::open_spec_manager, cx);
        let compare = SpecCompareState::new(
            |t: &mut Self| &mut t.compare,
            Self::on_compare_changed,
            Self::open_spec_manager,
            cx,
        );
        let version = TreeVersionState::new(|t: &mut Self| &mut t.version, cx);
        let alloc_mode_select = AllocModeSelectState::new(Self::on_alloc_mode_selected, cx);
        let power = NodePowerState::new(
            initial_game,
            window,
            |t: &mut Self| &mut t.power,
            Self::on_power_settings_changed,
            cx,
        );
        let power_report = PowerReportState::new(|t: &mut Self| &mut t.power_report, cx);
        let choices = ChoicesState::new(
            |t: &mut Self| &mut t.choices.attribute,
            |t: &mut Self| &mut t.choices.variant,
            |t: &mut Self| &mut t.choices.tattoo,
            window,
            cx,
        );
        let mut subscriptions = wire_tab_subscriptions(&session, &search_input, window, cx);
        if let TreeRole::Compare { compared, .. } | TreeRole::Compared(compared) = &role {
            subscriptions.push(cx.observe(compared, |tab, _, cx| {
                tab.sync_compared_marks(cx);
                tab.sync(cx);
            }));
        }

        let mut tab = Self {
            session,
            role,
            compared_marks: None,
            tree: None,
            wanted: None,
            loading: None,
            build_revision: 0,
            shown_generation: None,
            view: TreeView::default(),
            pending_focus: None,
            saved_view: SavedViewSync::default(),
            pending_center: None,
            pointer: PointerState::default(),
            tooltip_lock: TooltipLock::default(),
            marks: Arc::default(),
            base_revision: 0,
            overlay_revision: 0,
            layers: CanvasLayers::default(),
            clock_start: Instant::now(),
            ring_clock: 0.0,
            ring_timer: None,
            alloc_mode: 0,
            alloc_mode_select,
            emotion_icons: EmotionIcons::default(),
            search: SearchState::default(),
            search_input,
            diff: DiffState::default(),
            specs,
            compare,
            reset: ResetTreeState::default(),
            version,
            power,
            power_report,
            mastery: MasterySelectorState::default(),
            socket_popover: SocketPopoverState::default(),
            choices,
            timeless: TimelessFinderHost::default(),
            spec_manager: None,
            focus_handle: cx.focus_handle().tab_stop(true),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// Whether the tab shows a tree.
    #[must_use]
    pub fn has_tree(&self) -> bool {
        self.tree.is_some()
    }

    /// Whether any tree-owned modal dialog is open.
    #[must_use]
    pub fn has_open_modal(&self) -> bool {
        self.mastery.is_open()
            || self.choices.has_open_modal()
            || self.reset.is_open()
            || self.version.has_open_modal()
            || self.timeless.is_open()
            || self.spec_manager.is_some()
    }

    /// Whether the `Manage Passive Trees` dialog is open.
    #[must_use]
    pub const fn is_spec_manager_open(&self) -> bool {
        self.spec_manager.is_some()
    }

    /// Opens the `Manage Passive Trees` dialog.
    pub fn open_spec_manager(&mut self, cx: &mut Context<Self>) {
        if self.spec_manager.is_some() {
            return;
        }
        let session = self.session.clone();
        let modal = cx.new(|cx| TreeSpecManagerModal::new(session, true, cx));
        let sub = cx.subscribe(&modal, |this, _, _: &SetManagerEvent, cx| {
            this.spec_manager = None;
            cx.notify();
        });
        self.spec_manager = Some((modal, sub));
        cx.notify();
    }

    /// Closes the `Manage Passive Trees` dialog if open.
    pub fn close_spec_manager(&mut self, cx: &mut Context<Self>) {
        if self.spec_manager.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn on_camera_changed(&mut self, cx: &mut Context<Self>) {
        if self.role.shows_active()
            && let Some(tree) = &self.tree
            && let Some(saved) = self.view.saved(&tree.build.graph)
        {
            self.saved_view
                .schedule_camera(self.session.clone(), saved, cx);
        }
    }

    pub(crate) fn on_search_query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        let build = self.tree.as_ref().map(|t| &t.build);
        self.search.set_query(query.clone(), build);
        self.save_search(query, cx);
        self.refresh_overlay_marks();
        cx.notify();
    }

    pub(crate) fn on_compare_changed(&mut self, cx: &mut Context<Self>) {
        self.compare.sync(
            &self.session,
            |t: &mut Self| &mut t.compare,
            Self::on_compare_loaded,
            cx,
        );
        self.refresh_overlay_marks();
        cx.notify();
    }

    fn on_compare_loaded(&mut self, cx: &mut Context<Self>) {
        self.refresh_overlay_marks();
        cx.notify();
    }

    fn on_power_settings_changed(&mut self, cx: &mut Context<Self>) {
        self.refresh_power(cx);
        self.refresh_overlay_marks();
        cx.notify();
    }

    fn on_power_loaded(&mut self, cx: &mut Context<Self>) {
        self.power_report.clear_hover();
        self.refresh_overlay_marks();
        cx.notify();
    }

    pub(crate) fn set_power_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.power.set_shown(shown, cx);
        self.refresh_power(cx);
        self.refresh_overlay_marks();
        cx.notify();
    }

    pub(crate) fn refresh_power(&mut self, cx: &mut Context<Self>) {
        self.power.refresh(
            &self.session,
            self.alloc_mode,
            |t: &mut Self| &mut t.power,
            Self::on_power_loaded,
            cx,
        );
    }

    /// Reapplies search, spec-compare, power heatmap, and power-report focus marks onto
    /// `tree.build.marks` and bumps `base_revision` when anything changed.
    pub(crate) fn refresh_overlay_marks(&mut self) {
        let (spec_compare, compare_only_nodes) = self.spec_compare_overlay_and_views();
        if let Some(tree) = &self.tree {
            self.power.sync_heatmap(&tree.build.graph);
        }
        let overlay = OverlayMarks {
            spec_compare,
            compare_only_nodes,
            power: self.power.heatmap().cloned(),
            focused: self.power_report.focused_node(),
            matches: self.search.matches().to_vec(),
            current_match: self.search.current(),
        };
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.build.apply_overlay(&overlay) {
            self.bump_base();
        }
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (game, loaded, version, generation) = {
            let session = self.session.read(cx);
            let game = session.active_game();
            // A compared build shows on the tree of the active build.
            let version = session.build().and_then(|b| b.tree_version.clone());
            (
                game,
                session.is_data_loaded(game),
                version,
                session.build_generation(),
            )
        };
        let revision = self.shown_revision(cx);
        let build = self.shown_build(cx).cloned();

        let weapon_set_count = build
            .as_ref()
            .map_or(DEFAULT_WEAPON_SET_COUNT, |b| b.sets.weapon_set_count);
        let alloc_mode_changed = self.sync_alloc_mode(weapon_set_count, cx);
        self.power.sync_game(game, cx);
        self.specs.sync(build.as_ref(), generation, revision, cx);
        self.version.sync(
            build.as_ref().and_then(|b| b.sets.tree_versions.as_ref()),
            cx,
        );
        self.reset
            .sync_scope(generation, build.as_ref().map_or(1, |b| b.sets.active_spec));
        self.choices.sync_generation(generation);
        self.timeless.sync_generation(generation, cx);

        let is_alloc = |id: u32| {
            build
                .as_ref()
                .is_some_and(|b| b.allocated_nodes.contains(&id))
        };
        self.mastery.sync(generation, build.is_some(), is_alloc);
        self.socket_popover.sync(generation, is_alloc);
        self.power_report.sync(
            generation,
            self.power.metric(),
            self.power.report_open(),
            is_alloc,
        );
        self.compare.sync(
            &self.session,
            |t: &mut Self| &mut t.compare,
            Self::on_compare_loaded,
            cx,
        );

        let wanted = loaded.then_some((game, version));
        if wanted != self.wanted {
            self.wanted.clone_from(&wanted);
            self.load(wanted.map(|(game, _)| game), cx);
            return;
        }
        if revision != self.build_revision {
            self.read_build(cx);
        } else if alloc_mode_changed {
            self.refresh_power(cx);
            self.refresh_overlay_marks();
            self.refresh_hover(cx);
            cx.notify();
        }
    }

    fn load(&mut self, game: Option<Game>, cx: &mut Context<Self>) {
        self.tree = None;
        self.shown_generation = None;
        self.view.clear_tree();
        self.saved_view.clear();
        self.layers.clear();
        self.pointer = PointerState::default();
        self.tooltip_lock.clear();
        self.marks = Arc::default();
        self.diff.clear_preview();
        let Some(game) = game else {
            self.loading = None;
            cx.notify();
            return;
        };
        let art_cache = cx.default_global::<TreeArtCache>().clone();
        let task = self
            .session
            .read(cx)
            .query(move |session| TreeData::load(session, game, &art_cache), cx);
        self.loading = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |tab, cx| {
                tab.loading = None;
                match result {
                    Ok(Some(data)) => {
                        let data = Arc::new(data);
                        let build = BuildTree::new(&data, tab.shown_build(cx));
                        tab.tree = Some(LoadedTree { data, build });
                        tab.build_revision = tab.shown_revision(cx);
                        tab.shown_generation = None;
                        if let Some(tree) = &tab.tree {
                            tab.search.recompute(Some(&tree.build));
                        }
                        tab.refresh_power(cx);
                        tab.sync_compared_marks(cx);
                        tab.bump_base();
                        tab.warm_art(cx);
                    }
                    Ok(None) => {}
                    Err(err) => tab.session.update(cx, |session, cx| {
                        session.set_error(format!("Could not load the passive tree: {err}"), cx);
                    }),
                }
                cx.notify();
            });
        }));
    }

    fn read_build(&mut self, cx: &mut Context<Self>) {
        self.build_revision = self.shown_revision(cx);
        let build = self.shown_build(cx).cloned();
        let mut new_class = false;
        if let Some(tree) = &mut self.tree {
            let before = Arc::clone(&tree.build.marks);
            tree.build = BuildTree::new(&tree.data, build.as_ref());
            let after = &tree.build.marks;
            // The class and the ascendancy pick the background art.
            new_class = (&before.class_name, &before.ascendancy_name)
                != (&after.class_name, &after.ascendancy_name);
            self.search.recompute(Some(&tree.build));
        }
        if new_class {
            self.warm_art(cx);
        }
        self.refresh_power(cx);
        self.refresh_overlay_marks();
        self.bump_base();
        self.refresh_hover(cx);
        cx.notify();
    }

    fn bump_base(&mut self) {
        self.base_revision += 1;
        self.overlay_revision += 1;
    }
}

impl Focusable for TreeTab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn wire_tab_subscriptions(
    session: &Entity<SessionController>,
    search_input: &Entity<TextInput>,
    window: &mut Window,
    cx: &mut Context<TreeTab>,
) -> Vec<Subscription> {
    vec![
        cx.observe(session, |this, _, cx| this.sync(cx)),
        cx.subscribe_in(
            search_input,
            window,
            |this, input, event, window, cx| match *event {
                TextInputEvent::Change => {
                    let query = input.read(cx).text().to_string();
                    this.on_search_query_changed(query, cx);
                }
                TextInputEvent::Submit => this.step_search(MatchStep::Next, cx),
                TextInputEvent::Cancel => {
                    if this.search.clear() {
                        input.update(cx, |field, cx| field.set_text("", cx));
                        this.save_search(String::new(), cx);
                        this.refresh_overlay_marks();
                    }
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }
            },
        ),
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.pointer.held_ctrl = false;
                this.pointer.held_shift = false;
                this.pointer.held_primary_ctrl = false;
                this.pointer.trace = None;
                this.refresh_hover(cx);
                cx.notify();
            }
        }),
    ]
}
