//! Tests of the art of the jewel radius rings.

use std::error::Error;

use pob_core::Game;
use serde_json::{Map, Value, json};

use super::{RING_SPEED, RING_TURN, SocketRingArt};
use crate::art::{Tint, TreeArt};
use crate::color::Rgba;
use crate::draw::{DrawItem, SpriteDraw};
use crate::geometry::{Point, Size};
use crate::test_support::art;

type TestResult = Result<(), Box<dyn Error>>;

const POE2_RINGS: &str = "art/textures/interface/2d/2dart/uiimages/ingame/";
const POE1_NAMES: [&str; 6] = [
    "EternalEmpire",
    "Kalguuran",
    "Karui",
    "Maraketh",
    "Templar",
    "Vaal",
];
/// Ten seconds after the start. Upstream then turns the rings by 0.7 * 10000 * 0.00003 radians.
const CLOCK: f64 = 10_000.0;
const CENTER: Point = Point::new(400.0, 300.0);
const MILITANT_FAITH: &str = "Militant Faith\nTimeless Jewel";
const VORANA: &str = "Heroic Tragedy\nRemembrancing 3000 songworthy deeds by the line of Vorana";

fn loaded_art(game: Game, sprites: &Value, images: &Value) -> Result<TreeArt, Box<dyn Error>> {
    art(game, sprites, images, Size::new(98.0, 98.0))
}

/// `PoE` 1 art with the shaded rings, `ring.png`, and the conqueror rings.
fn poe1_art() -> Result<TreeArt, Box<dyn Error>> {
    let mut images = Map::new();
    for name in ["ShadedInnerRing", "ShadedOuterRing", "ring"] {
        images.insert(name.to_owned(), json!(format!("ui/{name}.png")));
    }
    for name in POE1_NAMES {
        for index in [1, 2] {
            let key = format!("PassiveSkillScreen{name}JewelCircle{index}");
            images.insert(key.clone(), json!(format!("ui/tree/{key}.png")));
        }
    }
    loaded_art(Game::Poe1, &json!({}), &Value::Object(images))
}

/// `PoE` 2 art with the Abyss and Kalguur `legion` rings.
fn poe2_art() -> Result<TreeArt, Box<dyn Error>> {
    let abyss = format!("{POE2_RINGS}abyss/abysspassiveskillscreenjewelcircle1.dds");
    let first = format!("{POE2_RINGS}passiveskillscreenkalguuranjewelcircle1.dds");
    let second = format!("{POE2_RINGS}passiveskillscreenkalguuranjewelcircle2.dds");
    let legion = json!({
        abyss: ["tree/arrays/legion_1032_1032.png", 1023, 1023],
        first: ["tree/arrays/legion_572_572_0.png", 562, 562],
        second: ["tree/arrays/legion_572_572_1.png", 562, 562],
    });
    loaded_art(Game::Poe2, &json!({ "legion": legion }), &json!({}))
}

/// The image paths and the source widths of conqueror art, or the kind of other art.
fn ring_sources(art: &TreeArt, text: Option<&str>) -> Result<Vec<(String, f64)>, String> {
    match art.socket_ring_art(text) {
        SocketRingArt::Conqueror(first, second) => Ok([first, second]
            .iter()
            .map(|ring| {
                let path = art.image_path(ring.image).unwrap_or_default();
                (path.to_owned(), ring.source.width)
            })
            .collect()),
        SocketRingArt::Nothing => Err("nothing".to_owned()),
        SocketRingArt::Shaded => Err("shaded".to_owned()),
    }
}

/// The image path, the rotation, and the width of each sprite that `items` draw.
fn drawn(art: &TreeArt, items: &[DrawItem]) -> Vec<(String, f64, f64)> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Sprite(sprite) => Some(sprite),
            _ => None,
        })
        .map(|sprite: &SpriteDraw| {
            let path = art.image_path(sprite.image).unwrap_or_default();
            (path.to_owned(), sprite.rotation, sprite.dest.size.width)
        })
        .collect()
}

fn socket_art(art: &TreeArt, text: Option<&str>, radii: (f64, f64), clock: f64) -> Vec<DrawItem> {
    let mut items = Vec::new();
    art.push_socket_ring_art(&mut items, text, CENTER, radii, clock);
    items
}

#[test]
fn picks_the_poe1_conqueror_rings_of_a_timeless_jewel_by_its_title() -> TestResult {
    let art = poe1_art()?;
    let cases = [
        ("Brutal Restraint", "Maraketh"),
        ("Elegant Hubris", "EternalEmpire"),
        ("Glorious Vanity", "Vaal"),
        ("Lethal Pride", "Karui"),
        ("Militant Faith", "Templar"),
        ("Heroic Tragedy", "Kalguuran"),
    ];
    for (title, name) in cases {
        let text = format!("{title}\nRarity: UNIQUE\n{title}\nTimeless Jewel");
        let path = |index: u8| format!("ui/tree/PassiveSkillScreen{name}JewelCircle{index}.png");
        let expected = vec![(path(1), 98.0), (path(2), 98.0)];
        assert_eq!(ring_sources(&art, Some(&text)), Ok(expected));
    }
    Ok(())
}

#[test]
fn keeps_the_shaded_rings_for_other_jewels_and_none_for_a_poe1_abyss_conqueror() -> TestResult {
    let art = poe1_art()?;
    let shaded = Err("shaded".to_owned());
    assert_eq!(
        ring_sources(&art, Some("Cobalt Jewel\nRarity: RARE")),
        shaded
    );
    assert_eq!(ring_sources(&art, None), shaded);
    // The title must start with the jewel name, as upstream `title:match("^Lethal Pride")`.
    assert_eq!(
        ring_sources(&art, Some("Not Lethal Pride\nTimeless Jewel")),
        shaded
    );
    let abyss = "Some Jewel\nSubjugating 50 souls in the thrall of Kurgal";
    assert_eq!(ring_sources(&art, Some(abyss)), Err("nothing".to_owned()));
    Ok(())
}

#[test]
fn draws_no_art_while_a_conqueror_ring_loads_and_shaded_rings_without_it() -> TestResult {
    let mut loading = poe1_art()?;
    let pending = loading
        .named_image("PassiveSkillScreenTemplarJewelCircle2")
        .ok_or("no ring")?;
    loading.set_loaded(pending, Size::default());
    let nothing = Err("nothing".to_owned());
    assert_eq!(ring_sources(&loading, Some(MILITANT_FAITH)), nothing);
    let without_rings = loaded_art(Game::Poe1, &json!({}), &json!({}))?;
    let shaded = Err("shaded".to_owned());
    assert_eq!(ring_sources(&without_rings, Some(MILITANT_FAITH)), shaded);
    Ok(())
}

#[test]
fn picks_the_poe2_legion_rings_by_conqueror_type() -> TestResult {
    let art = poe2_art()?;
    let kalguur = vec![
        ("tree/arrays/legion_572_572_0.png".to_owned(), 562.0),
        ("tree/arrays/legion_572_572_1.png".to_owned(), 562.0),
    ];
    assert_eq!(ring_sources(&art, Some(VORANA)), Ok(kalguur));
    // Abyss has one ring, which draws twice.
    let abyss = "Undying Hate\nGlorifying the defilement of 2000 souls in tribute to Ulaman";
    let ring = ("tree/arrays/legion_1032_1032.png".to_owned(), 1023.0);
    assert_eq!(
        ring_sources(&art, Some(abyss)),
        Ok(vec![ring.clone(), ring])
    );
    let shaded = Err("shaded".to_owned());
    assert_eq!(ring_sources(&art, Some("Grand Spectrum\nRuby")), shaded);
    // `PoE` 2 1.0 has no `legion` art.
    let without_legion = loaded_art(Game::Poe2, &json!({}), &json!({}))?;
    assert_eq!(ring_sources(&without_legion, Some(VORANA)), shaded);
    Ok(())
}

#[test]
fn turns_the_conqueror_rings_both_ways_at_the_outer_radius() -> TestResult {
    let art = poe1_art()?;
    let turned = RING_TURN * CLOCK * RING_SPEED;
    assert!((turned - 0.21).abs() < 1e-9);
    let items = socket_art(&art, Some(MILITANT_FAITH), (0.0, 900.0), CLOCK);
    let path = |index: u8| format!("ui/tree/PassiveSkillScreenTemplarJewelCircle{index}.png");
    let expected = vec![(path(1), -turned, 1800.0), (path(2), turned, 1800.0)];
    assert_eq!(drawn(&art, &items), expected);
    for item in &items {
        let DrawItem::Sprite(sprite) = item else {
            return Err("not a sprite".into());
        };
        assert!((sprite.alpha - 0.7).abs() < f32::EPSILON);
        assert_eq!(sprite.dest.center(), CENTER);
    }
    // Without a clock the rings draw unturned, as upstream with animations off.
    let still = socket_art(&art, Some(MILITANT_FAITH), (0.0, 900.0), 0.0);
    let rotations: Vec<f64> = drawn(&art, &still).iter().map(|draw| draw.1).collect();
    assert_eq!(rotations, [0.0, 0.0]);
    Ok(())
}

#[test]
fn draws_the_poe2_legion_ring_sprites_of_a_kalguur_jewel() -> TestResult {
    let art = poe2_art()?;
    let turned = RING_TURN * CLOCK * RING_SPEED;
    let items = socket_art(&art, Some(VORANA), (0.0, 900.0), CLOCK);
    let expected = vec![
        (
            "tree/arrays/legion_572_572_0.png".to_owned(),
            -turned,
            1800.0,
        ),
        (
            "tree/arrays/legion_572_572_1.png".to_owned(),
            turned,
            1800.0,
        ),
    ];
    assert_eq!(drawn(&art, &items), expected);
    Ok(())
}

#[test]
fn keeps_the_shaded_outer_and_inner_rings_for_other_jewels() -> TestResult {
    let art = poe1_art()?;
    let turned = RING_TURN * CLOCK * RING_SPEED;
    let items = socket_art(&art, Some("Cobalt Jewel"), (450.0, 900.0), CLOCK);
    let expected = vec![
        ("ui/ShadedOuterRing.png".to_owned(), -turned, 1800.0),
        ("ui/ShadedInnerRing.png".to_owned(), -turned, 900.0 * 1.06),
    ];
    assert_eq!(drawn(&art, &items), expected);
    Ok(())
}

#[test]
fn draws_a_preview_ring_as_ring_png_in_the_color_of_the_radius() -> TestResult {
    let art = poe1_art()?;
    let color = Rgba::rgb(0xbb, 0x66, 0x00);
    let mut items = Vec::new();
    assert!(art.push_preview_ring_art(&mut items, CENTER, 480.0, Some(color)));
    let [DrawItem::Sprite(sprite)] = items.as_slice() else {
        return Err("expected one sprite".into());
    };
    assert_eq!(art.image_path(sprite.image), Some("ui/ring.png"));
    assert_eq!(sprite.tint, Some(Tint::Color(color)));
    assert_eq!(sprite.dest.origin, Point::new(-80.0, -180.0));
    assert!((sprite.dest.size.width - 960.0).abs() < 1e-9);
    assert!(!art.push_preview_ring_art(&mut items, CENTER, 480.0, None));
    Ok(())
}

#[test]
fn reports_the_rings_without_art_so_that_they_draw_plain() -> TestResult {
    let mut art = poe1_art()?;
    for name in ["ShadedOuterRing", "ring"] {
        let image = art.named_image(name).ok_or("no image")?;
        art.set_loaded(image, Size::default());
    }
    let mut items = Vec::new();
    let color = Some(Rgba::rgb(0xbb, 0x66, 0x00));
    assert!(!art.push_preview_ring_art(&mut items, CENTER, 480.0, color));
    assert!(!art.push_socket_ring_art(&mut items, None, CENTER, (0.0, 900.0), 0.0));
    assert_eq!(items, []);
    assert!(!art.has_turning_ring(None));
    assert!(poe1_art()?.has_turning_ring(None));
    Ok(())
}
