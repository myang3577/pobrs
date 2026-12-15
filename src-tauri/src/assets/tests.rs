//! Unit tests for `pobrs-asset://` asset resolution, protocol handling, and manifest caching.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use pob_core::Game;
use pob_data_gen::assets::{ExtraTreeImage, GameAssetManifest, SpriteRect, TreeVersionArt};
use pob_data_gen::default_tree_version;

use super::{ASSET_CACHE_CONTROL, AssetError, handle_asset_request, resolve_asset_file};
use crate::DesktopState;
use crate::tests::test_bundle_internal;

type TestResult = Result<(), Box<dyn std::error::Error>>;

static FIXTURE_SEQ: AtomicU64 = AtomicU64::new(0);

struct AssetFixture {
    root: PathBuf,
}

impl AssetFixture {
    fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let seq = FIXTURE_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "pobrs_asset_fixture_{label}_{}_{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    fn state(&self) -> DesktopState {
        DesktopState::new(
            self.root.join("builds"),
            self.root.join("app").join("settings.json"),
        )
    }

    fn write_game_data(
        &self,
        game: Game,
        name: &str,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let dir = self.root.join(name);
        std::fs::create_dir_all(&dir)?;
        let bundle = test_bundle_internal(game)?;
        let tree_file = format!("tree-{game}-{}.json", default_tree_version(game));
        let data_file = format!("game-data-{game}.json");
        std::fs::write(dir.join(tree_file), serde_json::to_vec(&bundle.tree)?)?;
        std::fs::write(dir.join(data_file), serde_json::to_vec(&bundle.data)?)?;
        pob_fixtures::write_data_files(game, &dir)?;
        Ok(dir)
    }
}

impl Drop for AssetFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn write_asset(data_dir: &Path, game: Game, rel_path: &str, bytes: &[u8]) -> TestResult {
    let target = data_dir
        .join("assets")
        .join(game.to_string())
        .join(rel_path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(target, bytes)?;
    Ok(())
}

fn sample_manifest(game: Game, commit: &str) -> GameAssetManifest {
    let mut tree_sprites = BTreeMap::new();
    let mut skills = BTreeMap::new();
    skills.insert(
        "Art/2DArt/SkillIcons/passives/life.png".to_owned(),
        SpriteRect {
            sheet: "tree/skills-0.jpg".to_owned(),
            x: 10,
            y: 20,
            w: 64,
            h: 64,
            orig_w: Some(128),
            orig_h: Some(128),
        },
    );
    tree_sprites.insert("normalActive".to_owned(), skills);
    let art = TreeVersionArt {
        sprites: tree_sprites,
        extra_images: vec![ExtraTreeImage {
            x: 100.0,
            y: -250.0,
            image: "Art/2DArt/UIImages/InGame/Marauder.png".to_owned(),
        }],
        images: BTreeMap::new(),
        connection_art: BTreeMap::new(),
    };
    GameAssetManifest {
        game,
        upstream_commit: commit.to_owned(),
        trees: BTreeMap::from([(default_tree_version(game).to_owned(), art)]),
        ui_icons: BTreeMap::from([("life_orb".to_owned(), "ui/life_orb.png".to_owned())]),
        ascendancy_portraits: BTreeMap::from([(
            "juggernaut".to_owned(),
            "portraits/juggernaut.webp".to_owned(),
        )]),
        gem_icons: BTreeMap::new(),
        gem_backgrounds: BTreeMap::new(),
        skill_icons: BTreeMap::new(),
        export_hash: None,
    }
}

#[test]
fn serves_png_jpg_webp_and_json_with_mime_types_and_cache_control() -> TestResult {
    let temp = AssetFixture::new("serve_valid")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    write_asset(&data_dir, Game::Poe1, "ui/icon space.png", b"PNGDATA")?;
    write_asset(&data_dir, Game::Poe1, "tree/sheet.jpg", b"JPGDATA")?;
    write_asset(&data_dir, Game::Poe1, "portraits/hero.webp", b"WEBPDATA")?;
    write_asset(&data_dir, Game::Poe1, "manifest.json", b"{}")?;

    let state = temp.state();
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
    let temp = AssetFixture::new("traversal")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    write_asset(&data_dir, Game::Poe1, "tree/ok.png", b"OK")?;
    let state = temp.state();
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

    let temp = AssetFixture::new("symlink")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let outside = temp.root.join("secret.png");
    std::fs::write(&outside, b"SECRET")?;

    let asset_dir = data_dir.join("assets").join("poe1").join("tree");
    std::fs::create_dir_all(&asset_dir)?;
    symlink(&outside, asset_dir.join("escape.png"))?;

    let err = resolve_asset_file(&data_dir, Game::Poe1, "tree/escape.png");
    assert_eq!(
        err,
        Err(AssetError::Forbidden("asset path escapes asset root"))
    );

    let state = temp.state();
    state.load_game_data(Game::Poe1, &data_dir)?;
    let resp = handle_asset_request(&state, "pobrs-asset://localhost/poe1/tree/escape.png");
    assert_eq!(resp.status, 403);
    Ok(())
}

#[test]
fn returns_404_when_game_is_unloaded_or_asset_is_missing() -> TestResult {
    let temp = AssetFixture::new("not_found")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let state = temp.state();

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
fn manifest_returns_none_when_unloaded_or_absent_caches_and_invalidates_on_reload() -> TestResult {
    let temp = AssetFixture::new("manifest")?;
    let dir_a = temp.write_game_data(Game::Poe1, "dir_a")?;
    let dir_b = temp.write_game_data(Game::Poe1, "dir_b")?;
    let state = temp.state();

    // Unloaded -> None.
    assert_eq!(state.game_asset_manifest(Game::Poe1)?, None);

    // Loaded without manifest.json -> None.
    state.load_game_data(Game::Poe1, &dir_a)?;
    assert_eq!(state.game_asset_manifest(Game::Poe1)?, None);

    // Write manifest in dir_b and load dir_b -> returns Some and caches Arc.
    let manifest_b = sample_manifest(Game::Poe1, "commit-b");
    write_asset(
        &dir_b,
        Game::Poe1,
        "manifest.json",
        &serde_json::to_vec(&manifest_b)?,
    )?;
    state.load_game_data(Game::Poe1, &dir_b)?;

    let first = state
        .game_asset_manifest(Game::Poe1)?
        .ok_or("expected manifest for dir_b")?;
    let second = state
        .game_asset_manifest(Game::Poe1)?
        .ok_or("expected cached manifest for dir_b")?;
    assert_eq!(*first, manifest_b);
    assert!(Arc::ptr_eq(&first, &second), "manifest should be cached");

    // Reloading dir_a (which has a different manifest) invalidates the cache.
    let manifest_a = sample_manifest(Game::Poe1, "commit-a");
    write_asset(
        &dir_a,
        Game::Poe1,
        "manifest.json",
        &serde_json::to_vec(&manifest_a)?,
    )?;
    state.load_game_data(Game::Poe1, &dir_a)?;
    let reloaded = state
        .game_asset_manifest(Game::Poe1)?
        .ok_or("expected manifest for dir_a")?;
    assert_eq!(reloaded.upstream_commit, "commit-a");
    assert!(!Arc::ptr_eq(&first, &reloaded));
    Ok(())
}

#[test]
fn manifest_for_another_game_is_rejected() -> TestResult {
    let temp = AssetFixture::new("misplaced_manifest")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let misplaced = sample_manifest(Game::Poe2, "poe2-commit");
    write_asset(
        &data_dir,
        Game::Poe1,
        "manifest.json",
        &serde_json::to_vec(&misplaced)?,
    )?;
    let state = temp.state();
    state.load_game_data(Game::Poe1, &data_dir)?;

    let err = state
        .game_asset_manifest(Game::Poe1)
        .err()
        .ok_or("expected a game mismatch error")?;
    assert!(err.contains("belongs to poe2, expected poe1"), "{err}");
    Ok(())
}

#[test]
fn bundled_startup_restore_also_tracks_asset_data_dir() -> TestResult {
    let temp = AssetFixture::new("bundled")?;
    let bundled = temp.write_game_data(Game::Poe2, "bundled")?;
    write_asset(&bundled, Game::Poe2, "ui/spirit.png", b"SPIRIT")?;
    let manifest = sample_manifest(Game::Poe2, "bundled-commit");
    write_asset(
        &bundled,
        Game::Poe2,
        "manifest.json",
        &serde_json::to_vec(&manifest)?,
    )?;

    let state = temp.state();
    state.restore_data_dirs(&Ok(bundled));

    let resp = handle_asset_request(&state, "pobrs-asset://localhost/poe2/ui/spirit.png");
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"SPIRIT");
    let loaded_manifest = state
        .game_asset_manifest(Game::Poe2)?
        .ok_or("expected bundled manifest")?;
    assert_eq!(loaded_manifest.upstream_commit, "bundled-commit");
    Ok(())
}
