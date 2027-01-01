//! The Atlas tree canvas: an Atlas passive tree in its art, with pan, zoom, the fit of the whole
//! Atlas or of one of its trees, the hover tooltip, and the path preview of the owner. The owner
//! keeps the allocation: it passes the allocated nodes, the choices, and the search matches,
//! previews paths on hover with a callback that owns its data, and receives a
//! [`AtlasCanvasEvent::NodeClicked`] on each click of a node.

mod data;
mod pointer;
#[cfg(test)]
mod tests;
mod tooltip;

use std::sync::Arc;

use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, HitboxBehavior, IntoElement,
    ParentElement, Pixels, Render, Styled, Window, canvas, div, prelude::*,
};
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::radii::NodeRadii;
use pob_tree_model::scene::{BuildMarks, NodeSet, PointerMarks};
use rustc_hash::FxHashMap;

pub use self::data::AtlasCanvasData;
use self::pointer::CanvasPointer;
use crate::tabs::tree::canvas::view::TreeView;
use crate::tabs::tree::canvas::{
    self as tree_canvas, CanvasLayers, Frame, Revisions, TreeCanvas, snapped,
};
use crate::tabs::tree::overlay::tooltip::{LockedTreeTooltip, NodeTooltip, node_bounds};
use crate::tabs::tree::tiles::warm;
use crate::widgets::keywords::TooltipLock;
use crate::widgets::passive_tooltip::HeaderSlices;
use crate::widgets::passive_tooltip::choice_popup::ChoiceArt;

/// The unallocated nodes of the path to a node, from the allocated side to the node. Empty when
/// the node is allocated or no path reaches it. The callback runs inside the update of the
/// canvas, so it must not read an entity: it works on a snapshot that it owns.
pub type PathPreview = Box<dyn Fn(u32) -> Vec<u32>>;

/// What the owner of the canvas tells it to show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AtlasMarks {
    /// The allocated nodes.
    pub allocated: NodeSet,
    /// The chosen effect of each allocated choice node, by node id.
    pub choices: FxHashMap<u32, u32>,
    /// The search matches.
    pub matches: Vec<u32>,
    /// The search match that the user stepped to.
    pub current_match: Option<u32>,
}

/// What the canvas tells its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasCanvasEvent {
    /// The user clicked the node with this id.
    NodeClicked(u32),
    /// The view moved while a node had a popup.
    PopupLeft,
}

/// The Atlas tree canvas view.
pub struct AtlasTreeCanvas {
    data: Arc<AtlasCanvasData>,
    marks: AtlasMarks,
    /// The marks of `marks` that the draw list reads.
    build: Arc<BuildMarks>,
    hover_marks: Arc<PointerMarks>,
    path_preview: Option<PathPreview>,
    view: TreeView,
    pointer: CanvasPointer,
    tooltip_lock: TooltipLock<LockedTreeTooltip>,
    /// The node that has the popup of the owner. No tooltip shows with it.
    popup_node: Option<u32>,
    /// The node that the next frame zooms in on.
    pending_focus: Option<u32>,
    revisions: Revisions,
    layers: CanvasLayers,
    focus_handle: FocusHandle,
}

impl EventEmitter<AtlasCanvasEvent> for AtlasTreeCanvas {}

impl AtlasTreeCanvas {
    /// A canvas of `data` without allocated nodes, at the fit.
    pub fn new(data: Arc<AtlasCanvasData>, cx: &mut Context<Self>) -> Self {
        let canvas = Self {
            data,
            marks: AtlasMarks::default(),
            build: Arc::default(),
            hover_marks: Arc::default(),
            path_preview: None,
            view: TreeView::default(),
            pointer: CanvasPointer::default(),
            tooltip_lock: TooltipLock::default(),
            popup_node: None,
            pending_focus: None,
            revisions: Revisions::default(),
            layers: CanvasLayers::default(),
            focus_handle: cx.focus_handle().tab_stop(true),
        };
        canvas.warm_art(cx);
        canvas
    }

    /// Shows `data`, such as another variant of the Atlas, at the fit.
    pub fn set_data(&mut self, data: Arc<AtlasCanvasData>, cx: &mut Context<Self>) {
        self.data = data;
        self.build = build_marks(&self.data, &self.marks);
        self.view.clear_tree();
        self.pending_focus = None;
        self.layers.clear();
        self.pointer = CanvasPointer::default();
        self.tooltip_lock.clear();
        self.hover_marks = Arc::default();
        self.bump_base();
        self.warm_art(cx);
        cx.notify();
    }

    /// Shows `marks`. The hovered path follows the new allocation.
    pub fn set_marks(&mut self, marks: AtlasMarks, cx: &mut Context<Self>) {
        if self.marks == marks {
            return;
        }
        self.build = build_marks(&self.data, &marks);
        self.marks = marks;
        self.bump_base();
        self.refresh_hover(cx);
        cx.notify();
    }

    /// Previews on hover the path that `preview` returns for the hovered node. `preview` owns
    /// what it needs, such as an `Arc` of the allocation and the graph. The owner calls this
    /// again when that snapshot changes.
    pub fn set_path_preview(
        &mut self,
        preview: impl Fn(u32) -> Vec<u32> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.path_preview = Some(Box::new(preview));
        self.refresh_hover(cx);
    }

    /// The tree that the canvas shows.
    #[must_use]
    pub fn data(&self) -> &Arc<AtlasCanvasData> {
        &self.data
    }

    /// The node currently under the pointer, if any.
    #[must_use]
    pub fn hovered_node(&self) -> Option<u32> {
        self.pointer.hover.as_ref().map(|hover| hover.node)
    }

    #[cfg(test)]
    pub(crate) fn set_hovered_node_for_test(&mut self, node: Option<u32>, cx: &mut Context<Self>) {
        self.set_hover(node.map(|id| (id, gpui::Point::default())), cx);
    }

    /// Marks the node that has the popup of the owner.
    pub(crate) fn set_popup_node(&mut self, node: Option<u32>, cx: &mut Context<Self>) {
        self.popup_node = node;
        self.tooltip_lock.clear();
        self.set_hover(None, cx);
    }

    /// The bounds in the window of node `id`, and the art of its popup.
    pub(crate) fn popup_place(&self, id: u32) -> Option<(Bounds<Pixels>, ChoiceArt)> {
        let node = self.data.graph.node(id)?;
        let bounds = node_bounds(
            self.pointer.origin,
            self.view.camera()?,
            node,
            &self.node_radii(),
        );
        let manifest = self.data.manifest.as_deref();
        let view = self.data.node_view(id, None)?;
        let header = manifest.and_then(|manifest| HeaderSlices::of(manifest, &view, false));
        Some((bounds, ChoiceArt::new(manifest, header)))
    }

    /// The radii of the nodes as the canvas draws them.
    fn node_radii(&self) -> NodeRadii {
        let graph = &self.data.graph;
        if self.data.art.is_some() {
            NodeRadii::sprites(graph.game(), graph.kind())
        } else {
            NodeRadii::PLAIN
        }
    }

    /// The camera that the canvas shows, for tests.
    #[cfg(test)]
    pub(crate) fn camera(&self) -> Option<Camera> {
        self.view.camera()
    }

    /// The size of the canvas view in pixels, for tests.
    #[cfg(test)]
    pub(crate) const fn view_size(&self) -> Size {
        self.view.size
    }

    /// Zooms one step about the view center.
    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.view.zoom_in();
        self.on_camera_changed(cx);
    }

    /// Zooms out one step about the view center.
    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.view.zoom_out();
        self.on_camera_changed(cx);
    }

    /// Zooms by `steps` zoom steps about the view center.
    pub fn zoom_steps(&mut self, steps: i32, cx: &mut Context<Self>) {
        self.view.zoom_steps(steps);
        self.on_camera_changed(cx);
    }

    /// Moves the view by `(dx, dy)` view pixels.
    pub fn pan(&mut self, dx: f64, dy: f64, cx: &mut Context<Self>) {
        self.view.pan(dx, dy);
        self.on_camera_changed(cx);
    }

    /// Clears the hover and the locked tooltip without moving the camera. Returns whether a tooltip
    /// was locked or a popup was open.
    pub fn clear_pointer(&mut self, cx: &mut Context<Self>) -> bool {
        let was_open = self.tooltip_lock.is_locked() || self.popup_node.is_some();
        self.on_camera_changed(cx);
        was_open
    }

    /// Fits the whole tree in the view.
    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.view.reset();
        self.on_camera_changed(cx);
    }

    /// Fits in the view the tree that starts at node `root`, such as a sub-tree of the `PoE` 2
    /// Atlas, with room for the art of its nodes. Nothing for a node that starts no tree.
    pub fn fit_tree(&mut self, root: u32, cx: &mut Context<Self>) {
        let graph = &self.data.graph;
        let positions: Vec<Point> = graph.atlas_tree_positions(root).collect();
        if positions.is_empty() {
            return;
        }
        let padding = NodeRadii::sprites(graph.game(), graph.kind()).max();
        self.view.custom = Some(Camera::fit(positions, self.view.size, padding));
        self.on_camera_changed(cx);
    }

    /// Zooms in on node `id` and centers it. The next frame does it, because a new canvas has no
    /// size before.
    pub(crate) fn focus_on(&mut self, id: u32, cx: &mut Context<Self>) {
        self.on_camera_changed(cx);
        self.pending_focus = Some(id);
    }

    /// Centers node `id` in the view at the current zoom.
    pub fn center_on(&mut self, id: u32, cx: &mut Context<Self>) {
        if let Some(node) = self.data.graph.node(id) {
            self.view.center_on(node.position);
            self.on_camera_changed(cx);
        }
    }

    fn on_camera_changed(&mut self, cx: &mut Context<Self>) {
        if self.popup_node.take().is_some() {
            cx.emit(AtlasCanvasEvent::PopupLeft);
        }
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
        cx.notify();
    }

    fn bump_base(&mut self) {
        self.revisions.base += 1;
        self.revisions.overlay += 1;
    }

    /// Decodes the art of the whole tree in the background, so that the first paint does not
    /// wait for it.
    fn warm_art(&self, cx: &Context<Self>) {
        if let Some(parts) = self.scene_parts() {
            warm::warm(parts, cx.background_executor());
        }
    }

    /// Prepares a frame of the canvas at `bounds`: sizes the view and starts the jobs of the
    /// missing tiles.
    fn prepare_frame(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Frame {
        let mut frame = Frame::new(window.insert_hitbox(bounds, HitboxBehavior::Normal));
        let device = window.scale_factor();
        let view = Size::new(f64::from(bounds.size.width), f64::from(bounds.size.height));
        self.pointer.origin = bounds.origin;
        self.view.resize(view, &self.data.graph);
        if let Some(node) = self
            .pending_focus
            .take()
            .and_then(|id| self.data.graph.node(id))
        {
            self.view.focus_on(node.position, &self.data.graph);
        }
        if let Some(camera) = self.view.camera().map(|camera| snapped(camera, device)) {
            let revisions = self.revisions;
            tree_canvas::fill_tiles(self, &mut frame, (camera, view, device), revisions, cx);
        }
        frame
    }
}

/// Derives the renderer [`BuildMarks`] once per mark or tree change so drawing stays zero-alloc.
fn build_marks(data: &AtlasCanvasData, marks: &AtlasMarks) -> Arc<BuildMarks> {
    let icon_overrides = marks
        .choices
        .iter()
        .filter_map(|(&node_id, &effect_id)| {
            data.variant_icon(node_id, effect_id)
                .map(|icon| (node_id, icon.to_owned()))
        })
        .collect();
    Arc::new(BuildMarks {
        allocated: marks.allocated.clone(),
        icon_overrides,
        matches: marks.matches.clone(),
        current_match: marks.current_match,
        ..BuildMarks::default()
    })
}

impl Focusable for AtlasTreeCanvas {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AtlasTreeCanvas {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, paint_this) = (cx.entity(), cx.entity());
        let tooltip = self.render_tooltip(window, cx);
        div()
            .id("atlas-tree-canvas")
            .size_full()
            .relative()
            .track_focus(&self.focus_handle)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        this.update(cx, |canvas, cx| canvas.prepare_frame(bounds, window, cx))
                    },
                    move |bounds, frame, window, cx| {
                        tree_canvas::paint(&paint_this, bounds, frame, window, cx);
                    },
                )
                .size_full(),
            )
            .children(tooltip)
    }
}
