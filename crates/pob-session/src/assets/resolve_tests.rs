//! Path checks of `AssetStore::resolve_asset`.

use pob_core::Game;
use pob_fixtures::{DesktopFixture, write_desktop_asset};

use super::AssetError;
use super::tests::{load_poe1_data, sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn resolves_png_jpg_and_webp_files_of_the_loaded_game() -> TestResult {
    let temp = DesktopFixture::new("resolve_valid")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let files: [(&str, &[u8]); 3] = [
        ("ui/icon space.png", b"PNGDATA"),
        ("tree/sheet.jpg", b"JPGDATA"),
        ("portraits/hero.webp", b"WEBPDATA"),
    ];
    for (path, bytes) in files {
        write_desktop_asset(&data_dir, Game::Poe1, path, bytes)?;
    }
    let sessions = sessions(&temp);
    load_poe1_data(&sessions, data_dir)?;

    for (path, bytes) in files {
        let resolved = sessions.assets().resolve_asset(Game::Poe1, path)?;
        assert_eq!(std::fs::read(resolved)?, bytes, "{path}");
    }
    Ok(())
}

#[test]
fn rejects_traversal_backslashes_and_drive_prefixes() -> TestResult {
    let temp = DesktopFixture::new("resolve_traversal")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    write_desktop_asset(&data_dir, Game::Poe1, "tree/ok.png", b"OK")?;
    let sessions = sessions(&temp);
    load_poe1_data(&sessions, data_dir)?;

    for path in [
        "../secret.png",
        "tree/../../secret.png",
        "./tree/ok.png",
        "tree\\ok.png",
        "C:/Windows/win.png",
    ] {
        assert_eq!(
            sessions.assets().resolve_asset(Game::Poe1, path),
            Err(AssetError::PathOutsideRoot("path traversal is not allowed")),
            "{path}"
        );
    }
    Ok(())
}

#[test]
fn rejects_malformed_paths_and_other_file_types() -> TestResult {
    let temp = DesktopFixture::new("resolve_invalid")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    write_desktop_asset(&data_dir, Game::Poe1, "tree/ok.png", b"OK")?;
    write_desktop_asset(&data_dir, Game::Poe1, "tree/ok.txt", b"OK")?;
    write_desktop_asset(&data_dir, Game::Poe1, "manifest.json", b"{}")?;
    let sessions = sessions(&temp);
    load_poe1_data(&sessions, data_dir)?;

    for path in [
        "",
        "/tree/ok.png",
        "tree/",
        "tree//ok.png",
        "tree/null\0.png",
    ] {
        assert_eq!(
            sessions.assets().resolve_asset(Game::Poe1, path),
            Err(AssetError::InvalidPath("invalid asset path")),
            "{path:?}"
        );
    }
    for path in ["tree/ok.txt", "manifest.json"] {
        assert_eq!(
            sessions.assets().resolve_asset(Game::Poe1, path),
            Err(AssetError::InvalidPath("unsupported asset extension")),
            "{path}"
        );
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn rejects_a_symlink_that_leaves_the_asset_root() -> TestResult {
    use std::os::unix::fs::symlink;

    let temp = DesktopFixture::new("resolve_symlink")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let outside = temp.root().join("secret.png");
    std::fs::write(&outside, b"SECRET")?;
    let asset_dir = data_dir.join("assets").join("poe1").join("tree");
    std::fs::create_dir_all(&asset_dir)?;
    symlink(&outside, asset_dir.join("escape.png"))?;
    let sessions = sessions(&temp);
    load_poe1_data(&sessions, data_dir)?;

    assert_eq!(
        sessions
            .assets()
            .resolve_asset(Game::Poe1, "tree/escape.png"),
        Err(AssetError::PathOutsideRoot("asset path escapes asset root"))
    );
    Ok(())
}

#[test]
fn an_unloaded_game_or_a_missing_file_is_not_found() -> TestResult {
    let temp = DesktopFixture::new("resolve_not_found")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let sessions = sessions(&temp);
    let missing = |game| sessions.assets().resolve_asset(game, "tree/missing.png");

    assert_eq!(missing(Game::Poe1), Err(AssetError::NotFound));
    load_poe1_data(&sessions, data_dir)?;
    assert_eq!(missing(Game::Poe1), Err(AssetError::NotFound));
    assert_eq!(missing(Game::Poe2), Err(AssetError::NotFound));
    Ok(())
}
