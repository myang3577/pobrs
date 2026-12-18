//! Tests of the background art of a tree version.

use std::error::Error;

use pob_core::Game;
use pob_data_gen::assets::ExtraTreeImage;
use serde_json::json;

use crate::camera::Camera;
use crate::geometry::{Point, Size};
use crate::test_support::art;

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn shows_the_class_illustration_that_the_tree_version_lists() -> TestResult {
    let images = json!({"BackgroundStr": "ui/tree/BackgroundStr.png"});
    let mut art = art(Game::Poe1, &json!({}), &images, Size::new(98.0, 50.0))?;
    assert!(art.class_illustration("MARAUDER").is_none());
    art.extra_images.push(ExtraTreeImage {
        x: -2750.0,
        y: 1600.0,
        image: "Art/2DArt/BaseClassIllustrations/Str.png".to_owned(),
    });
    let (sprite, at) = art
        .class_illustration("MARAUDER")
        .ok_or("no illustration")?;
    assert_eq!(
        art.image_path(sprite.image),
        Some("ui/tree/BackgroundStr.png")
    );
    assert_eq!(at, Point::new(-2750.0, 1600.0));
    assert_eq!(
        sprite.tree_size(Game::Poe1, None),
        Size::new(98.0 * 2.66, 50.0 * 2.66)
    );
    assert!(art.class_illustration("WITCH").is_none());
    Ok(())
}

#[test]
fn prefers_the_standalone_background_tile_to_the_sprite() -> TestResult {
    let sprites = json!({"background": {"Background2": ["tree/background-3.png", 98, 98]}});
    let images = json!({"Background2": "ui/Background2.png"});
    let art = art(Game::Poe1, &sprites, &images, Size::new(98.0, 98.0))?;
    let camera = Camera {
        scale: 1.0,
        offset: Point::new(5.0, 6.0),
    };
    let tile = art.background_tile(camera).ok_or("no tile")?;
    assert_eq!(art.image_path(tile.image), Some("ui/Background2.png"));
    assert!((tile.tile.width - 98.0 * 3.325).abs() < 1e-9);
    Ok(())
}

#[test]
fn finds_the_ascendancy_art_in_a_bloodline_sheet_first() -> TestResult {
    let sprites = json!({
        "ascendancy": {"ClassesSlayer": ["tree/ascendancy-3.webp", 498, 498]},
        "trialmasterBloodline": {"ClassesTrialmaster": ["tree/bloodline-3.webp", 498, 498]},
    });
    let art = art(Game::Poe1, &sprites, &json!({}), Size::new(98.0, 98.0))?;
    let sheet = |name: &str| {
        let sprite = art.poe1_ascendancy_art(name)?;
        art.image_path(sprite.image)
    };
    assert_eq!(sheet("Slayer"), Some("tree/ascendancy-3.webp"));
    assert_eq!(sheet("Trial master"), Some("tree/bloodline-3.webp"));
    assert_eq!(sheet("Juggernaut"), None);
    Ok(())
}
