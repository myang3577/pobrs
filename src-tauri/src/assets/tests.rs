//! Unit tests for `pobrs-asset://` asset resolution, protocol handling, and manifest caching.

use pob_core::Game;
use pob_fixtures::write_desktop_asset;

use super::{ASSET_CACHE_CONTROL, AssetError, handle_asset_request};
use crate::tests::{DesktopFixture, workbench};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn serves_png_jpg_webp_and_json_with_mime_types_and_cache_control() -> TestResult {
    let temp = DesktopFixture::new("serve_valid")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    write_desktop_asset(&data_dir, Game::Poe1, "ui/icon space.png", b"PNGDATA")?;
    write_desktop_asset(&data_dir, Game::Poe1, "tree/sheet.jpg", b"JPGDATA")?;
    write_desktop_asset(&data_dir, Game::Poe1, "portraits/hero.webp", b"WEBPDATA")?;
    write_desktop_asset(&data_dir, Game::Poe1, "manifest.json", b"{}")?;

    let state = workbench(&temp);
    state.load_game_data(Game::Poe1, &data_dir)?;

    let cases = [
        (
            "pobrs-asset://localhost/poe1/ui/icon%20space.png",
            "image/png",
            b"PNGDATA".as_slice(),
        ),
        (
            "http://pobrs-asset.localhost/poe1/tree/sheet.jpg?v=1",
            "image/jpeg",
            b"JPGDATA".as_slice(),
        ),
        (
            "pobrs-asset://localhost/poe1/portraits/hero.webp",
            "image/webp",
            b"WEBPDATA".as_slice(),
        ),
        (
            "http://pobrs-asset.localhost/poe1/manifest.json",
            "application/json",
            b"{}".as_slice(),
        ),
    ];

    for (uri, expected_mime, expected_body) in cases {
        let resp = handle_asset_request(&state, uri);
        assert_eq!(resp.status, 200, "uri={uri}");
        assert_eq!(resp.content_type, expected_mime, "uri={uri}");
        assert_eq!(resp.cache_control, Some(ASSET_CACHE_CONTROL), "uri={uri}");
        assert_eq!(resp.body, expected_body, "uri={uri}");
    }
    Ok(())
}

#[test]
fn rejects_path_traversal_backslashes_and_invalid_uris() -> TestResult {
    let temp = DesktopFixture::new("traversal")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    write_desktop_asset(&data_dir, Game::Poe1, "tree/ok.png", b"OK")?;
    let state = workbench(&temp);
    state.load_game_data(Game::Poe1, &data_dir)?;

    for uri in [
        "pobrs-asset://localhost/poe1/../secret.png",
        "pobrs-asset://localhost/poe1/%2e%2e/secret.png",
        "pobrs-asset://localhost/poe1/tree/../../secret.png",
        "pobrs-asset://localhost/poe1/tree\\ok.png",
        "pobrs-asset://localhost/poe1/tree%5cok.png",
        "pobrs-asset://localhost/poe1/./tree/ok.png",
        "pobrs-asset://localhost/poe1/C:/Windows/win.png",
    ] {
        let resp = handle_asset_request(&state, uri);
        assert_eq!(resp.status, 403, "expected 403 for {uri}");
        assert_eq!(resp.cache_control, None);
    }

    for uri in [
        "pobrs-asset://localhost/poe3/tree/ok.png",
        "pobrs-asset://localhost/poe1/",
        "pobrs-asset://localhost/poe1//tree/ok.png",
        "pobrs-asset://localhost/poe1/tree/ok.txt",
        "pobrs-asset://localhost/poe1/tree/bad%ZZ.png",
        "pobrs-asset://localhost/poe1/tree/null%00.png",
        "pobrs-asset://evil.example/poe1/tree/ok.png",
        "http://example.com/poe1/tree/ok.png",
    ] {
        let resp = handle_asset_request(&state, uri);
        assert_eq!(resp.status, 400, "expected 400 for {uri}");
        assert_eq!(resp.cache_control, None);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn blocks_symlink_pointing_outside_asset_root() -> TestResult {
    use std::os::unix::fs::symlink;

    let temp = DesktopFixture::new("symlink")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let outside = temp.root().join("secret.png");
    std::fs::write(&outside, b"SECRET")?;

    let asset_dir = data_dir.join("assets").join("poe1").join("tree");
    std::fs::create_dir_all(&asset_dir)?;
    symlink(&outside, asset_dir.join("escape.png"))?;

    let state = workbench(&temp);
    state.load_game_data(Game::Poe1, &data_dir)?;
    let err = state.resolve_asset(Game::Poe1, "tree/escape.png");
    assert_eq!(
        err,
        Err(AssetError::PathOutsideRoot("asset path escapes asset root"))
    );

    let resp = handle_asset_request(&state, "pobrs-asset://localhost/poe1/tree/escape.png");
    assert_eq!(resp.status, 403);
    Ok(())
}

#[test]
fn returns_404_when_game_is_unloaded_or_asset_is_missing() -> TestResult {
    let temp = DesktopFixture::new("not_found")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let state = workbench(&temp);

    // Game data not loaded yet.
    let unloaded = handle_asset_request(&state, "pobrs-asset://localhost/poe1/tree/missing.png");
    assert_eq!(unloaded.status, 404);

    // Game data loaded, but file does not exist.
    state.load_game_data(Game::Poe1, &data_dir)?;
    let missing = handle_asset_request(&state, "pobrs-asset://localhost/poe1/tree/missing.png");
    assert_eq!(missing.status, 404);

    // Other game still unloaded.
    let other_game = handle_asset_request(&state, "pobrs-asset://localhost/poe2/tree/missing.png");
    assert_eq!(other_game.status, 404);
    Ok(())
}

#[test]
fn bundled_startup_restore_also_tracks_asset_data_dir() -> TestResult {
    let temp = DesktopFixture::new("bundled")?;
    let bundled = temp.write_game_data(Game::Poe2, "bundled")?;
    write_desktop_asset(&bundled, Game::Poe2, "ui/spirit.png", b"SPIRIT")?;

    let state = workbench(&temp);
    state.restore_data_dirs(&Ok(bundled));

    let resp = handle_asset_request(&state, "pobrs-asset://localhost/poe2/ui/spirit.png");
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"SPIRIT");
    Ok(())
}
