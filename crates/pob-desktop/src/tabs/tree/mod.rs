//! The Tree tab: the passive tree in the in-game art, with pan, zoom, the hover tooltip, and
//! allocation with a path preview.
//!
//! The tree paints on the CPU into tiles that stay fixed in the zoomed tree (see [`tiles`]): a
//! pan moves the tiles, and only a zoom or a change of the tree paints new ones. The marks of
//! the pointer paint into a second, transparent layer of tiles.

mod frame;
mod keys;
pub(crate) mod model;
mod pointer;
pub(crate) mod raster;
mod recipe;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
pub(crate) mod tiles;
mod view;

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, ParentElement, Pixels,
    Point as GpuiPoint, Render, Styled, Subscription, Task, Window, anchored, canvas, deferred,
    div, point, prelude::*, px,
};
use pob_core::Game;
use pob_tree_model::scene::PointerMarks;
use rubigo::Theme;

pub use self::keys::{
    ClearPointer, PanLeft, PanRight, ResetView, TREE_CONTEXT, ZoomIn, ZoomOut, bind_keys,
};
use self::model::{BuildTree, TreeData};
use self::pointer::PointerState;
use self::recipe::EmotionIcons;
use self::tiles::layer::LayerSlot;
use self::view::TreeView;
use crate::widgets::passive_tooltip::{HeaderArt, PassiveTooltip};
use crate::workbench::WorkbenchStore;

const EMPTY_TEXT: &str =
    "Load game data for the active game (Import/Export tab) to view its passive tree.";
/// The gap between the pointer and the tooltip, in pixels.
const TOOLTIP_OFFSET: f32 = 14.0;
const TOOLTIP_MARGIN: f32 = 8.0;

/// Events emitted by [`TreeTab`] to the root shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeTabEvent {
    /// User stepped the `PoE` 2 passive allocation mode with `Alt+wheel`.
    AllocModeChanged(u32),
}

/// The tree of the active game, as the tab loaded it.
struct LoadedTree {
    data: Arc<TreeData>,
    build: BuildTree,
}

/// The Tree tab view.
pub struct TreeTab {
    store: Entity<WorkbenchStore>,
    tree: Option<LoadedTree>,
    /// The game and tree version that the tab loads or loaded.
    wanted: Option<(Game, Option<String>)>,
    loading: Option<Task<()>>,
    /// The build revision of the store that `tree.build` shows.
    build_revision: u64,
    /// The build generation whose saved camera the view shows.
    shown_generation: Option<u64>,
    view: TreeView,
    pointer: PointerState,
    marks: Arc<PointerMarks>,
    /// Changes when the base layer must paint again.
    base_revision: u64,
    /// Changes when the overlay layer must paint again.
    overlay_revision: u64,
    base: LayerSlot,
    overlay: LayerSlot,
    /// The start of the ring turns.
    clock_start: Instant,
    ring_clock: f64,
    ring_timer: Option<Task<()>>,
    /// The `PoE` 2 allocation mode: 0 for the main tree, else a weapon set.
    alloc_mode: u32,
    emotion_icons: EmotionIcons,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TreeTabEvent> for TreeTab {}

impl TreeTab {
    /// The Tree tab of `store`.
    pub fn new(store: Entity<WorkbenchStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&store, |this, _, cx| this.sync(cx));
        let mut tab = Self {
            store,
            tree: None,
            wanted: None,
            loading: None,
            build_revision: 0,
            shown_generation: None,
            view: TreeView::default(),
            pointer: PointerState::default(),
            marks: Arc::default(),
            base_revision: 0,
            overlay_revision: 0,
            base: LayerSlot::opaque(),
            overlay: LayerSlot::transparent(),
            clock_start: Instant::now(),
            ring_clock: 0.0,
            ring_timer: None,
            alloc_mode: 0,
            emotion_icons: EmotionIcons::default(),
            focus_handle: cx.focus_handle(),
            _subscriptions: vec![subscription],
        };
        tab.sync(cx);
        tab
    }

    /// Sets the allocation mode of the clicks: 0 for the main tree, else a weapon set.
    pub fn set_alloc_mode(&mut self, mode: u32, cx: &mut Context<Self>) {
        if self.alloc_mode != mode {
            self.alloc_mode = mode;
            self.refresh_hover(cx);
        }
    }

    /// Whether the tab shows a tree.
    #[must_use]
    pub fn has_tree(&self) -> bool {
        self.tree.is_some()
    }

    /// Loads the tree of the active game when it changes, and reads the build when its revision
    /// changes.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let game = store.active_game();
        let loaded = store.is_data_loaded(game);
        let version = store
            .build()
            .filter(|build| build.game == game)
            .and_then(|build| build.tree_version.clone());
        let revision = store.build_revision();
        let wanted = loaded.then_some((game, version));
        if wanted != self.wanted {
            self.wanted.clone_from(&wanted);
            self.load(wanted.map(|(game, _)| game), cx);
            return;
        }
        if revision != self.build_revision {
            self.read_build(cx);
        }
    }

    fn load(&mut self, game: Option<Game>, cx: &mut Context<Self>) {
        self.tree = None;
        self.shown_generation = None;
        self.view.clear_tree();
        self.base.clear();
        self.overlay.clear();
        self.pointer = PointerState::default();
        self.marks = Arc::default();
        let Some(game) = game else {
            self.loading = None;
            cx.notify();
            return;
        };
        let task = self
            .store
            .read(cx)
            .query(move |workbench| TreeData::load(workbench, game), cx);
        self.loading = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |tab, cx| {
                tab.loading = None;
                match result {
                    Ok(Some(data)) => {
                        let data = Arc::new(data);
                        let build = BuildTree::new(&data, tab.store.read(cx).build());
                        tab.tree = Some(LoadedTree { data, build });
                        tab.build_revision = tab.store.read(cx).build_revision();
                        tab.shown_generation = None;
                        tab.bump_base();
                    }
                    Ok(None) => {}
                    Err(err) => tab.store.update(cx, |store, cx| {
                        store.set_error(format!("Could not load the passive tree: {err}"), cx);
                    }),
                }
                cx.notify();
            });
        }));
    }

    fn read_build(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        self.build_revision = store.build_revision();
        if let Some(tree) = &mut self.tree {
            tree.build = BuildTree::new(&tree.data, store.build());
        }
        self.bump_base();
        self.refresh_hover(cx);
        cx.notify();
    }

    /// Paints the base and the overlay again.
    fn bump_base(&mut self) {
        self.base_revision += 1;
        self.overlay_revision += 1;
    }

    fn render_tooltip(&mut self, cx: &App) -> Option<impl IntoElement> {
        let tree = self.tree.as_ref()?;
        let hover = self.pointer.hover.as_ref()?;
        let node = tree
            .data
            .nodes
            .get(&hover.node)
            .or_else(|| tree.build.cluster_nodes.get(&hover.node))?;
        let build = self.store.read(cx).build();
        let mastery_effect = build
            .and_then(|build| build.mastery_effects.get(&node.id))
            .and_then(|id| node.mastery_effects.iter().find(|effect| effect.id == *id))
            .cloned();
        let manifest = self
            .store
            .read(cx)
            .workbench()
            .game_asset_manifest(tree.data.game)
            .ok()
            .flatten();
        let header = manifest
            .as_ref()
            .and_then(|manifest| HeaderArt::of(manifest, node, mastery_effect.is_some()));
        let art = tree
            .data
            .art
            .as_deref()
            .map(|art| (art, &*tree.data.pixmaps));
        let recipe = self
            .emotion_icons
            .ingredients(&node.recipe, manifest.as_deref(), art);
        let tooltip = PassiveTooltip::new(node.clone())
            .header(header)
            .recipe(recipe)
            .mastery_effect(mastery_effect)
            .path_length(hover.path_length);
        let at: GpuiPoint<Pixels> =
            hover.window_position + point(px(TOOLTIP_OFFSET), px(TOOLTIP_OFFSET));
        Some(deferred(
            anchored()
                .position(at)
                .snap_to_window_with_margin(px(TOOLTIP_MARGIN))
                .child(tooltip),
        ))
    }
}

impl Focusable for TreeTab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TreeTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        if self.tree.is_none() {
            let text = if self.loading.is_some() {
                ""
            } else {
                EMPTY_TEXT
            };
            return div()
                .id("tree-tab")
                .flex_1()
                .size_full()
                .p(theme.space.md)
                .text_color(theme.colors.text_muted)
                .child(text)
                .into_any_element();
        }
        let this = cx.entity();
        let paint_this = this.clone();
        div()
            .id("tree-tab")
            .key_context(TREE_CONTEXT)
            .track_focus(&self.focus_handle)
            .relative()
            .flex_1()
            .size_full()
            .overflow_hidden()
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::reset_view))
            .on_action(cx.listener(Self::pan_left))
            .on_action(cx.listener(Self::pan_right))
            .on_action(cx.listener(Self::clear_pointer))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        this.update(cx, |tab, cx| tab.prepare_frame(bounds, window, cx))
                    },
                    move |bounds, frame, window, cx| {
                        frame::paint(&paint_this, bounds, frame, window, cx);
                    },
                )
                .size_full(),
            )
            .children(self.render_tooltip(cx))
            .into_any_element()
    }
}
