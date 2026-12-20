//! One frame of the canvas: the camera, the tiles to paint, the raster jobs that paint more,
//! and the pointer events of the canvas.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, Entity, Hitbox,
    HitboxBehavior, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PinchEvent,
    Pixels, RenderImage, ScrollEvent, Window, outline, point, px, size,
};
use pob_tree_model::camera::Camera;
use pob_tree_model::draw::{BasePointer, RING_FRAME_MS, has_turning_rings};
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::scene::TreeScene;
use rubigo::Theme;

use super::TreeTab;
use super::tiles::grid::{TileGrid, TileIndex};
use super::tiles::job::{self, LayerKind, SceneParts};
use super::tiles::layer::{LayerKey, LayerSlot, TileDraw};
use super::tiles::warm;

/// What the paint of one frame reads.
pub(crate) struct Frame {
    base: Vec<TileDraw>,
    overlay: Vec<TileDraw>,
    retired: Vec<Arc<RenderImage>>,
    hitbox: Hitbox,
}

/// The camera with its offset on whole device pixels, so that tiles paint 1:1.
fn snapped(camera: Camera, device: f32) -> Camera {
    let device = f64::from(device);
    Camera {
        offset: Point::new(
            (camera.offset.x * device).round() / device,
            (camera.offset.y * device).round() / device,
        ),
        ..camera
    }
}

/// The tiles of the view, of the view and a ring around it, and of a wider ring to keep.
fn tile_sets(grid: TileGrid, camera: Camera, view: Size) -> [Vec<TileIndex>; 3] {
    [
        grid.tiles_in_view(camera, view, 0),
        grid.tiles_in_view(camera, view, 1),
        grid.tiles_in_view(camera, view, 2),
    ]
}

impl TreeTab {
    /// Prepares a frame of the canvas at `bounds`: sizes the view, applies the saved camera of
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
        let mut frame = Frame {
            base: Vec::new(),
            overlay: Vec::new(),
            retired: Vec::new(),
            hitbox,
        };
        let Some(tree) = &self.tree else {
            return frame;
        };
        let graph = Arc::clone(&tree.build.graph);
        self.view.resize(view, &graph);
        let generation = self.session.read(cx).build_generation();
        if self.shown_generation != Some(generation) && !view.is_empty() {
            self.shown_generation = Some(generation);
            self.saved_view.clear();
            if self.role.shows_active()
                && let Some(build) = self.session.read(cx).build().cloned()
            {
                let saved = &build.view_state.tree_view;
                self.view
                    .restore((saved.zoom_level, saved.zoom_x, saved.zoom_y), &graph);
                let saved_search = saved.search.clone();
                if self.search.query() != saved_search {
                    self.search
                        .set_query(saved_search.clone(), Some(&tree.build));
                    let input = self.search_input.clone();
                    cx.defer(move |cx| {
                        input.update(cx, |field, cx| field.set_text(saved_search, cx));
                    });
                }
                self.diff.sync_from_build(saved.show_stat_differences);
                self.refresh_overlay_marks();
            }
        }
        let Some(camera) = self.view.camera().map(|camera| snapped(camera, device)) else {
            return frame;
        };
        self.turn_rings(camera, window, cx);
        let grid = TileGrid {
            scale: camera.scale,
            device,
        };
        let [visible, prefetch, keep] = tile_sets(grid, camera, view);
        let base = LayerKey {
            revision: self.base_revision,
            grid,
        };
        let overlay = LayerKey {
            revision: self.overlay_revision,
            grid,
        };
        if let Some(tiles) = self.base.want(base, (&visible, &prefetch, &keep)) {
            self.spawn_job(LayerKind::Base, base, tiles, cx);
        }
        if let Some(tiles) = self.overlay.want(overlay, (&visible, &visible, &keep)) {
            self.spawn_job(LayerKind::Overlay, overlay, tiles, cx);
        }
        frame.base = self.base.draws(camera);
        frame.overlay = self.overlay.draws(camera);
        frame.retired = self.base.take_retired();
        frame.retired.extend(self.overlay.take_retired());
        frame
    }

    /// Decodes the art that the tree of the build draws in the background, so that the first
    /// paint of the tree does not wait for it.
    pub(super) fn warm_art(&self, cx: &Context<Self>) {
        if let Some(parts) = self.scene_parts() {
            warm::warm(parts, cx.background_executor());
        }
    }

    fn scene_parts(&self) -> Option<SceneParts> {
        let tree = self.tree.as_ref()?;
        Some(SceneParts {
            pointer: Arc::clone(&self.marks),
            ring_clock: self.ring_clock,
            ..SceneParts::base(&tree.data, &tree.build)
        })
    }

    fn slot(&mut self, kind: LayerKind) -> &mut LayerSlot {
        match kind {
            LayerKind::Base => &mut self.base,
            LayerKind::Overlay => &mut self.overlay,
        }
    }

    fn spawn_job(
        &mut self,
        kind: LayerKind,
        key: LayerKey,
        tiles: Vec<TileIndex>,
        cx: &mut Context<Self>,
    ) {
        let Some(parts) = self.scene_parts() else {
            self.slot(kind).cancel(key);
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { job::run(&parts, kind, key.grid, &tiles) });
        cx.spawn(async move |this, cx| {
            let painted = task.await;
            let _ = this.update(cx, |tab, cx| {
                tab.slot(kind).finish(key, painted);
                cx.notify();
            });
        })
        .detach();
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

fn paint_tiles(draws: &[TileDraw], origin: gpui::Point<Pixels>, window: &mut Window) {
    for draw in draws {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "view pixels fit f32 with room to spare"
        )]
        let bounds = Bounds {
            origin: origin + point(px(draw.origin.x as f32), px(draw.origin.y as f32)),
            size: size(px(draw.size.width as f32), px(draw.size.height as f32)),
        };
        let _ = window.paint_image(
            bounds,
            bounds,
            Corners::default(),
            Arc::clone(&draw.image),
            0,
            false,
        );
    }
}

/// Paints the ring of the keyboard focus, and sets the open hand cursor, or the closed hand while
/// the pointer pans the tree.
fn paint_focus_and_cursor(
    tab: &Entity<TreeTab>,
    bounds: Bounds<Pixels>,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &App,
) {
    let (panning, focused) = {
        let tab = tab.read(cx);
        (
            tab.pointer.is_panning(),
            tab.focus_handle.is_focused(window),
        )
    };
    // The canvas covers the focus ring of its parent, so it paints the ring of the keyboard focus.
    if focused && window.last_input_was_keyboard() {
        let accent = Theme::get(cx).colors.accent;
        window.paint_quad(outline(bounds, accent, BorderStyle::Solid).border_widths(px(2.)));
    }
    if panning {
        window.set_window_cursor_style(CursorStyle::ClosedHand);
    } else {
        window.set_cursor_style(CursorStyle::OpenHand, hitbox);
    }
}

/// Paints the tiles of `frame` into `bounds` and listens to the pointer on the canvas.
pub(crate) fn paint(
    tab: &Entity<TreeTab>,
    bounds: Bounds<Pixels>,
    frame: Frame,
    window: &mut Window,
    cx: &mut App,
) {
    for image in frame.retired {
        let _ = window.drop_image(image);
    }
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        paint_tiles(&frame.base, bounds.origin, window);
        paint_tiles(&frame.overlay, bounds.origin, window);
    });
    let hitbox = frame.hitbox;
    paint_focus_and_cursor(tab, bounds, &hitbox, window, cx);
    listen_to_pointer(tab, &hitbox, window);
    listen_to_zoom(tab, &hitbox, window);
}

/// Listens to the presses, moves, and exit of the pointer on the canvas.
fn listen_to_pointer(tab: &Entity<TreeTab>, hitbox: &Hitbox, window: &mut Window) {
    let entity = tab.clone();
    let down_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.bubble() && down_hitbox.is_hovered(window) {
            entity.update(cx, |tab, cx| tab.mouse_down(event, window, cx));
        }
    });
    let entity = tab.clone();
    let move_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() {
            let over = move_hitbox.is_hovered(window);
            entity.update(cx, |tab, cx| tab.mouse_move(event, over, cx));
        }
    });
    let entity = tab.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() {
            entity.update(cx, |tab, cx| tab.mouse_up(event, cx));
        }
    });
    let entity = tab.clone();
    window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
        if phase.bubble() {
            entity.update(cx, TreeTab::pointer_left_window);
        }
    });
}

/// Listens to the trackpad pinch and the scroll wheel, which zoom the canvas.
fn listen_to_zoom(tab: &Entity<TreeTab>, hitbox: &Hitbox, window: &mut Window) {
    let entity = tab.clone();
    let pinch_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
        if phase.bubble() && pinch_hitbox.is_hovered(window) {
            entity.update(cx, |tab, cx| tab.pinch(event, cx));
        }
    });
    let entity = tab.clone();
    let scroll_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase.bubble() && scroll_hitbox.should_handle_scroll(window) {
            entity.update(cx, |tab, cx| tab.scroll(event, window, cx));
        }
    });
}
