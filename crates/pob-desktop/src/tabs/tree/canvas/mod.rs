//! A canvas of raster tree tiles that the pointer pans and zooms. The Tree tab and the Atlas
//! tree canvas share it: the camera, the tiles of a frame, the raster jobs that paint more, the
//! paint of the tiles, and the pointer events of the canvas.

pub(crate) mod text;
pub(crate) mod view;

use std::sync::Arc;

use gpui::{
    App, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, Entity, FocusHandle,
    Hitbox, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels,
    RenderImage, ScrollEvent, Window, outline, point, px, size,
};
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::{Point, Size};
use rubigo::Theme;

use self::text::CanvasText;
use crate::tabs::tree::tiles::area::tile_sets;
use crate::tabs::tree::tiles::batch::RasterBatch;
use crate::tabs::tree::tiles::grid::TileGrid;
use crate::tabs::tree::tiles::job::{self, LayerKind, SceneParts};
use crate::tabs::tree::tiles::layer::{LayerKey, LayerSlot, TileDraw};

/// The painted tiles of the base layer and of the overlay of a canvas.
#[derive(Debug)]
pub(crate) struct CanvasLayers {
    base: LayerSlot,
    overlay: LayerSlot,
}

impl Default for CanvasLayers {
    fn default() -> Self {
        Self {
            base: LayerSlot::opaque(),
            overlay: LayerSlot::transparent(),
        }
    }
}

impl CanvasLayers {
    /// The tiles of the layer `kind`.
    pub(crate) fn slot(&mut self, kind: LayerKind) -> &mut LayerSlot {
        match kind {
            LayerKind::Base => &mut self.base,
            LayerKind::Overlay => &mut self.overlay,
        }
    }

    /// Forgets the tiles of both layers, as for another tree.
    pub(crate) fn clear(&mut self) {
        self.base.clear();
        self.overlay.clear();
    }
}

/// A view of a tree that paints raster tiles and that the pointer moves.
pub(crate) trait TreeCanvas: Sized + 'static {
    /// The tiles of the layers.
    fn layers(&mut self) -> &mut CanvasLayers;
    /// What a raster job of the tree reads. `None` without a tree.
    fn scene_parts(&self) -> Option<SceneParts>;
    /// The keyboard focus of the canvas.
    fn canvas_focus(&self) -> &FocusHandle;
    /// Whether a press drags the view.
    fn is_panning(&self) -> bool;
    /// A press on the canvas.
    fn pointer_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>);
    /// A move of the pointer. `over` tells if the pointer is on the canvas.
    fn pointer_move(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        window: &Window,
        cx: &mut Context<Self>,
    );
    /// A release of a press anywhere in the window.
    fn pointer_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>);
    /// The pointer left the window.
    fn pointer_exit(&mut self, window: &Window, cx: &mut Context<Self>);
    /// A trackpad pinch on the canvas.
    fn pointer_pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>);
    /// A wheel or trackpad scroll on the canvas.
    fn pointer_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>);
}

/// What the paint of one frame reads.
pub(crate) struct Frame {
    base: Vec<TileDraw>,
    /// The texts between the base layer and the overlay.
    pub(crate) texts: Vec<CanvasText>,
    overlay: Vec<TileDraw>,
    retired: Vec<Arc<RenderImage>>,
    hitbox: Hitbox,
}

impl Frame {
    /// A frame without tiles that listens to the pointer in `hitbox`.
    pub(crate) fn new(hitbox: Hitbox) -> Self {
        Self {
            base: Vec::new(),
            texts: Vec::new(),
            overlay: Vec::new(),
            retired: Vec::new(),
            hitbox,
        }
    }
}

/// The content revisions of the base layer and the overlay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Revisions {
    pub(crate) base: u64,
    pub(crate) overlay: u64,
}

/// Last pointer event observed while a canvas tooltip was Alt-locked, applied on unlock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DeferredMove {
    /// Pointer moved to this window position while locked.
    Moved(gpui::Point<Pixels>),
    /// Pointer exited the window while locked.
    Exited,
}

/// Resolves a [`DeferredMove`] into the hovered `(node_id, window_position)` once a canvas
/// tooltip unlocks. Returns `None` when the pointer left the window, left the canvas, or landed
/// on empty space.
pub(crate) fn resolve_deferred_move(
    moved: DeferredMove,
    origin: gpui::Point<Pixels>,
    view_size: Size,
    node_at: impl FnOnce(Point) -> Option<u32>,
) -> Option<(u32, gpui::Point<Pixels>)> {
    let DeferredMove::Moved(pos) = moved else {
        return None;
    };
    let at = view_point(origin, pos);
    let inside = at.x >= 0.0 && at.y >= 0.0 && at.x <= view_size.width && at.y <= view_size.height;
    inside.then(|| node_at(at).map(|id| (id, pos))).flatten()
}

/// The view point of the window `position` on a canvas whose top-left corner is at `origin`.
pub(crate) fn view_point(origin: gpui::Point<Pixels>, position: gpui::Point<Pixels>) -> Point {
    let at = position - origin;
    Point::new(f64::from(at.x), f64::from(at.y))
}

/// The camera with its offset on whole device pixels, so that tiles paint 1:1.
pub(crate) fn snapped(camera: Camera, device: f32) -> Camera {
    let device = f64::from(device);
    Camera {
        offset: Point::new(
            (camera.offset.x * device).round() / device,
            (camera.offset.y * device).round() / device,
        ),
        ..camera
    }
}

/// Adds to `frame` the tiles of both layers of `canvas` at `camera` in a `view` of `device`
/// pixels per view pixel, and starts the jobs that paint the missing tiles.
pub(crate) fn fill_tiles<T: TreeCanvas>(
    canvas: &mut T,
    frame: &mut Frame,
    (camera, view, device): (Camera, Size, f32),
    revisions: Revisions,
    cx: &mut Context<T>,
) {
    let grid = TileGrid {
        scale: camera.scale,
        device,
    };
    let [visible, prefetch, keep] = tile_sets(grid, camera, view);
    let base = LayerKey {
        revision: revisions.base,
        grid,
    };
    let overlay = LayerKey {
        revision: revisions.overlay,
        grid,
    };
    let wanted = canvas
        .layers()
        .slot(LayerKind::Base)
        .want(base, (&visible, &prefetch, &keep));
    if let Some(tiles) = wanted {
        spawn_job(canvas, LayerKind::Base, tiles, cx);
    }
    let overlay_keep = grid.tiles_in_view(camera, view, 2);
    let wanted = canvas
        .layers()
        .slot(LayerKind::Overlay)
        .want(overlay, (&visible, &visible, &overlay_keep));
    if let Some(tiles) = wanted {
        spawn_job(canvas, LayerKind::Overlay, tiles, cx);
    }
    for kind in [LayerKind::Base, LayerKind::Overlay] {
        let slot = canvas.layers().slot(kind);
        let draws = slot.draws(camera, view);
        frame.retired.extend(slot.take_retired());
        match kind {
            LayerKind::Base => frame.base = draws,
            LayerKind::Overlay => frame.overlay = draws,
        }
    }
}

fn spawn_job<T: TreeCanvas>(
    canvas: &mut T,
    kind: LayerKind,
    batch: RasterBatch,
    cx: &mut Context<T>,
) {
    let Some(parts) = canvas.scene_parts() else {
        canvas.layers().slot(kind).cancel();
        return;
    };
    let ticket = batch.ticket.clone();
    let task = cx
        .background_executor()
        .spawn(async move { job::run(&parts, kind, &batch) });
    cx.spawn(async move |this, cx| {
        let painted = task.await;
        let _ = this.update(cx, |canvas, cx| {
            if canvas.layers().slot(kind).finish(&ticket, painted) {
                cx.notify();
            }
        });
    })
    .detach();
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
fn paint_focus_and_cursor<T: TreeCanvas>(
    canvas: &Entity<T>,
    bounds: Bounds<Pixels>,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &App,
) {
    let (panning, focused) = {
        let canvas = canvas.read(cx);
        (
            canvas.is_panning(),
            canvas.canvas_focus().is_focused(window),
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
pub(crate) fn paint<T: TreeCanvas>(
    canvas: &Entity<T>,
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
        for text in &frame.texts {
            text.paint(bounds.origin, window, cx);
        }
        paint_tiles(&frame.overlay, bounds.origin, window);
    });
    let hitbox = frame.hitbox;
    paint_focus_and_cursor(canvas, bounds, &hitbox, window, cx);
    listen_to_pointer(canvas, &hitbox, window);
    listen_to_zoom(canvas, &hitbox, window);
}

/// Listens to the presses, moves, and exit of the pointer on the canvas.
fn listen_to_pointer<T: TreeCanvas>(canvas: &Entity<T>, hitbox: &Hitbox, window: &mut Window) {
    let entity = canvas.clone();
    let down_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.bubble() && down_hitbox.is_hovered(window) {
            entity.update(cx, |canvas, cx| canvas.pointer_down(event, window, cx));
        }
    });
    let entity = canvas.clone();
    let move_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() {
            let over = move_hitbox.is_hovered(window);
            entity.update(cx, |canvas, cx| {
                canvas.pointer_move(event, over, window, cx);
            });
        }
    });
    let entity = canvas.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() {
            entity.update(cx, |canvas, cx| canvas.pointer_up(event, cx));
        }
    });
    let entity = canvas.clone();
    window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
        if phase.bubble() {
            entity.update(cx, |canvas, cx| canvas.pointer_exit(window, cx));
        }
    });
}

/// Listens to the trackpad pinch and the scroll wheel, which zoom the canvas.
fn listen_to_zoom<T: TreeCanvas>(canvas: &Entity<T>, hitbox: &Hitbox, window: &mut Window) {
    let entity = canvas.clone();
    let pinch_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
        if phase.bubble() && pinch_hitbox.is_hovered(window) {
            entity.update(cx, |canvas, cx| canvas.pointer_pinch(event, cx));
        }
    });
    let entity = canvas.clone();
    let scroll_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase.bubble() && scroll_hitbox.should_handle_scroll(window) {
            entity.update(cx, |canvas, cx| canvas.pointer_scroll(event, window, cx));
        }
    });
}
