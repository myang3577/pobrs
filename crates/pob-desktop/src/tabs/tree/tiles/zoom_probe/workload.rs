//! Replays zoom steps against the base layer and measures how soon real tiles cover the view.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{Scope, scope};
use std::time::{Duration, Instant};

use pob_core::Game;
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::Point;

use super::super::area::tile_sets;
use super::super::batch::{RasterBatch, RasterTicket};
use super::super::grid::TileGrid;
use super::super::job::{self, LayerKind, PaintedTile, SceneParts};
use super::super::layer::{LayerKey, LayerSlot};
use super::{CENTER, DEVICE, START, VIEW, coverage};
use crate::tabs::tree::canvas::snapped;

/// The time between two trackpad events of a gesture.
const INPUT_INTERVAL: Duration = Duration::from_millis(16);
/// The longest wait for the exact tiles after the last step.
const SETTLE_LIMIT: Duration = Duration::from_secs(5);
const RUNS: usize = 20;

type Completion = (RasterTicket, Vec<PaintedTile>);

/// A zoom from [`START`] about `anchor` by zoom factors that apply one after another, as real
/// input applies them: `setup` factors that settle unmeasured, then the measured `steps`, one
/// input interval apart. The camera settles after the last step.
pub(super) struct Case {
    pub(super) name: String,
    anchor: Point,
    setup: Vec<f64>,
    steps: Vec<f64>,
}

impl Case {
    pub(super) fn new(name: impl Into<String>, setup: &[f64], steps: Vec<f64>) -> Self {
        Self {
            name: name.into(),
            anchor: CENTER,
            setup: setup.to_vec(),
            steps,
        }
    }

    /// The case with its zoom about `anchor` instead of the view center.
    pub(super) fn about(self, anchor: Point) -> Self {
        Self { anchor, ..self }
    }
}

/// Shows `camera` and returns whether the current layer covers the view, with the batch to paint.
pub(super) fn request(slot: &mut LayerSlot, camera: Camera) -> (bool, Option<RasterBatch>) {
    let grid = TileGrid {
        scale: camera.scale,
        device: DEVICE,
    };
    let key = LayerKey { revision: 0, grid };
    let [visible, prefetch, keep] = tile_sets(grid, camera, VIEW);
    let batch = slot.want(key, (&visible, &prefetch, &keep));
    (slot.probe_state(&visible).0, batch)
}

/// Settles `camera`: paints every tile that the slot asks for, prefetch included.
fn settle(parts: &SceneParts, slot: &mut LayerSlot, camera: Camera) {
    while let (_, Some(batch)) = request(slot, camera) {
        slot.finish(&batch.ticket, job::run(parts, LayerKind::Base, &batch));
    }
    drop(slot.take_retired());
}

/// A base layer settled at [`START`].
pub(super) fn prime(parts: &SceneParts) -> LayerSlot {
    let mut slot = LayerSlot::opaque();
    settle(parts, &mut slot, START);
    slot
}

/// The painted tiles that the slot holds, at 1 MiB each.
fn image_count(slot: &LayerSlot) -> usize {
    slot.probe_state(&[]).1
}

#[derive(Default)]
pub(super) struct Measurements {
    coverage_ms: Vec<f64>,
    exact_ms: Vec<f64>,
    gap: f64,
    peak_images: usize,
    steps: usize,
    /// Steps whose first frame had the exact tiles.
    exact_steps: usize,
    /// Steps whose first frame showed background.
    late_steps: usize,
    /// Steps that showed background until the next step.
    uncovered_steps: usize,
}

impl Measurements {
    /// Notes the coverage of a frame at `camera`. Returns whether real tiles cover the view.
    fn frame(&mut self, slot: &LayerSlot, camera: Camera) -> bool {
        let draws = slot.draws(camera, VIEW);
        self.gap = self.gap.max(coverage::gap(&draws, VIEW));
        self.peak_images = self.peak_images.max(image_count(slot));
        coverage::complete(&draws, VIEW)
    }

    #[expect(clippy::print_stderr, reason = "the probe reports its measurements")]
    pub(super) fn report(mut self, game: Game, name: &str) {
        eprintln!(
            "{game:?} {name} | gap {:.1} px | coverage {} ms | exact {} ms | exact at once {}/{} | late {}/{} | uncovered {}/{} | peak {} MiB",
            self.gap,
            summary(&mut self.coverage_ms),
            summary(&mut self.exact_ms),
            self.exact_steps,
            self.steps,
            self.late_steps,
            self.steps,
            self.uncovered_steps,
            self.steps,
            self.peak_images,
        );
    }
}

/// The p50, p95, and largest sample.
fn summary(samples: &mut [f64]) -> String {
    if samples.is_empty() {
        return "-".to_owned();
    }
    samples.sort_by(f64::total_cmp);
    let percentile = |p: usize| samples[(samples.len() * p).div_ceil(100).max(1) - 1];
    format!(
        "{:.2}/{:.2}/{:.2}",
        percentile(50),
        percentile(95),
        percentile(100)
    )
}

/// The raster jobs of one run, on worker threads like the app's background executor.
struct Jobs<'scope, 'env> {
    scope: &'scope Scope<'scope, 'env>,
    parts: &'env SceneParts,
    tx: Sender<Completion>,
    rx: Receiver<Completion>,
}

impl Jobs<'_, '_> {
    fn dispatch(&self, batch: Option<RasterBatch>) {
        let Some(batch) = batch else { return };
        let tx = self.tx.clone();
        let parts = self.parts;
        self.scope.spawn(move || {
            let painted = job::run(parts, LayerKind::Base, &batch);
            let _ = tx.send((batch.ticket, painted));
        });
    }

    /// Shows `camera` from `start` until `deadline`, or until the exact tiles arrive. Returns
    /// when real tiles first covered the view (zero for the first frame), and whether the exact
    /// tiles arrived.
    fn show(
        &self,
        (slot, results): (&mut LayerSlot, &mut Measurements),
        camera: Camera,
        (start, deadline): (Instant, Duration),
    ) -> (Option<Duration>, bool) {
        let (mut exact, batch) = request(slot, camera);
        results.exact_steps += usize::from(exact);
        self.dispatch(batch);
        drop(slot.take_retired());
        let mut covered = results.frame(slot, camera).then_some(Duration::ZERO);
        results.steps += 1;
        results.late_steps += usize::from(covered.is_none());
        while !exact {
            let Some(wait) = deadline.checked_sub(start.elapsed()) else {
                break;
            };
            let Ok((ticket, painted)) = self.rx.recv_timeout(wait) else {
                break;
            };
            slot.finish(&ticket, painted);
            let (ready, batch) = request(slot, camera);
            exact = ready;
            self.dispatch(batch);
            drop(slot.take_retired());
            if results.frame(slot, camera) && covered.is_none() {
                covered = Some(start.elapsed());
            }
        }
        (covered, exact)
    }
}

/// Replays the steps of `case` from `camera` on a settled `slot`.
fn replay(
    jobs: &Jobs<'_, '_>,
    (slot, results): (&mut LayerSlot, &mut Measurements),
    case: &Case,
    mut camera: Camera,
) {
    for (index, &factor) in case.steps.iter().enumerate() {
        camera = camera.zoom_at(factor, case.anchor);
        let last = index + 1 == case.steps.len();
        let deadline = if last { SETTLE_LIMIT } else { INPUT_INTERVAL };
        let start = Instant::now();
        let shown = snapped(camera, DEVICE);
        let (covered, exact) = jobs.show((slot, results), shown, (start, deadline));
        match covered {
            Some(at) => results.coverage_ms.push(at.as_secs_f64() * 1000.0),
            None => results.uncovered_steps += 1,
        }
        if last {
            assert!(
                exact,
                "timed out waiting for exact tiles at {}",
                camera.scale
            );
            results
                .exact_ms
                .push(start.elapsed().as_secs_f64() * 1000.0);
        } else if let Some(wait) = INPUT_INTERVAL.checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
    }
}

/// Replays `case` [`RUNS`] times from a settled [`START`] layer.
pub(super) fn measure(parts: &SceneParts, case: &Case) -> Measurements {
    let mut results = Measurements::default();
    for _ in 0..RUNS {
        let mut slot = prime(parts);
        let mut camera = START;
        for &factor in &case.setup {
            camera = camera.zoom_at(factor, case.anchor);
            settle(parts, &mut slot, snapped(camera, DEVICE));
        }
        results.peak_images = results.peak_images.max(image_count(&slot));
        scope(|scope| {
            let (tx, rx) = mpsc::channel();
            let jobs = Jobs {
                scope,
                parts,
                tx,
                rx,
            };
            replay(&jobs, (&mut slot, &mut results), case, camera);
        });
    }
    results
}
