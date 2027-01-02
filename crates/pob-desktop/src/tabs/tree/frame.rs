//! One frame of the Tree tab canvas: the camera, the view of a new build, the turning
//! rings, and the tiles of the shared tree canvas.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Bounds, Context, FocusHandle, HitboxBehavior, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PinchEvent, Pixels, ScrollEvent, Window,
};
use pob_core::Game;
use pob_tree_model::camera::Camera;
use pob_tree_model::draw::{BasePointer, RING_FRAME_MS, flavour_texts, has_turning_rings};
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::layout::{NodeStyle, TreeGraph};
use pob_tree_model::scene::TreeScene;

use super::canvas::text::CanvasText;
use super::canvas::{CanvasLayers, Frame, Revisions, TreeCanvas, fill_tiles, snapped};
use super::tiles::job::SceneParts;
use super::tiles::warm;
use super::{PlacedBuild, TreeTab};

impl TreeTab {
    /// Prepares a frame of the canvas at `bounds`: sizes the view, places the camera for
    /// a new build, turns the rings, and starts the jobs of missing tiles.
    pub(crate) fn prepare_frame(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Frame {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let device = window.scale_factor();
        let view = Size::new(f64::from(bounds.size.width), f64::from(bounds.size.height));
        self.pointer.origin = bounds.origin;
        let mut frame = Frame::new(hitbox);
        let Some(tree) = &self.tree else {
            return frame;
        };
        let graph = Arc::clone(&tree.build.graph);
        self.view.resize(view, &graph);
        let placed = Some(PlacedBuild {
            generation: self.session.read(cx).build_generation(),
            compared: self
                .role
                .compared_build()
                .and_then(|builds| Some(builds.read(cx).active_row()?.id)),
        });
        if self.placed != placed && !view.is_empty() {
            self.placed = placed;
            self.saved_view.clear();
            if self.role.shows_active()
                && let Some(build) = self.session.read(cx).build().cloned()
            {
                let saved_search = build.view_state.tree_view.search.clone();
                if self.search.query() != saved_search {
                    self.search
                        .set_query(saved_search.clone(), Some(&tree.build));
                    let input = self.search_input.clone();
                    cx.defer(move |cx| {
                        input.update(cx, |field, cx| field.set_text(saved_search, cx));
                    });
                }
                self.refresh_overlay_marks();
            }
            self.show_build(&graph, cx);
        }
        if let Some(node_id) = self.pending_focus
            && !view.is_empty()
        {
            self.pending_focus = None;
            self.apply_focus_node(node_id, cx);
        }
        self.apply_pending_center(cx);
        if !view.is_empty() {
            self.keep_camera(cx);
        }
        let Some(camera) = self.view.camera().map(|camera| snapped(camera, device)) else {
            return frame;
        };
        self.turn_rings(camera, window, cx);
        let revisions = Revisions {
            base: self.base_revision,
            overlay: self.overlay_revision,
        };
        fill_tiles(self, &mut frame, (camera, view, device), revisions, cx);
        if let Some(tree) = &self.tree {
            frame.texts = flavour_texts(&tree.build.graph, &tree.build.marks, (camera, view))
                .iter()
                .filter_map(|text| CanvasText::new(text, window, cx))
                .collect();
        }
        frame
    }

    /// Shows the open build as the user left it before a switch of the game or of the tree version.
    /// Another build shows its allocated passives, or the whole tree without them. The camera of a
    /// build file is for a window of another size, so it can show an empty part of the tree.
    fn show_build(&mut self, graph: &TreeGraph, cx: &Context<Self>) {
        let kept = self
            .open_build(cx)
            .and_then(|(game, id)| self.cameras.get(&game).filter(|(kept, _)| *kept == id));
        if let Some((_, camera)) = kept {
            self.view.custom = *camera;
            return;
        }
        let allocated = self.tree.as_ref().map(|tree| &tree.build.marks.allocated);
        let points: Vec<Point> = graph
            .nodes()
            .iter()
            .filter(|node| {
                node.kind != NodeStyle::Start
                    && node.ascendancy_name.is_none()
                    && allocated.is_some_and(|allocated| allocated.contains(&node.id))
            })
            .map(|node| node.position)
            .collect();
        self.view.show_points(&points);
    }

    fn keep_camera(&mut self, cx: &Context<Self>) {
        if let Some((game, id)) = self.open_build(cx) {
            self.cameras.insert(game, (id, self.view.custom));
        }
    }

    /// The active build, when the tree shows it.
    fn open_build(&self, cx: &Context<Self>) -> Option<(Game, u64)> {
        if !self.role.shows_active() {
            return None;
        }
        let build = self.session.read(cx).build()?;
        Some((build.game, build.session.open_build_id))
    }

    /// Decodes the art that the tree of the build draws in the background, so that the first
    /// paint of the tree does not wait for it.
    pub(super) fn warm_art(&self, cx: &Context<Self>) {
        if let Some(parts) = self.scene_parts() {
            warm::warm(parts, cx.background_executor());
        }
    }

    /// Advances the ring clock while turning rings show, unless the user asked for reduced
    /// motion. A change of the clock paints the overlay again.
    fn turn_rings(&mut self, camera: Camera, window: &Window, cx: &mut Context<Self>) {
        let turning = self
            .scene(camera)
            .is_some_and(|scene| has_turning_rings(&scene));
        if cx.reduce_motion() || !turning || !window.is_window_active() {
            self.ring_timer = None;
            return;
        }
        let elapsed = self.clock_start.elapsed().as_secs_f64() * 1000.0;
        let clock = (elapsed / RING_FRAME_MS).floor() * RING_FRAME_MS;
        if (clock - self.ring_clock).abs() >= 1.0 {
            self.ring_clock = clock;
            self.overlay_revision += 1;
        }
        if self.ring_timer.is_none() {
            let wait = Duration::from_secs_f64((clock + RING_FRAME_MS - elapsed).max(1.0) / 1000.0);
            self.ring_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |tab, cx| {
                    tab.ring_timer = None;
                    cx.notify();
                });
            }));
        }
    }

    /// The marks of the base layer that the pointer changes. A change paints the base again.
    pub(crate) fn base_pointer(&self) -> BasePointer {
        let camera = self.view.camera().unwrap_or(Camera {
            scale: 1.0,
            offset: Point::default(),
        });
        self.scene(camera)
            .map_or_else(BasePointer::default, |scene| BasePointer::of(&scene))
    }

    /// The scene of the tree under `camera`, with the marks of the build and the pointer.
    fn scene(&self, camera: Camera) -> Option<TreeScene<'_>> {
        let tree = self.tree.as_ref()?;
        Some(TreeScene {
            graph: &tree.build.graph,
            art: tree.data.art.as_deref(),
            camera,
            size: self.view.size,
            build: &tree.build.marks,
            pointer: &self.marks,
            ring_clock: self.ring_clock,
        })
    }
}

impl TreeCanvas for TreeTab {
    fn layers(&mut self) -> &mut CanvasLayers {
        &mut self.layers
    }

    fn scene_parts(&self) -> Option<SceneParts> {
        let tree = self.tree.as_ref()?;
        Some(SceneParts {
            pointer: Arc::clone(&self.marks),
            ring_clock: self.ring_clock,
            ..SceneParts::base(&tree.data, &tree.build)
        })
    }

    fn canvas_focus(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn is_panning(&self) -> bool {
        self.pointer.is_panning()
    }

    fn pointer_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mouse_down(event, window, cx);
    }

    fn pointer_move(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.mouse_move(event, over, window, cx);
    }

    fn pointer_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        self.mouse_up(event, cx);
    }

    fn pointer_exit(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.pointer_left_window(window, cx);
    }

    fn pointer_pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        self.pinch(event, cx);
    }

    fn pointer_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll(event, window, cx);
    }
}
