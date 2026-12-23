//! Pointer interaction, keyboard shortcuts, search, debounced hover diffs, saved view sync, and
//! node clipboard copy for the passive tree canvas.

mod click;
pub(crate) mod diff;
mod hover;
pub(crate) mod keys;
mod menu;
pub(crate) mod node_copy;
pub(crate) mod saved_view;
pub(crate) mod search;
pub(crate) mod zoom;

use gpui::{
    Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent,
    Pixels, ScrollEvent, Window,
};
use pob_core::Game;
use pob_tree_model::geometry::Point;
use pob_tree_model::hit_test::{HitQuery, node_at_slice};
use pob_tree_model::overlay::WeaponSet;
use pob_tree_model::path::locked::{is_unseen_path_hover, locked_nodes};
use pob_tree_model::path::{Trace, is_tracing};
use pob_tree_model::radii::NodeRadii;

use self::zoom::{pinch_zoom_factor, scroll_zoom_factor};
use super::TreeTab;
use super::canvas::view::CLICK_ZOOM;
use super::canvas::{DeferredMove, view_point};
use crate::tabs::tree::overlay::tooltip::NodeTooltip;

/// A press that moves less than this many pixels is a click.
pub(crate) const CLICK_SLOP: f64 = 4.0;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PressKind {
    Primary,
    Zoom,
}

/// A mouse press on the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Press {
    /// Where the press started, in view pixels.
    at: Point,
    /// The last point of a drag that pans. `None` for non-panning presses.
    drag_from: Option<Point>,
    button: MouseButton,
    kind: PressKind,
}

/// The hovered node.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Hover {
    pub(crate) node: u32,
    /// The pointer, in window pixels.
    pub(crate) window_position: gpui::Point<Pixels>,
    /// The points that the path to the node costs.
    pub(crate) path_length: usize,
    /// Number of nodes in the active Shift trace when hovered is part of the trace.
    pub(crate) traced_nodes: Option<usize>,
}

/// The state of the pointer on the canvas.
#[derive(Debug, Clone, Default)]
pub(crate) struct PointerState {
    /// The top-left corner of the canvas, in window pixels.
    pub(crate) origin: gpui::Point<Pixels>,
    pub(crate) press: Option<Press>,
    pub(crate) hover: Option<Hover>,
    /// Last pointer event observed while the passive tooltip was Alt-locked, applied on unlock.
    pub(crate) deferred_move: Option<DeferredMove>,
    pub(crate) trace: Option<Trace>,
    pub(crate) held_ctrl: bool,
    pub(crate) held_shift: bool,
    pub(crate) held_primary_ctrl: bool,
}

impl PointerState {
    /// Whether a press drags the view.
    pub(crate) fn is_panning(&self) -> bool {
        self.press
            .is_some_and(|press| press.drag_from.is_some_and(|from| from != press.at))
    }
}

/// The weapon set of allocation mode `mode`: `None` for the main tree.
pub(crate) const fn weapon_set(mode: u32) -> Option<WeaponSet> {
    match mode {
        1 => Some(WeaponSet::First),
        2 => Some(WeaponSet::Second),
        3 => Some(WeaponSet::Third),
        _ => None,
    }
}

const fn is_modified(modifiers: Modifiers) -> bool {
    modifiers.control || modifiers.platform
}

impl TreeTab {
    /// The view point of a window position.
    fn local(&self, position: gpui::Point<Pixels>) -> Point {
        view_point(self.pointer.origin, position)
    }

    pub(crate) fn update_modifiers(&mut self, modifiers: Modifiers, cx: &mut Context<Self>) {
        let ctrl = modifiers.control;
        let primary_ctrl = is_modified(modifiers);
        let shift = modifiers.shift;
        if self.pointer.held_ctrl == ctrl
            && self.pointer.held_shift == shift
            && self.pointer.held_primary_ctrl == primary_ctrl
        {
            return;
        }
        self.pointer.held_ctrl = ctrl;
        self.pointer.held_shift = shift;
        self.pointer.held_primary_ctrl = primary_ctrl;
        let game = self.tree.as_ref().map_or(Game::Poe1, |tree| tree.data.game);
        if is_tracing(game, shift, primary_ctrl) {
            if self.pointer.trace.is_none() {
                self.pointer.trace = Some(Trace::default());
            }
        } else {
            self.pointer.trace = None;
        }
        if self.tooltip_lock.is_locked() {
            cx.notify();
            return;
        }
        self.refresh_hover(cx);
        cx.notify();
    }

    pub(crate) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        window.focus(&self.focus_handle, cx);
        let event = crate::widgets::input::pointer::pressed(event, cx);
        let at = self.local(event.position);
        let modified = is_modified(event.modifiers);

        if event.button == MouseButton::Left && self.socket_popover.close() {
            cx.notify();
        }

        self.pointer.press = classify_press(at, event.button, modified, event.modifiers.shift);
    }

    pub(crate) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        let at = self.local(event.position);
        if let Some(press) = &mut self.pointer.press
            && let Some(from) = press.drag_from.replace(at)
        {
            self.tooltip_lock.clear();
            self.pointer.deferred_move = None;
            self.view.update(|camera| camera.pan_by(from, at));
            self.socket_popover.close();
            self.on_camera_changed(cx);
            self.set_hover(None, cx);
            cx.notify();
            return;
        }
        if self.sync_tooltip_lock(window, cx) {
            self.pointer.deferred_move = Some(DeferredMove::Moved(event.position));
            return;
        }
        let node = if over { self.node_at(at) } else { None };
        self.set_hover(node.map(|id| (id, event.position)), cx);
    }

    pub(crate) fn mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(press) = self.pointer.press.take() else {
            return;
        };
        if self.has_open_modal() {
            return;
        }
        let event = crate::widgets::input::pointer::released(event, cx);
        let at = self.local(event.position);
        if press.button != event.button || at.distance(press.at) > CLICK_SLOP {
            return;
        }
        match press.kind {
            PressKind::Zoom => self.handle_zoom_click(press.button, at, cx),
            PressKind::Primary => {
                if let Some(id) = self.node_at(at) {
                    self.handle_node_click(id, self.alloc_mode, cx);
                }
            }
        }
    }

    fn handle_zoom_click(&mut self, button: MouseButton, at: Point, cx: &mut Context<Self>) {
        let factor = if button == MouseButton::Right {
            1.0 / CLICK_ZOOM
        } else {
            CLICK_ZOOM
        };
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.view.update(|camera| camera.zoom_at(factor, at));
        self.socket_popover.close();
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
        cx.notify();
    }

    pub(crate) fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        if let Some(factor) = scroll_zoom_factor(event) {
            self.zoom_about(factor, event.position, cx);
        }
    }

    /// Zooms about the center of a trackpad pinch.
    pub(crate) fn pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        if let Some(factor) = pinch_zoom_factor(event.delta) {
            self.zoom_about(factor, event.position, cx);
        }
    }

    /// Zooms by `factor` about the window `position`.
    fn zoom_about(&mut self, factor: f64, position: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.socket_popover.close();
        let at = self.local(position);
        self.view.update(|camera| camera.zoom_at(factor, at));
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
        cx.notify();
    }

    /// The node under the view point `at`.
    pub(crate) fn node_at(&self, at: Point) -> Option<u32> {
        let tree = self.tree.as_ref()?;
        let camera = self.view.camera()?;
        let graph = &tree.build.graph;
        let allocated = &tree.build.marks.allocated;
        let sprites = tree.data.art.is_some();
        let unseen = is_unseen_path_hover(self.marks.hover, allocated);
        let locked = locked_nodes(graph, allocated, unseen);
        let query = HitQuery {
            camera,
            point: at,
            radii: if sprites {
                NodeRadii::sprites(graph.game(), graph.kind())
            } else {
                NodeRadii::PLAIN
            },
            skip_class_starts: sprites && graph.game() == Game::Poe2,
            locked: &locked,
            allocated,
        };
        graph
            .node_at(&query)
            .or_else(|| {
                let compare = tree.build.marks.spec_compare.as_ref()?;
                node_at_slice(&compare.compare_only_nodes, camera, at, query.radii)
            })
            .map(|node| node.id)
    }
}

fn classify_press(at: Point, button: MouseButton, modified: bool, shift: bool) -> Option<Press> {
    if modified && !shift && matches!(button, MouseButton::Left | MouseButton::Right) {
        return Some(Press {
            at,
            drag_from: None,
            button,
            kind: PressKind::Zoom,
        });
    }
    if modified && shift {
        return None;
    }
    match button {
        MouseButton::Left => Some(Press {
            at,
            drag_from: Some(at),
            button,
            kind: PressKind::Primary,
        }),
        // A right click opens the node menu of the canvas.
        MouseButton::Right | MouseButton::Middle | MouseButton::Navigate(_) => None,
    }
}
