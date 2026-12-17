//! The pointer on the canvas: drag to pan, the wheel and Ctrl-clicks to zoom, the hover with
//! its path preview, and clicks that allocate or remove nodes.

use std::sync::Arc;

use gpui::{
    Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    ScrollEvent, Window, px,
};
use pob_core::Game;
use pob_tree_model::geometry::Point;
use pob_tree_model::hit_test::HitQuery;
use pob_tree_model::overlay::WeaponSet;
use pob_tree_model::path::locked::{is_unseen_path_hover, locked_nodes};
use pob_tree_model::path::{NodeClick, PathFinder, count_unallocated_nodes};
use pob_tree_model::radii::NodeRadii;
use pob_tree_model::scene::PointerMarks;

use super::view::{CLICK_ZOOM, wheel_zoom_factor};
use super::{TreeTab, TreeTabEvent};

/// A press that moves less than this many pixels is a click.
const CLICK_SLOP: f64 = 4.0;
/// The pixels of one line of a line-based wheel.
const WHEEL_LINE: f32 = 24.0;
const DEFAULT_WEAPON_SET_COUNT: u32 = 2;
const MAX_ALLOC_MODE: u32 = 3;

/// A mouse press on the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Press {
    /// Where the press started, in view pixels.
    at: Point,
    /// The last point of a drag that pans. `None` for a Ctrl-click.
    drag_from: Option<Point>,
    button: MouseButton,
}

/// The hovered node.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Hover {
    pub(super) node: u32,
    /// The pointer, in window pixels.
    pub(super) window_position: gpui::Point<Pixels>,
    /// The points that the path to the node costs.
    pub(super) path_length: usize,
}

/// The state of the pointer on the canvas.
#[derive(Debug, Clone, Default)]
pub(super) struct PointerState {
    /// The top-left corner of the canvas, in window pixels.
    pub(super) origin: gpui::Point<Pixels>,
    pub(super) press: Option<Press>,
    pub(super) hover: Option<Hover>,
}

/// Steps the `PoE` 2 allocation mode up or down by one, clamped to `0..=weapon_set_count`
/// (and at most [`MAX_ALLOC_MODE`]).
pub(super) fn step_alloc_mode(mode: u32, step_up: bool, weapon_set_count: u32) -> u32 {
    let max_mode = weapon_set_count.min(MAX_ALLOC_MODE);
    if step_up {
        mode.saturating_add(1).min(max_mode)
    } else {
        mode.saturating_sub(1).min(max_mode)
    }
}

/// The weapon set of allocation mode `mode`: `None` for the main tree.
pub(super) const fn weapon_set(mode: u32) -> Option<WeaponSet> {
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
        let at = position - self.pointer.origin;
        Point::new(f64::from(at.x), f64::from(at.y))
    }

    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        let at = self.local(event.position);
        let modified = is_modified(event.modifiers);
        self.pointer.press = match event.button {
            MouseButton::Left | MouseButton::Right if modified => Some(Press {
                at,
                drag_from: None,
                button: event.button,
            }),
            MouseButton::Left => Some(Press {
                at,
                drag_from: Some(at),
                button: event.button,
            }),
            _ => None,
        };
    }

    pub(super) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        cx: &mut Context<Self>,
    ) {
        let at = self.local(event.position);
        if let Some(press) = &mut self.pointer.press
            && let Some(from) = press.drag_from.replace(at)
        {
            self.view.update(|camera| camera.pan_by(from, at));
            self.set_hover(None, cx);
            cx.notify();
            return;
        }
        let node = if over { self.node_at(at) } else { None };
        self.set_hover(node.map(|id| (id, event.position)), cx);
    }

    pub(super) fn mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(press) = self.pointer.press.take() else {
            return;
        };
        let at = self.local(event.position);
        if press.button != event.button || at.distance(press.at) > CLICK_SLOP {
            return;
        }
        if press.drag_from.is_none() {
            let factor = if press.button == MouseButton::Right {
                1.0 / CLICK_ZOOM
            } else {
                CLICK_ZOOM
            };
            self.view.update(|camera| camera.zoom_at(factor, at));
            self.set_hover(None, cx);
            cx.notify();
        } else if let Some(id) = self.node_at(at) {
            self.click_node(id, cx);
        }
    }

    pub(super) fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(WHEEL_LINE));
        if delta.y == px(0.0) {
            return;
        }
        if event.modifiers.alt
            && self
                .tree
                .as_ref()
                .is_some_and(|tree| tree.data.game == Game::Poe2)
        {
            let weapon_set_count = self
                .store
                .read(cx)
                .build()
                .map_or(DEFAULT_WEAPON_SET_COUNT, |build| {
                    build.sets.weapon_set_count
                });
            let next = step_alloc_mode(self.alloc_mode, delta.y > px(0.0), weapon_set_count);
            if next != self.alloc_mode {
                self.alloc_mode = next;
                self.refresh_hover(cx);
                cx.emit(TreeTabEvent::AllocModeChanged(next));
            }
            return;
        }
        let at = self.local(event.position);
        // A wheel move toward the user (negative `delta.y`) zooms out.
        let factor = wheel_zoom_factor(-f64::from(delta.y));
        self.view.update(|camera| camera.zoom_at(factor, at));
        self.set_hover(None, cx);
        cx.notify();
    }

    /// The node under the view point `at`.
    pub(super) fn node_at(&self, at: Point) -> Option<u32> {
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

    /// Hovers `hover` (a node and the window position of the pointer), or nothing.
    pub(super) fn set_hover(
        &mut self,
        hover: Option<(u32, gpui::Point<Pixels>)>,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let marks = &tree.build.marks;
        let mut next = PointerMarks::default();
        self.pointer.hover = hover.map(|(node, window_position)| {
            let finder = PathFinder::new(&tree.build.graph, &marks.allocated, &marks.weapon_sets);
            let path = finder
                .path_in(node, weapon_set(self.alloc_mode))
                .unwrap_or_default();
            next.hover = Some(node);
            let path_length = count_unallocated_nodes(&path, &marks.allocated);
            next.path = path;
            Hover {
                node,
                window_position,
                path_length,
            }
        });
        if *self.marks != next {
            let base_pointer = self.base_pointer();
            self.marks = Arc::new(next);
            self.overlay_revision += 1;
            if self.base_pointer() != base_pointer {
                self.base_revision += 1;
            }
        }
        cx.notify();
    }

    /// Computes the hover again, as after a change of the build or of the allocation mode.
    pub(super) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        let hover = self
            .pointer
            .hover
            .as_ref()
            .map(|hover| (hover.node, hover.window_position));
        let still = hover.filter(|(node, _)| {
            self.tree
                .as_ref()
                .is_some_and(|tree| tree.build.graph.contains(*node))
        });
        self.set_hover(still, cx);
    }

    /// Allocates the path to node `id`, or removes the node, in the allocation mode.
    pub(super) fn click_node(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let marks = &tree.build.marks;
        let finder = PathFinder::new(&tree.build.graph, &marks.allocated, &marks.weapon_sets);
        let mode = self.alloc_mode;
        let Some(click) = finder.click(id, weapon_set(mode), None) else {
            return;
        };
        self.store.update(cx, |store, cx| match click {
            NodeClick::Toggle(id) => {
                store.run_edit(move |workbench| workbench.toggle_passive_node(id, mode), cx);
            }
            NodeClick::AllocatePath(path) => store.run_edit(
                move |workbench| workbench.allocate_passive_nodes(&path, mode),
                cx,
            ),
        });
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
