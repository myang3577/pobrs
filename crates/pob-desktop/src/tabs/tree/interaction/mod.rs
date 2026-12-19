//! Pointer interaction, keyboard shortcuts, search, debounced hover diffs, saved view sync, and
//! node clipboard copy for the passive tree canvas.

mod click;
pub(crate) mod diff;
mod hover;
pub(crate) mod keys;
pub(crate) mod node_copy;
pub(crate) mod saved_view;
pub(crate) mod search;

use gpui::{
    Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent,
    Pixels, ScrollEvent, Window, px,
};
use pob_core::Game;
use pob_tree_model::geometry::Point;
use pob_tree_model::hit_test::HitQuery;
use pob_tree_model::overlay::WeaponSet;
use pob_tree_model::path::locked::{is_unseen_path_hover, locked_nodes};
use pob_tree_model::path::{PathFinder, Trace, is_tracing};
use pob_tree_model::radii::NodeRadii;

use super::view::{CLICK_ZOOM, pinch_zoom_factor, wheel_zoom_factor};
use super::{TreeTab, TreeTabEvent};

/// A press that moves less than this many pixels is a click.
const CLICK_SLOP: f64 = 4.0;
/// The pixels of one line of a line-based wheel.
const WHEEL_LINE: f32 = 24.0;
const DEFAULT_WEAPON_SET_COUNT: u32 = 2;
const MAX_ALLOC_MODE: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PressKind {
    Primary,
    Zoom,
    WeaponSet(u32),
    Context { shift: bool },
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

/// Steps the `PoE` 2 allocation mode up or down by one, clamped to `0..=weapon_set_count`
/// (and at most [`MAX_ALLOC_MODE`]).
pub(crate) fn step_alloc_mode(mode: u32, step_up: bool, weapon_set_count: u32) -> u32 {
    let max_mode = weapon_set_count.min(MAX_ALLOC_MODE);
    if step_up {
        mode.saturating_add(1).min(max_mode)
    } else {
        mode.saturating_sub(1).min(max_mode)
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

const fn weapon_set_mode_number(set: Option<WeaponSet>) -> u32 {
    match set {
        None => 0,
        Some(WeaponSet::First) => 1,
        Some(WeaponSet::Second) => 2,
        Some(WeaponSet::Third) => 3,
    }
}

const fn is_modified(modifiers: Modifiers) -> bool {
    modifiers.control || modifiers.platform
}

const fn poe2_weapon_set_button(button: MouseButton) -> Option<u32> {
    match button {
        MouseButton::Left => Some(1),
        MouseButton::Right => Some(2),
        MouseButton::Middle => Some(3),
        MouseButton::Navigate(_) => None,
    }
}

impl TreeTab {
    /// The view point of a window position.
    fn local(&self, position: gpui::Point<Pixels>) -> Point {
        let at = position - self.pointer.origin;
        Point::new(f64::from(at.x), f64::from(at.y))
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
        let event = crate::widgets::pointer::pressed(event, cx);
        let at = self.local(event.position);
        let modified = is_modified(event.modifiers);
        let is_poe2 = self
            .tree
            .as_ref()
            .is_some_and(|tree| tree.data.game == Game::Poe2);

        if event.button == MouseButton::Left && self.socket_popover.close() {
            cx.notify();
        }

        self.pointer.press =
            classify_press(at, event.button, modified, event.modifiers.shift, is_poe2);
    }

    pub(crate) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        let at = self.local(event.position);
        if let Some(press) = &mut self.pointer.press
            && let Some(from) = press.drag_from.replace(at)
        {
            self.view.update(|camera| camera.pan_by(from, at));
            self.socket_popover.close();
            self.on_camera_changed(cx);
            self.set_hover(None, cx);
            cx.notify();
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
        let event = crate::widgets::pointer::released(event, cx);
        let at = self.local(event.position);
        if press.button != event.button || at.distance(press.at) > CLICK_SLOP {
            return;
        }
        if self.role.is_read_only() && press.kind != PressKind::Zoom {
            return;
        }
        match press.kind {
            PressKind::Zoom => self.handle_zoom_click(press.button, at, cx),
            PressKind::WeaponSet(set) => self.handle_weapon_set_click(set, at, cx),
            PressKind::Primary => {
                if let Some(id) = self.node_at(at) {
                    self.handle_node_click(id, self.alloc_mode, cx);
                }
            }
            PressKind::Context { shift } => {
                if let Some(id) = self.node_at(at) {
                    self.handle_node_context_menu(id, shift, event.position, cx);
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
        self.view.update(|camera| camera.zoom_at(factor, at));
        self.socket_popover.close();
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
        cx.notify();
    }

    fn handle_weapon_set_click(&mut self, set: u32, at: Point, cx: &mut Context<Self>) {
        self.socket_popover.close();
        let count = self.weapon_set_count(cx);
        if set > count {
            return;
        }
        let Some(id) = self.node_at(at) else {
            return;
        };
        let Some(mode) = self.tree.as_ref().and_then(|tree| {
            let marks = &tree.build.marks;
            let finder = PathFinder::new(
                &tree.build.graph,
                &marks.allocated,
                &marks.weapon_sets,
                &marks.unconnected,
            );
            weapon_set(set).map(|ws| weapon_set_mode_number(finder.weapon_set_click_mode(id, ws)))
        }) else {
            return;
        };
        self.handle_node_click(id, mode, cx);
    }

    pub(crate) fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        let delta = event.delta.pixel_delta(px(WHEEL_LINE));
        if delta.y == px(0.0) {
            return;
        }
        if event.modifiers.alt
            && !self.role.is_read_only()
            && self
                .tree
                .as_ref()
                .is_some_and(|tree| tree.data.game == Game::Poe2)
        {
            let weapon_set_count = self.weapon_set_count(cx);
            let next = step_alloc_mode(self.alloc_mode, delta.y > px(0.0), weapon_set_count);
            if next != self.alloc_mode {
                self.set_alloc_mode(next, cx);
                cx.emit(TreeTabEvent::AllocModeChanged(next));
            }
            return;
        }
        self.socket_popover.close();
        let at = self.local(event.position);
        let factor = wheel_zoom_factor(-f64::from(delta.y));
        self.view.update(|camera| camera.zoom_at(factor, at));
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
        cx.notify();
    }

    /// Zooms about the center of a trackpad pinch.
    pub(crate) fn pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        let Some(factor) = pinch_zoom_factor(event.delta) else {
            return;
        };
        self.socket_popover.close();
        let at = self.local(event.position);
        self.view.update(|camera| camera.zoom_at(factor, at));
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
        cx.notify();
    }

    fn weapon_set_count(&self, cx: &Context<Self>) -> u32 {
        self.session
            .read(cx)
            .build()
            .map_or(DEFAULT_WEAPON_SET_COUNT, |build| {
                build.sets.weapon_set_count
            })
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
                NodeRadii::sprites(graph.game())
            } else {
                NodeRadii::PLAIN
            },
            skip_class_starts: sprites && graph.game() == Game::Poe2,
            locked: &locked,
            allocated,
        };
        graph.node_at(&query).map(|node| node.id)
    }
}

fn classify_press(
    at: Point,
    button: MouseButton,
    modified: bool,
    shift: bool,
    is_poe2: bool,
) -> Option<Press> {
    if is_poe2 && modified && shift {
        return poe2_weapon_set_button(button).map(|set| Press {
            at,
            drag_from: None,
            button,
            kind: PressKind::WeaponSet(set),
        });
    }
    if modified && matches!(button, MouseButton::Left | MouseButton::Right) {
        return Some(Press {
            at,
            drag_from: None,
            button,
            kind: PressKind::Zoom,
        });
    }
    match button {
        MouseButton::Left => Some(Press {
            at,
            drag_from: Some(at),
            button,
            kind: PressKind::Primary,
        }),
        MouseButton::Right => Some(Press {
            at,
            drag_from: None,
            button,
            kind: PressKind::Context { shift },
        }),
        MouseButton::Middle | MouseButton::Navigate(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::step_alloc_mode;

    #[test]
    fn steps_alloc_mode_within_available_weapon_sets() {
        assert_eq!(
            [
                step_alloc_mode(0, true, 2),
                step_alloc_mode(1, true, 2),
                step_alloc_mode(2, true, 2),
            ],
            [1, 2, 2]
        );
        assert_eq!(step_alloc_mode(2, true, 3), 3);
        assert_eq!(step_alloc_mode(3, true, 3), 3);
        assert_eq!(
            [step_alloc_mode(1, false, 2), step_alloc_mode(0, false, 2)],
            [0, 0]
        );
    }
}
