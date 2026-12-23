//! Tests of the painter of draw items.

use std::f64::consts::FRAC_PI_2;

use pob_session::assets::RgbaImage;
use pob_tree_model::art::{ImageId, PixelRect, Tint};
use pob_tree_model::color::Rgba;
use pob_tree_model::draw::{DrawItem, OrbitConnector, SpriteDraw, StraightConnector};
use pob_tree_model::geometry::{Point, Rect, Size};
use tiny_skia::{Pixmap, Transform};

use super::{ArtPixmaps, paint};
use crate::tabs::tree::test_support::one_image_art;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Art with one opaque red image of `side` pixels.
fn red_art(side: u32) -> Result<(ArtPixmaps, ImageId), Box<dyn std::error::Error>> {
    let art = one_image_art()?;
    let id = art.images().next().map(|(id, _)| id).ok_or("no image")?;
    let pixmaps = ArtPixmaps::new(1, move |_| {
        Some(RgbaImage {
            width: side,
            height: side,
            pixels: [255, 0, 0, 255].repeat((side * side) as usize),
        })
    });
    Ok((pixmaps, id))
}

fn whole(side: f64) -> PixelRect {
    PixelRect {
        x: 0.0,
        y: 0.0,
        width: side,
        height: side,
    }
}

fn painted(art: &ArtPixmaps, item: &DrawItem) -> Result<Pixmap, &'static str> {
    let mut pixmap = Pixmap::new(100, 100).ok_or("no pixmap")?;
    paint(&mut pixmap.as_mut(), art, Transform::identity(), [item]);
    Ok(pixmap)
}

fn rgba(pixmap: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    pixmap.pixel(x, y).map_or([0; 4], |pixel| {
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    })
}

#[test]
fn draws_a_sprite_into_its_rectangle() -> TestResult {
    let (art, id) = red_art(8)?;
    let dest = Rect::centered(Point::new(50.0, 50.0), Size::new(20.0, 20.0));
    let pixmap = painted(
        &art,
        &DrawItem::Sprite(SpriteDraw::new(id, whole(8.0), dest)),
    )?;
    assert_eq!(rgba(&pixmap, 50, 50), [255, 0, 0, 255]);
    assert_eq!(rgba(&pixmap, 41, 41), [255, 0, 0, 255]);
    assert_eq!(rgba(&pixmap, 38, 50), [0, 0, 0, 0]);
    Ok(())
}

#[test]
fn clips_a_round_icon_and_applies_tint_and_alpha() -> TestResult {
    let (art, id) = red_art(8)?;
    let dest = Rect::centered(Point::new(50.0, 50.0), Size::new(40.0, 40.0));
    let sprite = SpriteDraw {
        clip_circle: true,
        tint: Some(Tint::InactiveGray),
        alpha: 0.5,
        ..SpriteDraw::new(id, whole(8.0), dest)
    };
    let pixmap = painted(&art, &DrawItem::Sprite(sprite))?;
    // The corner of the rectangle is outside the circle.
    assert_eq!(rgba(&pixmap, 32, 32), [0, 0, 0, 0]);
    // `^xBFBFBF` keeps 191/255 of red; half alpha premultiplies it again.
    let [red, green, blue, alpha] = rgba(&pixmap, 50, 50);
    assert!((94..=97).contains(&red), "red {red}");
    assert_eq!((green, blue), (0, 0));
    assert!((126..=129).contains(&alpha), "alpha {alpha}");
    Ok(())
}

#[test]
fn turns_a_sprite_about_its_center() -> TestResult {
    let (art, id) = red_art(8)?;
    let dest = Rect::centered(Point::new(50.0, 50.0), Size::new(60.0, 10.0));
    let sprite = SpriteDraw {
        rotation: FRAC_PI_2,
        ..SpriteDraw::new(id, whole(8.0), dest)
    };
    let pixmap = painted(&art, &DrawItem::Sprite(sprite))?;
    assert_eq!(rgba(&pixmap, 50, 25), [255, 0, 0, 255]);
    assert_eq!(rgba(&pixmap, 25, 50), [0, 0, 0, 0]);
    Ok(())
}

#[test]
fn shows_orbit_art_only_inside_its_wedge() -> TestResult {
    let (art, id) = red_art(16)?;
    // A quarter ring from 3 o'clock to 6 o'clock, with the art turned to cover it.
    let connector = OrbitConnector {
        image: id,
        source: whole(16.0),
        center: Point::new(10.0, 10.0),
        outer_radius: 80.0,
        inner_radius: 60.0,
        rotation: std::f64::consts::PI,
        start_angle: 0.0,
        end_angle: FRAC_PI_2,
        tint: None,
    };
    let pixmap = painted(&art, &DrawItem::OrbitConnector(connector))?;
    // On the ring at 45 degrees.
    assert_eq!(rgba(&pixmap, 59, 59), [255, 0, 0, 255]);
    // Inside the inner radius, and outside the outer radius.
    assert_eq!(rgba(&pixmap, 40, 40), [0, 0, 0, 0]);
    assert_eq!(rgba(&pixmap, 75, 75), [0, 0, 0, 0]);
    Ok(())
}

#[test]
fn tiles_a_straight_connector_along_its_edge() -> TestResult {
    let (art, id) = red_art(4)?;
    let connector = StraightConnector {
        image: id,
        source: whole(4.0),
        from: Point::new(10.0, 50.0),
        to: Point::new(90.0, 50.0),
        tile_length: 7.0,
        thickness: 6.0,
        tint: Some(Tint::Color(Rgba::rgb(0, 255, 0))),
    };
    let pixmap = painted(&art, &DrawItem::StraightConnector(connector))?;
    // The red art multiplied by green is black.
    assert_eq!(rgba(&pixmap, 20, 50), [0, 0, 0, 255]);
    assert_eq!(rgba(&pixmap, 85, 50), [0, 0, 0, 255]);
    assert_eq!(rgba(&pixmap, 50, 56), [0, 0, 0, 0]);
    assert_eq!(rgba(&pixmap, 95, 50), [0, 0, 0, 0]);
    Ok(())
}

#[test]
fn recolors_art_of_any_hue_and_keeps_it_apart_from_a_multiplied_copy() -> TestResult {
    let (art, id) = red_art(8)?;
    let dest = Rect::centered(Point::new(50.0, 50.0), Size::new(40.0, 40.0));
    let blue = Rgba::rgb(0, 0, 200);
    let drawn = |tint: Tint| -> Result<[u8; 4], &'static str> {
        let sprite = SpriteDraw {
            tint: Some(tint),
            ..SpriteDraw::new(id, whole(8.0), dest)
        };
        Ok(rgba(&painted(&art, &DrawItem::Sprite(sprite))?, 50, 50))
    };
    assert_eq!(drawn(Tint::Color(blue))?, [0, 0, 0, 255]);
    assert_eq!(drawn(Tint::Recolor(blue))?, [0, 0, 200, 255]);
    Ok(())
}
