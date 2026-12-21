//! Tests of raster requests, fallback layers, and exact-scale reuse.

use std::sync::Arc;

use gpui::RenderImage;
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::{Point, Size};

use super::super::grid::{TileGrid, TileIndex};
use super::{LayerKey, LayerSlot, RasterBatch};

type TestResult = Result<(), &'static str>;

const FIRST: TileIndex = (0, 0);
const SECOND: TileIndex = (1, 0);
const VIEW: Size = Size::new(512.0, 256.0);

fn key(revision: u64, scale: f64) -> LayerKey {
    LayerKey {
        revision,
        grid: TileGrid { scale, device: 2.0 },
    }
}

fn image() -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![image::Frame::new(
        image::RgbaImage::new(1, 1),
    )]))
}

fn want(slot: &mut LayerSlot, key: LayerKey, visible: &[TileIndex]) -> Option<RasterBatch> {
    slot.want(key, (visible, visible, visible))
}

fn complete(slot: &mut LayerSlot, key: LayerKey, image: &Arc<RenderImage>) -> TestResult {
    let job = want(slot, key, &[FIRST]).ok_or("missing job")?;
    assert!(slot.finish(&job.ticket, vec![(FIRST, Some(Arc::clone(image)))]));
    assert!(want(slot, key, &[FIRST]).is_none());
    Ok(())
}

fn assert_draws_only(slot: &LayerSlot, scale: f64, allowed: &[&Arc<RenderImage>]) {
    let draws = slot.draws(
        Camera {
            scale,
            offset: Point::default(),
        },
        VIEW,
    );
    assert_eq!(draws.len(), allowed.len());
    assert!(
        draws
            .iter()
            .all(|draw| allowed.iter().any(|img| Arc::ptr_eq(&draw.image, img)))
    );
}

#[test]
fn asks_for_missing_tiles_once_while_a_job_runs() -> TestResult {
    let mut slot = LayerSlot::opaque();
    let key = key(1, 1.0);
    let visible = [FIRST, SECOND];
    let prefetch = [FIRST, SECOND, (2, 0)];
    let request = |slot: &mut LayerSlot| slot.want(key, (&visible, &prefetch, &prefetch));
    let first = request(&mut slot).ok_or("missing visible job")?;
    assert_eq!(*first.tiles, visible);
    assert!(request(&mut slot).is_none());
    assert!(slot.finish(
        &first.ticket,
        visible.iter().map(|&tile| (tile, None)).collect()
    ));
    let next = request(&mut slot).ok_or("missing prefetch job")?;
    assert_eq!(*next.tiles, [(2, 0)], "the prefetch ring follows the view");
    Ok(())
}

#[test]
fn immediately_replaces_obsolete_work_even_when_returning_to_the_same_key() -> TestResult {
    let mut slot = LayerSlot::opaque();
    let old = key(1, 1.0);
    let first = want(&mut slot, old, &[FIRST]).ok_or("missing first job")?;
    let next = want(&mut slot, key(2, 0.8), &[FIRST]).ok_or("missing newer job")?;
    let last = want(&mut slot, old, &[FIRST]).ok_or("missing return job")?;
    assert!(first.ticket.canceled());
    assert!(next.ticket.canceled());
    assert!(!last.ticket.canceled());
    assert_eq!(*last.tiles, [FIRST]);
    assert!(!slot.finish(&first.ticket, vec![(FIRST, Some(image()))]));
    assert!(!slot.finish(&next.ticket, vec![(FIRST, Some(image()))]));
    assert!(want(&mut slot, old, &[FIRST]).is_none());
    assert_draws_only(&slot, 1.0, &[]);
    let tile = image();
    assert!(slot.finish(&last.ticket, vec![(FIRST, Some(Arc::clone(&tile)))]));
    assert_draws_only(&slot, 1.0, &[&tile]);
    Ok(())
}

#[test]
fn transparent_layer_never_draws_previous_and_current_together() -> TestResult {
    let mut slot = LayerSlot::transparent();
    let old = key(1, 1.0);
    let next = key(2, 1.0);
    let visible = [FIRST, SECOND];
    let prev_a = image();
    let prev_b = image();
    let job = want(&mut slot, old, &visible).ok_or("missing old revision job")?;
    slot.finish(
        &job.ticket,
        vec![
            (FIRST, Some(Arc::clone(&prev_a))),
            (SECOND, Some(Arc::clone(&prev_b))),
        ],
    );
    assert!(want(&mut slot, old, &visible).is_none());

    let next_a = image();
    let next_b = image();
    let job = want(&mut slot, next, &visible).ok_or("missing next revision job")?;
    slot.finish(&job.ticket, vec![(FIRST, Some(Arc::clone(&next_a)))]);
    let job = want(&mut slot, next, &visible).ok_or("missing partial job")?;
    assert_eq!(*job.tiles, [SECOND]);
    assert_draws_only(&slot, 1.0, &[&prev_a, &prev_b]);

    slot.finish(&job.ticket, vec![(SECOND, Some(Arc::clone(&next_b)))]);
    assert!(want(&mut slot, next, &visible).is_none());
    assert_draws_only(&slot, 1.0, &[&next_a, &next_b]);
    Ok(())
}

#[test]
fn partial_grid_does_not_replace_complete_fallback() -> TestResult {
    let mut slot = LayerSlot::opaque();
    let first = key(1, 0.5);
    let second = key(1, 1.0);
    let third = key(1, 0.25);
    let img_g1 = image();
    let img_g2 = image();
    complete(&mut slot, first, &img_g1)?;

    let job = want(&mut slot, second, &[FIRST, SECOND]).ok_or("missing second scale job")?;
    slot.finish(&job.ticket, vec![(FIRST, Some(Arc::clone(&img_g2)))]);
    let _ = want(&mut slot, second, &[FIRST, SECOND]);
    let _ = want(&mut slot, third, &[FIRST]);
    assert_draws_only(&slot, 0.25, &[&img_g1]);
    assert_eq!(slot.take_retired().len(), 0);

    let missing = want(&mut slot, second, &[FIRST, SECOND]).ok_or("missing return job")?;
    assert_eq!(
        *missing.tiles,
        [SECOND],
        "the previously painted tile is reused"
    );
    Ok(())
}

#[test]
fn evicts_least_recent_scale_and_excludes_other_content_or_device_scales() -> TestResult {
    let mut slot = LayerSlot::new(false, 3 * 1024 * 1024);
    let a = key(1, 0.5);
    let b = key(1, 0.8);
    let c = key(1, 1.0);
    let d = key(1, 1.2);
    let img_a = image();
    let img_b = image();
    complete(&mut slot, a, &img_a)?;
    complete(&mut slot, b, &img_b)?;
    complete(&mut slot, c, &image())?;

    assert!(want(&mut slot, a, &[FIRST]).is_none());
    assert_draws_only(&slot, a.grid.scale, &[&img_a]);
    complete(&mut slot, d, &image())?;
    let retired = slot.take_retired();
    assert!(retired.iter().any(|image| Arc::ptr_eq(image, &img_b)));
    assert!(!retired.iter().any(|image| Arc::ptr_eq(image, &img_a)));

    let retina_change = LayerKey {
        grid: TileGrid {
            device: 1.0,
            ..a.grid
        },
        ..a
    };
    assert!(want(&mut slot, retina_change, &[FIRST]).is_some());
    let revision_change = LayerKey { revision: 2, ..a };
    assert!(want(&mut slot, revision_change, &[FIRST]).is_some());
    Ok(())
}

#[test]
fn a_recent_scale_keeps_only_its_shown_tiles() -> TestResult {
    let mut slot = LayerSlot::opaque();
    let old = key(1, 0.5);
    let (shown, margin) = (image(), image());
    prepare(&mut slot, old, (&shown, &margin))?;

    // The next scale is prepared, so the old scale moves to the recent layers.
    prepare(&mut slot, key(1, 1.0), (&image(), &image()))?;
    let retired = slot.take_retired();
    assert!(retired.iter().any(|image| Arc::ptr_eq(image, &margin)));
    assert!(!retired.iter().any(|image| Arc::ptr_eq(image, &shown)));

    assert!(want(&mut slot, old, &[FIRST]).is_none());
    assert_draws_only(&slot, old.grid.scale, &[&shown]);
    Ok(())
}

/// Paints the visible tile, then the margin tile, of `key`.
fn prepare(
    slot: &mut LayerSlot,
    key: LayerKey,
    (shown, margin): (&Arc<RenderImage>, &Arc<RenderImage>),
) -> TestResult {
    let sets: (&[TileIndex], &[TileIndex], &[TileIndex]) =
        (&[FIRST], &[FIRST, SECOND], &[FIRST, SECOND]);
    let job = slot.want(key, sets).ok_or("missing visible job")?;
    assert!(slot.finish(&job.ticket, vec![(FIRST, Some(Arc::clone(shown)))]));
    let job = slot.want(key, sets).ok_or("missing prefetch job")?;
    assert!(slot.finish(&job.ticket, vec![(SECOND, Some(Arc::clone(margin)))]));
    assert!(slot.want(key, sets).is_none());
    Ok(())
}

#[test]
fn a_prepared_fallback_stays_until_the_new_scale_is_prepared() -> TestResult {
    let mut slot = LayerSlot::opaque();
    let (rest_shown, rest_margin) = (image(), image());
    prepare(&mut slot, key(1, 0.5), (&rest_shown, &rest_margin))?;

    // A gesture step paints its view, but the next step comes before its margin.
    let step = key(1, 0.45);
    let sets: (&[TileIndex], &[TileIndex], &[TileIndex]) =
        (&[FIRST], &[FIRST, SECOND], &[FIRST, SECOND]);
    let job = slot.want(step, sets).ok_or("missing step job")?;
    assert!(slot.finish(&job.ticket, vec![(FIRST, Some(image()))]));
    assert!(slot.want(step, sets).is_some(), "the step covers its view");
    let next = key(1, 0.4);
    let job = want(&mut slot, next, &[FIRST]).ok_or("missing next job")?;
    assert_draws_only(&slot, next.grid.scale, &[&rest_shown, &rest_margin]);

    assert!(slot.finish(&job.ticket, vec![(FIRST, Some(image()))]));
    let job = slot.want(next, sets).ok_or("missing margin job")?;
    assert!(
        slot.take_retired().is_empty(),
        "the fallback stays until the margin is ready"
    );
    assert!(slot.finish(&job.ticket, vec![(SECOND, Some(image()))]));
    assert!(
        slot.want(next, (&[FIRST], &[FIRST, SECOND], &[FIRST, SECOND]))
            .is_none()
    );
    let retired = slot.take_retired();
    assert!(retired.iter().any(|image| Arc::ptr_eq(image, &rest_margin)));
    assert!(!retired.iter().any(|image| Arc::ptr_eq(image, &rest_shown)));
    Ok(())
}

#[test]
fn a_zoom_after_an_edit_never_draws_the_old_revision() -> TestResult {
    let mut slot = LayerSlot::opaque();
    let (old_shown, old_margin) = (image(), image());
    prepare(&mut slot, key(1, 0.5), (&old_shown, &old_margin))?;

    // The edit paints the visible tile, but the zoom comes before its margin.
    let edited = key(2, 0.5);
    let edited_shown = image();
    let job = want(&mut slot, edited, &[FIRST]).ok_or("missing edit job")?;
    assert!(slot.finish(&job.ticket, vec![(FIRST, Some(Arc::clone(&edited_shown)))]));
    let _ = slot.want(edited, (&[FIRST], &[FIRST, SECOND], &[FIRST, SECOND]));
    let zoomed = key(2, 0.4);
    let _ = want(&mut slot, zoomed, &[FIRST]);

    assert_draws_only(&slot, zoomed.grid.scale, &[&edited_shown]);
    let retired = slot.take_retired();
    for old in [&old_shown, &old_margin] {
        assert!(retired.iter().any(|image| Arc::ptr_eq(image, old)));
    }
    Ok(())
}

#[test]
fn a_return_that_rounds_reuses_the_recent_scale_and_paints_at_its_scale() -> TestResult {
    let mut slot = LayerSlot::opaque();
    let start = key(1, 0.5);
    let (shown, margin) = (image(), image());
    prepare(&mut slot, start, (&shown, &margin))?;
    prepare(&mut slot, key(1, 0.4), (&image(), &image()))?;

    // A zoom out and back rounds to a scale a few bits away from the start.
    let back = key(1, 0.5_f64.next_up().next_up());
    let sets: (&[TileIndex], &[TileIndex], &[TileIndex]) =
        (&[FIRST], &[FIRST, SECOND], &[FIRST, SECOND]);
    let job = slot.want(back, sets).ok_or("missing margin job")?;
    assert_eq!(*job.tiles, [SECOND], "the shown tile is reused");
    assert_eq!(
        job.key.grid.scale.to_bits(),
        start.grid.scale.to_bits(),
        "the margin paints at the scale of the reused tiles"
    );
    assert_draws_only(&slot, back.grid.scale, &[&shown]);
    Ok(())
}
