//! The canvas side of the Atlas tree canvas: its tiles, and the pointer on it. A drag pans, the
//! wheel and a pinch zoom, the hover previews the path of the owner, and a click of a node tells
//! the owner.

use std::sync::Arc;

use gpui::{
    Context, FocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent,
    Pixels, ScrollEvent, Window,
};
use pob_tree_model::geometry::Point;
use pob_tree_model::hit_test::HitQuery;
use pob_tree_model::radii::NodeRadii;
use pob_tree_model::scene::{NodeSet, PointerMarks};

use super::{AtlasCanvasEvent, AtlasTreeCanvas};
use crate::tabs::tree::canvas::{
    CanvasLayers, DeferredMove, TreeCanvas, resolve_deferred_move, view_point,
};
use crate::tabs::tree::interaction::CLICK_SLOP;
use crate::tabs::tree::interaction::zoom::{pinch_zoom_factor, scroll_zoom_factor};
use crate::tabs::tree::overlay::tooltip::NodeTooltip;
use crate::tabs::tree::tiles::job::SceneParts;

/// A press of the primary button. A drag from it pans the tree.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Press {
    /// Where the press started, in view pixels.
    at: Point,
    /// The last point of the drag.
    drag_from: Point,
}

/// The hovered node.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Hover {
    pub(super) node: u32,
    /// The pointer, in window pixels.
    pub(super) window_position: gpui::Point<Pixels>,
    /// The points that the previewed path costs.
    pub(super) path_length: usize,
}

/// The state of the pointer on the canvas.
#[derive(Debug, Clone, Default)]
pub(super) struct CanvasPointer {
    /// The top-left corner of the canvas, in window pixels.
    pub(super) origin: gpui::Point<Pixels>,
    press: Option<Press>,
    pub(super) hover: Option<Hover>,
    /// Last pointer event observed while the Atlas tooltip was Alt-locked, applied on unlock.
    pub(super) deferred_move: Option<DeferredMove>,
}

impl CanvasPointer {
    /// Whether a press drags the view.
    pub(super) fn is_panning(&self) -> bool {
        self.press.is_some_and(|press| press.drag_from != press.at)
    }
}

impl TreeCanvas for AtlasTreeCanvas {
    fn layers(&mut self) -> &mut CanvasLayers {
        &mut self.layers
    }

    fn scene_parts(&self) -> Option<SceneParts> {
        Some(SceneParts {
            graph: Arc::clone(&self.data.graph),
            art: self.data.art.clone(),
            pixmaps: Arc::clone(&self.data.pixmaps),
            build: Arc::clone(&self.build),
            pointer: Arc::clone(&self.hover_marks),
            ring_clock: 0.0,
        })
    }

    fn pointer_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        let event = crate::widgets::input::pointer::pressed(event, cx);
        if event.button == MouseButton::Left {
            let at = view_point(self.pointer.origin, event.position);
            self.pointer.press = Some(Press { at, drag_from: at });
        }
    }

    fn pointer_move(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let at = view_point(self.pointer.origin, event.position);
        if let Some(press) = &mut self.pointer.press {
            let from = std::mem::replace(&mut press.drag_from, at);
            self.view.update(|camera| camera.pan_by(from, at));
            self.on_camera_changed(cx);
            return;
        }
        if self.sync_tooltip_lock(window, cx) {
            self.pointer.deferred_move = Some(DeferredMove::Moved(event.position));
            return;
        }
        let node = over.then(|| self.node_at(at)).flatten();
        self.set_hover(node.map(|id| (id, event.position)), cx);
    }

    fn pointer_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(press) = self.pointer.press.take() else {
            return;
        };
        let event = crate::widgets::input::pointer::released(event, cx);
        let at = view_point(self.pointer.origin, event.position);
        let click = event.button == MouseButton::Left && at.distance(press.at) <= CLICK_SLOP;
        if let Some(id) = self.node_at(at).filter(|_| click) {
            cx.emit(AtlasCanvasEvent::NodeClicked(id));
        }
        cx.notify();
    }

    fn pointer_exit(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.sync_tooltip_lock(window, cx) {
            self.pointer.deferred_move = Some(DeferredMove::Exited);
        } else if self.pointer.hover.is_some() {
            self.set_hover(None, cx);
        }
    }

    fn pointer_pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        if let Some(factor) = pinch_zoom_factor(event.delta) {
            self.zoom_about(factor, event.position, cx);
        }
    }

    fn pointer_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(factor) = scroll_zoom_factor(event) {
            self.zoom_about(factor, event.position, cx);
        }
    }

    fn canvas_focus(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn is_panning(&self) -> bool {
        self.pointer.is_panning()
    }
}

impl AtlasTreeCanvas {
    /// Zooms by `factor` about the window `position`.
    fn zoom_about(&mut self, factor: f64, position: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let at = view_point(self.pointer.origin, position);
        self.view.update(|camera| camera.zoom_at(factor, at));
        self.on_camera_changed(cx);
    }

    /// The node under the view point `at`. The start node and the mastery markers are never
    /// under it.
    pub(super) fn node_at(&self, at: Point) -> Option<u32> {
        let camera = self.view.camera()?;
        let graph = &self.data.graph;
        let radii = if self.data.art.is_some() {
            NodeRadii::sprites(graph.game(), graph.kind())
        } else {
            NodeRadii::PLAIN
        };
        let locked = NodeSet::default();
        let query = HitQuery {
            camera,
            point: at,
            radii,
            skip_class_starts: false,
            locked: &locked,
            allocated: &self.marks.allocated,
        };
        graph.node_at(&query).map(|node| node.id)
    }

    /// Hovers `hover` (a node and the window position of the pointer), or nothing, and
    /// previews the path to the node.
    pub(super) fn set_hover(
        &mut self,
        hover: Option<(u32, gpui::Point<Pixels>)>,
        cx: &mut Context<Self>,
    ) {
        let path = match (hover, &self.path_preview) {
            (Some((id, _)), Some(preview)) => preview(id),
            _ => Vec::new(),
        };
        self.pointer.hover = hover.map(|(node, window_position)| Hover {
            node,
            window_position,
            path_length: path.len(),
        });
        let next = PointerMarks {
            hover: hover.map(|(id, _)| id),
            path,
            ..PointerMarks::default()
        };
        if *self.hover_marks != next {
            self.hover_marks = Arc::new(next);
            self.revisions.overlay += 1;
        }
        cx.notify();
    }

    /// Applies the last pointer event observed while the Atlas tooltip was Alt-locked.
    pub(super) fn follow_deferred_move(&mut self, window: &Window, cx: &mut Context<Self>) {
        let moved = self.pointer.deferred_move.take();
        if !window.is_window_active() {
            if self.pointer.hover.is_some() {
                self.set_hover(None, cx);
            }
        } else if let Some(moved) = moved {
            let next = resolve_deferred_move(moved, self.pointer.origin, self.view.size, |at| {
                self.node_at(at)
            });
            self.set_hover(next, cx);
        }
    }

    /// Previews the path to the hovered node again, as after a change of the allocation.
    pub(super) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        let hover = self
            .pointer
            .hover
            .as_ref()
            .map(|hover| (hover.node, hover.window_position));
        self.set_hover(hover, cx);
    }
}
