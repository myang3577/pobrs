//! Tests for the pictures of rows, with a tree that has the art of one passive.

use std::io::Cursor;
use std::sync::Arc;

use image::{ImageFormat, Rgba, RgbaImage};
use pob_core::Game;
use pob_data_gen::default_tree_version;
use pob_fixtures::{DesktopFixture, write_desktop_asset};
use pob_session::assets::AssetStore;
use pob_session::database::EntryArt;
use pob_session::{SessionKind, Sessions};
use serde_json::json;

use super::row_icon::{CutIcons, IconReader, RowIcon};
use crate::tabs::tree::raster::art_cache::TreeArtCache;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SHEET: &str = "tree/skills.png";

/// Two readers, such as those of two windows, get the same image.
#[test]
fn the_icon_of_a_passive_is_cut_once() -> TestResult {
    let fixture = DesktopFixture::new("row_icon")?;
    let game = Game::Poe1;
    let data = fixture.write_game_data(game, "data")?;
    let rect = json!({"sheet": SHEET, "x": 0, "y": 0, "w": 8, "h": 8});
    let manifest = json!({
        "game": game, "upstream_commit": "test",
        "trees": {default_tree_version(game): {
            "sprites": {"notableActive": {"brute": rect}}
        }},
        "ui_icons": {"Beast": "ui/beast.png"}, "ascendancy_portraits": {}
    });
    write_desktop_asset(
        &data,
        game,
        "manifest.json",
        manifest.to_string().as_bytes(),
    )?;
    let mut sheet = Cursor::new(Vec::new());
    RgbaImage::from_pixel(8, 8, Rgba([200, 20, 20, 255])).write_to(&mut sheet, ImageFormat::Png)?;
    write_desktop_asset(&data, game, SHEET, sheet.get_ref())?;
    let sessions = Sessions::new(fixture.root(), AssetStore::default());
    sessions.load_game_data(&Ok(data));
    let session = sessions.open(SessionKind::Window, game).1;

    let cut = CutIcons::default();
    let icon =
        |art: &EntryArt| IconReader::new(&session, game, &TreeArtCache::default(), &cut).icon(art);
    let brute = EntryArt::TreeIcon("brute".to_owned());
    let (RowIcon::Tree(first), RowIcon::Tree(second)) = (icon(&brute), icon(&brute)) else {
        return Err("the passive has an icon".into());
    };
    assert!(Arc::ptr_eq(&first, &second));

    let beast = icon(&EntryArt::Kind("Beast".to_owned()));
    assert!(matches!(&beast, RowIcon::Kind(path) if path == "poe1/ui/beast.png"));
    assert!(!beast.is_of_entry());
    let unknown = icon(&EntryArt::TreeIcon("unknown".to_owned()));
    assert!(matches!(unknown, RowIcon::None));
    Ok(())
}
