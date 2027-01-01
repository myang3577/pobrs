//! The atlas tree page of the Atlas tool: the toolbar, the canvas, and the summary panel with
//! the points, the totals, and the Atlas Masters of the open atlas tree of the
//! [`AtlasController`].

use std::sync::Arc;

use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_build::atlas::planner;
use pob_build::atlas::{AtlasLoadout, AtlasVariant};
use pob_core::Game;
use pob_data_gen::tree::atlas::AtlasTreeData;
use pob_session::AtlasSnapshot;
use pob_tree_model::search::MatchStep;
use rubigo::{Select, SelectEvent, TextInput, TextInputEvent, Theme};
use rustc_hash::FxHashMap;

use super::canvas::{AtlasCanvasData, AtlasCanvasEvent, AtlasMarks, AtlasTreeCanvas};
use super::choice::ChoiceTarget;
use super::controller::AtlasController;
use super::loadouts::LoadoutRename;
use super::masters::MasterIcons;
use super::search::AtlasSearch;
use super::sidebar::SidebarTab;
use crate::atlas::panel;
use crate::tabs::tree::interaction::keys::{StageCommand, attach_stage_keys};
use crate::tabs::tree::toolbar::{SELECT_MAX_WIDTH, clear_select_labels, sync_select_labels};

/// The game, tree version, and variant of a shown tree.
type TreeKey = (Game, String, AtlasVariant);

/// A tree that the canvas can show.
struct ShownTree {
    tree: Arc<AtlasTreeData>,
    canvas: Arc<AtlasCanvasData>,
    master_icons: MasterIcons,
}

/// The atlas tree window.
pub struct AtlasWorkspace {
    pub(super) controller: Entity<AtlasController>,
    pub(super) canvas: Option<Entity<AtlasTreeCanvas>>,
    trees: FxHashMap<TreeKey, ShownTree>,
    pub(super) shown: Option<TreeKey>,
    pub(super) loading: Option<(TreeKey, Task<()>)>,
    pub(super) search: AtlasSearch,
    /// The passive that shows when the tree is loaded.
    pub(super) awaited_passive: Option<u32>,
    pub(super) search_input: Entity<TextInput>,
    pub(super) loadout_select: Entity<Select>,
    last_loadout_labels: Vec<String>,
    /// Start node of the tree pill last clicked to fit, if any.
    pub(super) focused_tree: Option<u32>,
    /// The tab of the sidebar. Only a tree with Atlas Masters (`PoE` 2) shows the tabs.
    pub(super) sidebar_tab: SidebarTab,
    pub(super) choice: Option<ChoiceTarget>,
    pub(super) rename: Option<LoadoutRename>,
    /// The error of the tree data, which the window shows in place of the canvas.
    pub(super) data_error: Option<String>,
    canvas_subscription: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl AtlasWorkspace {
    /// The page of the atlas tree of `controller`.
    pub fn new(
        controller: Entity<AtlasController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input =
            cx.new(|cx| TextInput::search(window, cx).placeholder("Find an atlas passive"));
        let loadout_select = cx.new(|cx| {
            Select::new("atlas-loadout-select", Vec::new(), cx)
                .aria_label("Loadout")
                .fit_widest_option(SELECT_MAX_WIDTH)
        });
        let subscriptions = vec![
            cx.observe(&controller, |this, _, cx| this.sync(cx)),
            cx.subscribe(&loadout_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(index) = *event
                    && this.active_loadout(cx) != Some(index)
                {
                    this.controller
                        .update(cx, |controller, cx| controller.switch_loadout(index, cx));
                }
            }),
            cx.subscribe_in(
                &search_input,
                window,
                |this, field, event, window, cx| match event {
                    TextInputEvent::Change => {
                        let query = field.read(cx).text().to_string();
                        this.set_search(query, cx);
                    }
                    TextInputEvent::Submit => this.step_search(MatchStep::Next, cx),
                    TextInputEvent::Cancel => {
                        this.clear_search_and_pointer(cx);
                        if let Some(canvas) = &this.canvas {
                            window.focus(&canvas.focus_handle(cx), cx);
                        }
                    }
                },
            ),
            panel::observe(|_: &mut Self, cx| cx.notify(), cx),
        ];
        let mut workspace = Self {
            controller,
            canvas: None,
            trees: FxHashMap::default(),
            shown: None,
            loading: None,
            search: AtlasSearch::default(),
            awaited_passive: None,
            search_input,
            loadout_select,
            last_loadout_labels: Vec::new(),
            focused_tree: None,
            sidebar_tab: SidebarTab::Totals,
            choice: None,
            rename: None,
            data_error: None,
            canvas_subscription: None,
            _subscriptions: subscriptions,
        };
        workspace.sync(cx);
        workspace
    }

    /// The canvas of the tree, once its data loaded.
    #[must_use]
    pub const fn canvas(&self) -> Option<&Entity<AtlasTreeCanvas>> {
        self.canvas.as_ref()
    }

    /// The node search field.
    #[must_use]
    pub const fn search_input(&self) -> &Entity<TextInput> {
        &self.search_input
    }

    /// The search matches and the match that Enter stepped to.
    #[must_use]
    pub fn search_matches(&self) -> (&[u32], Option<u32>) {
        (&self.search.matches, self.search.current)
    }

    /// Whether a dialog of the window is open.
    #[must_use]
    pub const fn has_open_modal(&self) -> bool {
        self.rename.is_some()
    }

    /// The open atlas tree and the data of its tree, when both are ready.
    pub(super) fn open_tree<'a>(
        &'a self,
        cx: &'a gpui::App,
    ) -> Option<(&'a AtlasSnapshot, &'a AtlasTreeData)> {
        let snapshot = self.controller.read(cx).snapshot()?;
        let shown = self.trees.get(self.shown.as_ref()?)?;
        Some((snapshot, &shown.tree))
    }

    /// The index of the open loadout.
    pub(super) fn active_loadout(&self, cx: &gpui::App) -> Option<usize> {
        let snapshot = self.controller.read(cx).snapshot()?;
        Some(snapshot.tree.active_loadout)
    }

    /// The Master keystone icons of the shown tree.
    pub(super) fn master_icons(&self) -> Option<&MasterIcons> {
        let shown = self.trees.get(self.shown.as_ref()?)?;
        Some(&shown.master_icons)
    }

    /// Shows the sidebar tab `tab`.
    pub(super) fn show_sidebar_tab(&mut self, tab: SidebarTab, cx: &mut Context<Self>) {
        self.sidebar_tab = tab;
        cx.notify();
    }

    /// Fits the tree rooted at `root` on the canvas and marks its pill as focused.
    pub fn fit_tree(&mut self, root: u32, cx: &mut Context<Self>) {
        if let Some(canvas) = &self.canvas {
            canvas.update(cx, |canvas, cx| canvas.fit_tree(root, cx));
            self.focused_tree = Some(root);
            cx.notify();
        }
    }

    /// Fits the whole atlas on the canvas and clears the focused tree pill.
    pub fn fit_all(&mut self, cx: &mut Context<Self>) {
        if let Some(canvas) = &self.canvas {
            canvas.update(cx, AtlasTreeCanvas::fit);
            self.focused_tree = None;
            cx.notify();
        }
    }

    /// Zooms the canvas in or out one step.
    pub(super) fn zoom(&mut self, is_in: bool, cx: &mut Context<Self>) {
        if let Some(canvas) = &self.canvas {
            let zoom = if is_in {
                AtlasTreeCanvas::zoom_in
            } else {
                AtlasTreeCanvas::zoom_out
            };
            canvas.update(cx, zoom);
        }
    }

    /// Handles canvas navigation and clear actions while no dialog is open.
    pub(super) fn handle_stage_command(
        &mut self,
        command: StageCommand,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        match command {
            StageCommand::ZoomSteps(steps) => {
                if let Some(canvas) = &self.canvas {
                    canvas.update(cx, |canvas, cx| canvas.zoom_steps(steps, cx));
                }
            }
            StageCommand::ResetView => self.fit_all(cx),
            StageCommand::Pan(dx) => {
                if let Some(canvas) = &self.canvas {
                    canvas.update(cx, |canvas, cx| canvas.pan(dx, 0.0, cx));
                }
            }
            StageCommand::ClearPointer => self.clear_search_and_pointer(cx),
        }
    }

    /// Closes what is open on the tree. A key that closes nothing goes on to the window.
    pub(super) fn clear_search_and_pointer(&mut self, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        if self.choice.is_some() {
            self.set_choice_target(None, cx);
            return;
        }
        let had_search = self.search.clear();
        if had_search {
            self.search_input
                .update(cx, |input, cx| input.set_text("", cx));
            if let Some(snapshot) = self.controller.read(cx).snapshot().cloned() {
                self.update_marks(&snapshot, cx);
            }
        }
        let had_tooltip = self
            .canvas
            .as_ref()
            .is_some_and(|canvas| canvas.update(cx, AtlasTreeCanvas::clear_pointer));
        if !had_search && !had_tooltip {
            cx.propagate();
        }
        cx.notify();
    }

    /// Start node of the tree pill currently marked as focused, if any.
    #[must_use]
    pub const fn focused_tree(&self) -> Option<u32> {
        self.focused_tree
    }

    /// Follows the open atlas tree: loads the tree of its game, version, and variant, and shows
    /// its allocation, choices, and search matches.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.controller.read(cx).snapshot().cloned() else {
            clear_select_labels(&self.loadout_select, &mut self.last_loadout_labels, cx);
            cx.notify();
            return;
        };
        let labels = snapshot
            .tree
            .loadouts
            .iter()
            .map(|loadout| loadout.name.clone())
            .collect();
        sync_select_labels(
            &self.loadout_select,
            &mut self.last_loadout_labels,
            labels,
            Some(snapshot.tree.active_loadout),
            cx,
        );
        let key = (
            snapshot.tree.game,
            snapshot.tree.tree_version.clone(),
            snapshot.tree.variant,
        );
        if self.trees.contains_key(&key) {
            self.show_tree(key, cx);
        } else {
            self.load_tree(key, cx);
        }
        self.update_marks(&snapshot, cx);
        self.show_awaited_passive(cx);
        cx.notify();
    }

    /// Reads the tree of `key` and its art in the background, then shows it.
    fn load_tree(&mut self, key: TreeKey, cx: &mut Context<Self>) {
        if self
            .loading
            .as_ref()
            .is_some_and(|(loading, _)| *loading == key)
        {
            return;
        }
        let session = self.controller.read(cx).session().clone();
        let tree = match session.with_tree_data(|tree| Arc::new(tree.clone())) {
            Ok(tree) => tree,
            Err(err) => {
                self.data_error = Some(err.to_string());
                return;
            }
        };
        let load = AtlasCanvasData::load(Arc::clone(&tree), session.assets().clone(), cx);
        let icons = MasterIcons::load(Arc::clone(&tree), session.assets().clone(), cx);
        let loaded_key = key.clone();
        let task = cx.spawn(async move |this, cx| {
            let result = load.await;
            let master_icons = icons.await;
            let _ = this.update(cx, |this, cx| {
                this.loading = None;
                match result {
                    Ok(canvas) => {
                        let shown = ShownTree {
                            tree,
                            canvas,
                            master_icons,
                        };
                        this.trees.insert(loaded_key.clone(), shown);
                        this.sync(cx);
                    }
                    Err(err) => {
                        this.data_error = Some(err.to_string());
                        cx.notify();
                    }
                }
            });
        });
        self.loading = Some((key, task));
    }

    /// Shows the loaded tree of `key` on the canvas.
    fn show_tree(&mut self, key: TreeKey, cx: &mut Context<Self>) {
        if self.shown.as_ref() == Some(&key) {
            return;
        }
        let Some(shown) = self.trees.get(&key) else {
            return;
        };
        let data = Arc::clone(&shown.canvas);
        self.set_choice_target(None, cx);
        self.data_error = None;
        self.focused_tree = None;
        if let Some(canvas) = &self.canvas {
            canvas.update(cx, |canvas, cx| canvas.set_data(data, cx));
        } else {
            let canvas = cx.new(|cx| AtlasTreeCanvas::new(data, cx));
            self.canvas_subscription = Some(cx.subscribe(
                &canvas,
                |this, _, event: &AtlasCanvasEvent, cx| match *event {
                    AtlasCanvasEvent::NodeClicked(id) => this.click_node(id, cx),
                    AtlasCanvasEvent::PopupLeft => this.set_choice_target(None, cx),
                },
            ));
            self.canvas = Some(canvas);
        }
        self.shown = Some(key);
    }

    /// Shows the allocation, the choices, and the search matches of `snapshot`, and previews
    /// paths over its active loadout.
    pub(super) fn update_marks(&mut self, snapshot: &AtlasSnapshot, cx: &mut Context<Self>) {
        let (Some(canvas), Some(shown)) = (
            self.canvas.clone(),
            self.shown.as_ref().and_then(|key| self.trees.get(key)),
        ) else {
            return;
        };
        let loadout = snapshot.tree.active().cloned().unwrap_or_default();
        let allocated = planner::allocated_nodes(&shown.tree, &loadout)
            .into_iter()
            .collect();
        self.search.update(shown.canvas.graph(), &allocated);
        let marks = AtlasMarks {
            allocated,
            choices: loadout.choices.iter().map(|(&k, &v)| (k, v)).collect(),
            matches: self.search.matches.clone(),
            current_match: self.search.current,
        };
        // The open popup follows the change, and closes when its node is refunded.
        let choice = self
            .choice
            .as_ref()
            .map(|open| open.node_id)
            .filter(|&id| planner::is_allocated(&shown.tree, &loadout, id))
            .and_then(|id| ChoiceTarget::of(&shown.tree, &loadout, id));
        let tree = Arc::clone(&shown.tree);
        canvas.update(cx, |canvas, cx| {
            canvas.set_marks(marks, cx);
            canvas.set_path_preview(path_preview(tree, loadout), cx);
        });
        self.set_choice_target(choice, cx);
    }

    /// Allocates the path to an unallocated node, opens the choice of an allocated choice node,
    /// and refunds another allocated node.
    pub(super) fn click_node(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some((snapshot, tree)) = self.open_tree(cx) else {
            return;
        };
        let Some(loadout) = snapshot.tree.active() else {
            return;
        };
        if !planner::is_allocated(tree, loadout, id) {
            self.controller
                .update(cx, |controller, cx| controller.allocate(id, cx));
            return;
        }
        if let Some(target) = ChoiceTarget::of(tree, loadout, id) {
            self.set_choice_target(Some(target), cx);
            return;
        }
        self.controller
            .update(cx, |controller, cx| controller.refund(id, cx));
    }

    pub(super) fn set_search(&mut self, query: String, cx: &mut Context<Self>) {
        let Some(snapshot) = self.controller.read(cx).snapshot().cloned() else {
            return;
        };
        if let Some(shown) = self.shown.as_ref().and_then(|key| self.trees.get(key)) {
            let loadout = snapshot.tree.active().cloned().unwrap_or_default();
            let allocated = planner::allocated_nodes(&shown.tree, &loadout)
                .into_iter()
                .collect();
            self.search
                .set_query(query, shown.canvas.graph(), &allocated);
        }
        self.update_marks(&snapshot, cx);
        cx.notify();
    }

    /// Steps to the next or previous search match and centers it.
    pub(super) fn step_search(&mut self, step: MatchStep, cx: &mut Context<Self>) {
        let Some(id) = self.search.step(step) else {
            return;
        };
        if let Some(snapshot) = self.controller.read(cx).snapshot().cloned() {
            self.update_marks(&snapshot, cx);
        }
        if let Some(canvas) = &self.canvas {
            canvas.update(cx, |canvas, cx| canvas.center_on(id, cx));
        }
        cx.notify();
    }

    /// The dialog of the window, if one is open.
    #[must_use]
    pub fn dialog(&self, cx: &Context<Self>) -> Option<AnyElement> {
        self.render_rename(cx)
    }

    /// Closes the open dialog of the window.
    pub fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        cx.notify();
    }
}

/// A path preview over a snapshot of the tree and the active loadout.
fn path_preview(tree: Arc<AtlasTreeData>, loadout: AtlasLoadout) -> impl Fn(u32) -> Vec<u32> {
    move |id| planner::path_to(&tree, &loadout, id).unwrap_or_default()
}

impl Render for AtlasWorkspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let message = || {
            div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .p(px(16.))
        };
        let body = match (&self.canvas, &self.data_error) {
            (Some(canvas), None) => div().size_full().child(canvas.clone()),
            (_, Some(error)) => message()
                .text_color(theme.colors.danger)
                .child(error.clone()),
            (None, None) => message()
                .text_color(theme.colors.text_muted)
                .child("Loading atlas tree…"),
        };
        let error = self.controller.read(cx).error().map(str::to_owned);
        let stage = attach_stage_keys(
            div().id("atlas-stage"),
            "Atlas passive tree",
            Self::handle_stage_command,
            cx,
        )
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .child(body)
        .children(self.render_choice(cx));
        div()
            .debug_selector(|| "atlas-workspace".to_owned())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .bg(theme.colors.background)
            .text_size(theme.text.compact)
            .children(self.render_toolbar(cx))
            .when_some(error, |page, error| {
                page.child(
                    div()
                        .debug_selector(|| "atlas-error".to_owned())
                        .flex_none()
                        .px(px(12.))
                        .py(px(6.))
                        .bg(theme.colors.surface)
                        .border_b_1()
                        .border_color(theme.colors.hairline)
                        .text_color(theme.colors.danger)
                        .child(error),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(stage)
                    .when(panel::is_open(cx), |row| row.child(self.render_sidebar(cx))),
            )
    }
}
