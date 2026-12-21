//! The camera of the tree canvas: the fit, the user's pan and zoom, and the camera that a build
//! saves.

use pob_tree_model::camera::{Camera, MAX_SCALE, MIN_SCALE};
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::layout::TreeGraph;

/// The zoom factor of a zoom key or a zoom button.
const ZOOM_STEP: f64 = 1.25;
/// The number of zoom steps for Shift+wheel and Shift+PageUp/PageDown
/// (upstream `PassiveTreeView.lua`).
pub(crate) const SHIFT_ZOOM_STEPS: i32 = 3;
/// The view pixels that one arrow key press moves the tree.
pub(crate) const PAN_STEP: f64 = 80.0;
/// The wheel delta whose zoom is the largest, in pixels.
const MAX_WHEEL_DELTA: f64 = 240.0;
const WHEEL_ZOOM_SENSITIVITY: f64 = 0.0018;
/// The zoom factor range of one pinch event, so that a large delta cannot flip or zero the scale.
const MIN_PINCH_ZOOM: f64 = 0.5;
const MAX_PINCH_ZOOM: f64 = 2.0;
/// The zoom of a Ctrl-click: two upstream zoom steps.
pub(crate) const CLICK_ZOOM: f64 = 1.2 * 1.2;
/// The zoom of a saved camera is `1.2 ^ zoom_level` times the base scale.
const ZOOM_BASE: f64 = 1.2;
/// Upstream `PassiveTreeView:Focus` zoom level (`1.2 ^ 12`, commit `9edge8c25a`).
const FOCUS_ZOOM_LEVEL: f64 = 12.0;
/// A saved camera sees the tree this many times its size across the shorter side of the view.
const TREE_MARGIN: f64 = 1.1;
/// The camera of a new build, which shows the fit.
const DEFAULT_SAVED: (f64, f64, f64) = (3.0, 0.0, 0.0);

/// The camera of the canvas. It shows the fit until the user pans or zooms.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct TreeView {
    /// The view size, in view pixels.
    pub(crate) size: Size,
    /// The camera that fits the tree in the view.
    pub(crate) fit: Option<Camera>,
    /// The camera that the user chose.
    pub(crate) custom: Option<Camera>,
}

impl TreeView {
    /// The camera that the canvas shows.
    pub(crate) fn camera(&self) -> Option<Camera> {
        self.custom.or(self.fit)
    }

    /// Sets the view size and the fit of `graph` in it.
    pub(crate) fn resize(&mut self, size: Size, graph: &TreeGraph) {
        if self.size == size && self.fit.is_some() {
            return;
        }
        self.size = size;
        self.fit = Some(Camera::fit(
            graph.nodes().iter().map(|node| node.position),
            size,
            0.0,
        ));
    }

    /// Applies `change` to the shown camera, which becomes the custom camera.
    pub(crate) fn update(&mut self, change: impl FnOnce(Camera) -> Camera) {
        if let Some(camera) = self.camera() {
            self.custom = Some(change(camera));
        }
    }

    /// Zooms by `factor` about the view center.
    pub(crate) fn zoom_center(&mut self, factor: f64) {
        let center = Point::new(self.size.width / 2.0, self.size.height / 2.0);
        self.update(|camera| camera.zoom_at(factor, center));
    }

    /// Zooms by `steps` zoom steps about the view center (positive zooms in, negative zooms out).
    pub(crate) fn zoom_steps(&mut self, steps: i32) {
        self.zoom_center(ZOOM_STEP.powi(steps));
    }

    /// Zooms in one step.
    pub(crate) fn zoom_in(&mut self) {
        self.zoom_steps(1);
    }

    /// Zooms out one step.
    pub(crate) fn zoom_out(&mut self) {
        self.zoom_steps(-1);
    }

    /// Moves the tree by `(dx, dy)` view pixels.
    pub(crate) fn pan(&mut self, dx: f64, dy: f64) {
        self.update(|camera| camera.pan_by(Point::default(), Point::new(dx, dy)));
    }

    /// Shows the fit again.
    pub(crate) fn reset(&mut self) {
        self.custom = None;
    }

    /// Clears the cached fit and custom camera when the tree changes.
    pub(crate) fn clear_tree(&mut self) {
        self.fit = None;
        self.custom = None;
    }

    /// Shows the camera `(zoom_level, zoom_x, zoom_y)` that a build saved, or the fit for the
    /// default camera.
    pub(crate) fn restore(&mut self, saved: (f64, f64, f64), graph: &TreeGraph) {
        let (zoom_level, zoom_x, zoom_y) = saved;
        self.custom = (saved != DEFAULT_SAVED).then(|| Camera {
            scale: base_scale(self.size, graph) * ZOOM_BASE.powf(zoom_level),
            offset: Point::new(
                zoom_x + self.size.width / 2.0,
                zoom_y + self.size.height / 2.0,
            ),
        });
    }

    /// Pans the camera so that `world` sits at the center of the view, keeping the current scale.
    pub(crate) fn center_on(&mut self, world: Point) {
        let size = self.size;
        self.update(|camera| camera.center_on(world, size));
    }

    /// Zooms to the upstream focus level (`1.2 ^ 12`) and centers `world` in the view.
    pub(crate) fn focus_on(&mut self, world: Point, graph: &TreeGraph) {
        let scale = (base_scale(self.size, graph) * ZOOM_BASE.powf(FOCUS_ZOOM_LEVEL))
            .clamp(MIN_SCALE, MAX_SCALE);
        let camera = Camera {
            scale,
            offset: Point::default(),
        }
        .center_on(world, self.size);
        self.custom = Some(camera);
    }

    /// The camera to save in the build: `(zoom_level, zoom_x, zoom_y)`.
    pub(crate) fn saved(&self, graph: &TreeGraph) -> Option<(f64, f64, f64)> {
        let camera = self.camera()?;
        Some((
            (camera.scale / base_scale(self.size, graph)).ln() / ZOOM_BASE.ln(),
            camera.offset.x - self.size.width / 2.0,
            camera.offset.y - self.size.height / 2.0,
        ))
    }
}

/// The zoom factor of a wheel move of `delta_y` pixels: down zooms out. Holding Shift zooms
/// [`SHIFT_ZOOM_STEPS`] steps.
pub(crate) fn wheel_zoom_factor(delta_y: f64, shift: bool) -> f64 {
    let base = (-delta_y.clamp(-MAX_WHEEL_DELTA, MAX_WHEEL_DELTA) * WHEEL_ZOOM_SENSITIVITY).exp();
    if shift {
        base.powi(SHIFT_ZOOM_STEPS)
    } else {
        base
    }
}

/// The zoom factor of a pinch event of `delta`, where 0.1 zooms in 10%. `None` for no zoom.
pub(crate) fn pinch_zoom_factor(delta: f32) -> Option<f64> {
    (delta.is_finite() && delta != 0.0)
        .then(|| (1.0 + f64::from(delta)).clamp(MIN_PINCH_ZOOM, MAX_PINCH_ZOOM))
}

/// The smallest and the largest corner of the box of the nodes of `graph`. `None` without
/// nodes.
pub(crate) fn node_bounds(graph: &TreeGraph) -> Option<(Point, Point)> {
    let mut nodes = graph.nodes().iter().map(|node| node.position);
    let first = nodes.next()?;
    Some(nodes.fold((first, first), |(min, max), at| {
        (
            Point::new(min.x.min(at.x), min.y.min(at.y)),
            Point::new(max.x.max(at.x), max.y.max(at.y)),
        )
    }))
}

/// The scale at which the tree fills the shorter side of the view with a margin.
fn base_scale(size: Size, graph: &TreeGraph) -> f64 {
    let span = node_bounds(graph).map_or(1.0, |(min, max)| (max.x - min.x).min(max.y - min.y));
    size.width.min(size.height) / (span.max(1.0) * TREE_MARGIN)
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_tree_model::geometry::{Point, Size};
    use pob_tree_model::layout::{GraphNode, NodeStyle, TreeGraph};

    use super::{TreeView, pinch_zoom_factor, wheel_zoom_factor};

    type TestResult = Result<(), &'static str>;

    fn graph() -> TreeGraph {
        let node = |id, x, y| GraphNode::new(id, NodeStyle::Normal, Point::new(x, y));
        TreeGraph::from_parts(
            Game::Poe1,
            vec![node(1, -1000.0, -500.0), node(2, 1000.0, 500.0)],
            Vec::new(),
        )
    }

    fn view() -> TreeView {
        let mut view = TreeView::default();
        view.resize(Size::new(800.0, 600.0), &graph());
        view
    }

    #[test]
    fn shows_the_fit_until_the_user_moves_the_tree() -> TestResult {
        let mut view = view();
        assert_eq!(view.camera(), view.fit);
        view.pan(10.0, -5.0);
        let fit = view.fit.ok_or("no fit")?;
        let moved = view.camera().ok_or("no camera")?;
        assert_eq!(
            moved.offset,
            Point::new(fit.offset.x + 10.0, fit.offset.y - 5.0)
        );
        view.reset();
        assert_eq!(view.camera(), view.fit);
        Ok(())
    }

    #[test]
    fn zooms_about_the_view_center() -> TestResult {
        let mut view = view();
        let before = view.camera().ok_or("no camera")?;
        let center = Point::new(400.0, 300.0);
        view.zoom_in();
        let after = view.camera().ok_or("no camera")?;
        assert!((after.scale / before.scale - 1.25).abs() < 1e-12);
        assert!(before.unproject(center).distance(after.unproject(center)) < 1e-9);
        Ok(())
    }

    #[test]
    fn restores_the_camera_that_it_saves() -> TestResult {
        let graph = graph();
        let mut view = view();
        view.pan(37.0, 12.0);
        view.zoom_in();
        let saved = view.saved(&graph).ok_or("no camera")?;
        let shown = view.camera().ok_or("no camera")?;
        let mut restored = TreeView::default();
        restored.resize(view.size, &graph);
        restored.restore(saved, &graph);
        let again = restored.camera().ok_or("no camera")?;
        assert!((shown.scale - again.scale).abs() < 1e-9);
        assert!(shown.offset.distance(again.offset) < 1e-9);
        Ok(())
    }

    #[test]
    fn shows_the_fit_for_the_default_saved_camera() {
        let graph = graph();
        let mut view = view();
        view.pan(5.0, 5.0);
        view.restore((3.0, 0.0, 0.0), &graph);
        assert_eq!(view.camera(), view.fit);
    }

    #[test]
    fn zooms_out_on_a_wheel_move_down() {
        assert!(wheel_zoom_factor(100.0, false) < 1.0);
        assert!(wheel_zoom_factor(-100.0, false) > 1.0);
        assert!((wheel_zoom_factor(1e6, false) - wheel_zoom_factor(240.0, false)).abs() < 1e-12);
        let single = wheel_zoom_factor(-100.0, false);
        let shifted = wheel_zoom_factor(-100.0, true);
        assert!((shifted - single.powi(3)).abs() < 1e-12);
    }

    #[test]
    fn limits_the_zoom_of_one_pinch_event() {
        let factor = |delta: f32| pinch_zoom_factor(delta).unwrap_or(f64::NAN);
        assert!((factor(0.5) - 1.5).abs() < 1e-12);
        assert!((factor(-0.25) - 0.75).abs() < 1e-12);
        assert!((factor(-1.0) - 0.5).abs() < 1e-12);
        assert!((factor(-5.0) - 0.5).abs() < 1e-12);
        assert!((factor(10.0) - 2.0).abs() < 1e-12);
        for delta in [0.0, f32::NAN, f32::INFINITY] {
            assert_eq!(pinch_zoom_factor(delta), None);
        }
    }

    #[test]
    fn recomputes_the_fit_after_clearing_the_tree_at_the_same_size() -> TestResult {
        let mut view = view();
        let first_fit = view.fit.ok_or("no fit")?;
        view.pan(25.0, -15.0);
        assert!(view.custom.is_some());

        let node = |id, x, y| GraphNode::new(id, NodeStyle::Normal, Point::new(x, y));
        let other = TreeGraph::from_parts(
            Game::Poe2,
            vec![node(1, -5000.0, -3000.0), node(2, 15000.0, 9000.0)],
            Vec::new(),
        );
        view.clear_tree();
        view.resize(view.size, &other);
        let second_fit = view.fit.ok_or("no second fit")?;
        assert_ne!(second_fit, first_fit);
        assert_eq!(view.camera(), Some(second_fit));
        view.pan(10.0, 10.0);
        view.reset();
        assert_eq!(view.camera(), Some(second_fit));
        Ok(())
    }

    #[test]
    fn focus_on_centers_the_node_at_upstream_zoom_level_12() -> TestResult {
        let node = |id, x, y| GraphNode::new(id, NodeStyle::Normal, Point::new(x, y));
        let graph = TreeGraph::from_parts(
            Game::Poe2,
            vec![node(1, -10_000.0, -10_000.0), node(2, 10_000.0, 10_000.0)],
            Vec::new(),
        );
        let mut view = TreeView::default();
        view.resize(Size::new(800.0, 600.0), &graph);
        let target = Point::new(400.0, -250.0);
        view.focus_on(target, &graph);
        let camera = view.camera().ok_or("no focused camera")?;
        let projected = camera.project(target);
        assert!(
            projected.distance(Point::new(view.size.width / 2.0, view.size.height / 2.0)) < 1e-9
        );
        let (zoom_level, _, _) = view.saved(&graph).ok_or("no saved camera")?;
        assert!((zoom_level - super::FOCUS_ZOOM_LEVEL).abs() < 1e-6);
        Ok(())
    }
}
