//! The atlas tree window of the Atlas tool: the header, the totals sidebar, the tree canvas, and
//! the search bar over the open atlas tree of the [`AtlasController`].

use std::sync::Arc;

use gpui::{
    AnyElement, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    Styled, Subscription, Task, Window, div, prelude::*, px,
};
use pob_build::atlas::planner;
use pob_build::atlas::{AtlasLoadout, AtlasVariant};
use pob_core::Game;
use pob_data_gen::tree::atlas::AtlasTreeData;
use pob_session::AtlasSnapshot;
use rubigo::{Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, TextInputEvent, Theme};
use rustc_hash::FxHashMap;

use super::canvas::{AtlasCanvasData, AtlasCanvasEvent, AtlasMarks, AtlasTreeCanvas};
use super::choice::ChoiceTarget;
use super::controller::AtlasController;
use super::labels::tree_label;
use super::loadouts::LoadoutRename;
use super::masters::MasterIcons;
use super::search::AtlasSearch;
use super::sidebar::SidebarTab;

/// The variants of the variant select, in its order.
pub(crate) const VARIANTS: [AtlasVariant; 2] = [AtlasVariant::Standard, AtlasVariant::Ruthless];

/// What the atlas tree window asks of the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasWorkspaceEvent {
    /// `Atlas trees` opens the Atlas home page.
    OpenHome,
    /// `Save` saves the atlas tree, and names it first when it has no name.
    Save,
    /// `Save As` saves the atlas tree under a new name.
    SaveAs,
}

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
    pub(super) game_select: Entity<Select>,
    pub(super) canvas: Option<Entity<AtlasTreeCanvas>>,
    trees: FxHashMap<TreeKey, ShownTree>,
    shown: Option<TreeKey>,
    loading: Option<(TreeKey, Task<()>)>,
    pub(super) search: AtlasSearch,
    pub(super) search_input: Entity<TextInput>,
    pub(super) variant_select: Entity<Select>,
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

impl EventEmitter<AtlasWorkspaceEvent> for AtlasWorkspace {}

impl AtlasWorkspace {
    /// The window of the atlas tree of `controller`, with `game_select` in its header.
    pub fn new(
        controller: Entity<AtlasController>,
        game_select: Entity<Select>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Search nodes")
                .compact()
        });
        let entries = VARIANTS
            .into_iter()
            .map(|variant| SelectEntry::option(tree_label("", variant)))
            .collect();
        let variant_select = cx.new(|cx| {
            Select::new("atlas-variant", entries, cx)
                .aria_label("Atlas tree")
                .placement(SelectPlacement::Below)
                .compact()
                .selected(Some(0))
        });
        let subscriptions = vec![
            cx.observe(&controller, |this, _, cx| this.sync(cx)),
            cx.subscribe(&variant_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(index) = *event
                    && let Some(&variant) = VARIANTS.get(index)
                {
                    this.controller
                        .update(cx, |controller, cx| controller.set_variant(variant, cx));
                }
            }),
            cx.subscribe(&search_input, |this, field, event, cx| match event {
                TextInputEvent::Change => {
                    let query = field.read(cx).text().to_string();
                    this.set_search(query, cx);
                }
                TextInputEvent::Submit => this.step_search(cx),
                TextInputEvent::Cancel => {}
            }),
        ];
        let mut workspace = Self {
            controller,
            game_select,
            canvas: None,
            trees: FxHashMap::default(),
            shown: None,
            loading: None,
            search: AtlasSearch::default(),
            search_input,
            variant_select,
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
        self.choice.is_some() || self.rename.is_some()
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

    /// Start node of the tree pill currently marked as focused, if any.
    #[must_use]
    pub const fn focused_tree(&self) -> Option<u32> {
        self.focused_tree
    }

    /// Follows the open atlas tree: loads the tree of its game, version, and variant, and shows
    /// its allocation, choices, and search matches.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.controller.read(cx).snapshot().cloned() else {
            cx.notify();
            return;
        };
        let key = (
            snapshot.tree.game,
            snapshot.tree.tree_version.clone(),
            snapshot.tree.variant,
        );
        if snapshot.tree.game == Game::Poe1 {
            let selected = VARIANTS.iter().position(|v| *v == key.2);
            let entries = VARIANTS
                .into_iter()
                .map(|variant| SelectEntry::option(tree_label(&key.1, variant)))
                .collect();
            self.variant_select.update(cx, |select, cx| {
                select.set_entries(entries, cx);
                select.set_selected(selected, cx);
            });
        }
        if self.trees.contains_key(&key) {
            self.show_tree(key, cx);
        } else {
            self.load_tree(key, cx);
        }
        self.update_marks(&snapshot, cx);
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
                },
            ));
            self.canvas = Some(canvas);
        }
        self.shown = Some(key);
    }

    /// Shows the allocation, the choices, and the search matches of `snapshot`, and previews
    /// paths over its active loadout.
    fn update_marks(&mut self, snapshot: &AtlasSnapshot, cx: &mut Context<Self>) {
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
        let tree = Arc::clone(&shown.tree);
        canvas.update(cx, |canvas, cx| {
            canvas.set_marks(marks, cx);
            canvas.set_path_preview(path_preview(tree, loadout), cx);
        });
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
            self.choice = Some(target);
            cx.notify();
            return;
        }
        self.controller
            .update(cx, |controller, cx| controller.refund(id, cx));
    }

    fn set_search(&mut self, query: String, cx: &mut Context<Self>) {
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

    /// Steps to the next search match and centers it.
    pub(super) fn step_search(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.search.step() else {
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
        self.render_choice(cx).or_else(|| self.render_rename(cx))
    }

    /// Closes the open dialog of the window.
    pub fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.choice = None;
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
        let body = match (&self.canvas, &self.data_error) {
            (Some(canvas), None) => div().size_full().child(canvas.clone()),
            (_, Some(error)) => div()
                .p(px(16.))
                .text_color(theme.colors.danger)
                .child(error.clone()),
            (None, None) => div()
                .p(px(16.))
                .text_color(theme.colors.text_muted)
                .child("Loading the atlas tree…"),
        };
        div()
            .debug_selector(|| "atlas-workspace".to_owned())
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .bg(theme.colors.background)
            .child(self.render_header(cx))
            .children(self.render_tree_pills(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .min_w_0()
                            .min_h_0()
                            .child(div().flex_1().min_h_0().child(body))
                            .child(self.render_bottom_bar(cx)),
                    ),
            )
    }
}
