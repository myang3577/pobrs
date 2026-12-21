//! Offscreen Metal check that the first frame of a zoom-out shows no background at the edges.

use std::borrow::Cow;

use gpui::{
    Bounds, ContentMask, Corners, PlatformHeadlessRenderer, PolychromeSprite, Quad,
    RenderImageParams, ScaledPixels, Scene, ScrollDelta, ScrollEvent, point, px, rgb, size,
};
use pob_core::Game;
use pob_tree_model::geometry::Point;

use super::super::layer::TileDraw;
use super::{DEVICE, ProbeResult, START, VIEW, real_tree, workload};
use crate::tabs::tree::canvas::snapped;
use crate::tabs::tree::interaction::zoom::scroll_zoom_factor;

/// No tree art is pure magenta, so a magenta pixel is a pixel that no tile covers.
const BACKGROUND: [u8; 3] = [0xff, 0x00, 0xff];

#[expect(clippy::cast_possible_truncation, reason = "probe view pixels fit i32")]
fn device_size() -> gpui::Size<gpui::DevicePixels> {
    let scaled = |v: f64| (v * f64::from(DEVICE)).round() as i32;
    size(scaled(VIEW.width).into(), scaled(VIEW.height).into())
}

fn scene_for(renderer: &dyn PlatformHeadlessRenderer, tiles: &[TileDraw]) -> ProbeResult<Scene> {
    let device = device_size();
    let bounds = Bounds::new(
        point(0.0.into(), 0.0.into()),
        size(
            ScaledPixels::from(device.width),
            ScaledPixels::from(device.height),
        ),
    );
    let mask = ContentMask { bounds };
    let mut scene = Scene::default();
    scene.insert_primitive(Quad {
        bounds,
        content_mask: mask,
        background: rgb(u32::from_be_bytes([
            0,
            BACKGROUND[0],
            BACKGROUND[1],
            BACKGROUND[2],
        ]))
        .into(),
        ..Quad::default()
    });
    let atlas = renderer.sprite_atlas();
    for draw in tiles {
        let key = RenderImageParams {
            image_id: draw.image.id,
            frame_index: 0,
        };
        let tile = atlas
            .get_or_insert_with(key.into(), &mut || {
                Ok(draw
                    .image
                    .as_bytes(0)
                    .map(|bytes| (draw.image.size(0), Cow::Borrowed(bytes))))
            })?
            .ok_or("tile upload produced no atlas entry")?;
        scene.insert_primitive(PolychromeSprite {
            order: 0,
            pad: 0,
            tile,
            grayscale: false.into(),
            opacity: 1.0,
            bounds: tile_bounds(draw),
            content_mask: mask,
            corner_radii: Corners::default(),
        });
    }
    scene.finish();
    Ok(scene)
}

/// The device pixel bounds of a tile, rounded as the canvas rounds them.
#[expect(clippy::cast_possible_truncation, reason = "probe view pixels fit f32")]
fn tile_bounds(draw: &TileDraw) -> Bounds<ScaledPixels> {
    let snapped = |v: f64| ((v as f32) * DEVICE).round();
    let left = snapped(draw.origin.x);
    let top = snapped(draw.origin.y);
    let right = snapped(draw.origin.x + draw.size.width);
    let bottom = snapped(draw.origin.y + draw.size.height);
    Bounds::new(
        point(left.into(), top.into()),
        size((right - left).into(), (bottom - top).into()),
    )
}

fn wheel_lines(lines: f32) -> ProbeResult<f64> {
    let event = ScrollEvent {
        position: point(px(0.0), px(0.0)),
        delta: ScrollDelta::Lines(point(0.0, -lines)),
        ..ScrollEvent::default()
    };
    let factor = scroll_zoom_factor(&event).ok_or("no wheel zoom")?;
    assert!(factor < 1.0, "a wheel move down zooms out");
    Ok(factor)
}

#[test]
#[ignore = "requires offscreen Metal and committed tree art"]
#[expect(clippy::print_stderr, reason = "the probe reports its measurements")]
fn offscreen_real_tree_zoom_probe() -> ProbeResult<()> {
    let mut renderer = gpui_platform::current_headless_renderer()?.ok_or("Metal unavailable")?;
    // One notch of a line wheel, and the largest step of one wheel event.
    let factors = [wheel_lines(1.0)?, wheel_lines(100.0)?];
    let corners = [
        Point::default(),
        Point::new(VIEW.width, 0.0),
        Point::new(0.0, VIEW.height),
        Point::new(VIEW.width, VIEW.height),
    ];
    for game in [Game::Poe1, Game::Poe2] {
        let parts = real_tree(game)?;
        for factor in factors {
            for anchor in corners {
                let mut slot = workload::prime(&parts);
                let camera = snapped(START.zoom_at(factor, anchor), DEVICE);
                let (exact, batch) = workload::request(&mut slot, camera);
                assert!(!exact && batch.is_some(), "the new scale needs new tiles");
                let scene = scene_for(renderer.as_ref(), &slot.draws(camera, VIEW))?;
                let image = renderer.render_scene_to_image(&scene, device_size())?;
                let (w, h) = image.dimensions();
                let edges = (0..w)
                    .flat_map(|x| [(x, 0), (x, h - 1)])
                    .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
                let uncovered = edges
                    .filter(|&(x, y)| image.get_pixel(x, y).0[..3] == BACKGROUND)
                    .count();
                eprintln!(
                    "{game:?} zoom {factor:.3} about {anchor:?}: {uncovered} uncovered edge pixels"
                );
                assert_eq!(uncovered, 0, "{game:?} zoom {factor:.3} about {anchor:?}");
            }
        }
    }
    Ok(())
}
