use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use pob_core::Game;
use pob_data_gen::assets::{ExtraTreeImage, GameAssetManifest, SpriteRect, TreeVersionArt};
use pob_data_gen::default_tree_version;
use pob_fixtures::DesktopFixture;
use pob_fixtures::write_desktop_asset;

use crate::{SessionKind, Sessions};

pub(super) fn sessions(fixture: &DesktopFixture) -> Sessions {
    let app = fixture.root().join("app");
    Sessions::new(&app, crate::assets::AssetStore::default())
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) fn load_poe1_data(sessions: &Sessions, data_dir: PathBuf) -> TestResult {
    sessions.load_game_data(&Ok(data_dir));
    let (_, session) = sessions.open(SessionKind::Windowless, Game::Poe1);
    assert_eq!(session.status()?.session_status.loaded_games, [Game::Poe1]);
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
        atlas_trees: BTreeMap::new(),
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
fn manifest_caches_results_until_the_asset_directory_changes() -> TestResult {
    let temp = DesktopFixture::new("manifest")?;
    let dir_a = temp.write_game_data(Game::Poe1, "dir_a")?;
    let dir_b = temp.write_game_data(Game::Poe1, "dir_b")?;
    let sessions = sessions(&temp);

    // Unloaded -> None.
    assert_eq!(sessions.assets().game_asset_manifest(Game::Poe1)?, None);

    // Loaded without manifest.json -> None.
    load_poe1_data(&sessions, dir_a.clone())?;
    assert_eq!(sessions.assets().game_asset_manifest(Game::Poe1)?, None);

    let manifest_b = sample_manifest(Game::Poe1, "commit-b");
    write_desktop_asset(
        &dir_b,
        Game::Poe1,
        "manifest.json",
        &serde_json::to_vec(&manifest_b)?,
    )?;
    sessions.load_game_data(&Ok(dir_b.clone()));
    assert_eq!(sessions.assets().game_asset_manifest(Game::Poe1)?, None);
    sessions.assets().set_data_dir(Game::Poe1, &dir_b);

    let first = sessions
        .assets()
        .game_asset_manifest(Game::Poe1)?
        .ok_or("expected manifest for dir_b")?;
    let second = sessions
        .assets()
        .game_asset_manifest(Game::Poe1)?
        .ok_or("expected cached manifest for dir_b")?;
    assert_eq!(*first, manifest_b);
    assert!(Arc::ptr_eq(&first, &second), "manifest should be cached");

    // Changing back to dir_a invalidates the cache.
    let manifest_a = sample_manifest(Game::Poe1, "commit-a");
    write_desktop_asset(
        &dir_a,
        Game::Poe1,
        "manifest.json",
        &serde_json::to_vec(&manifest_a)?,
    )?;
    sessions.assets().set_data_dir(Game::Poe1, &dir_a);
    let reloaded = sessions
        .assets()
        .game_asset_manifest(Game::Poe1)?
        .ok_or("expected manifest for dir_a")?;
    assert_eq!(reloaded.upstream_commit, "commit-a");
    assert!(!Arc::ptr_eq(&first, &reloaded));
    Ok(())
}

#[test]
fn manifest_for_another_game_is_rejected() -> TestResult {
    let temp = DesktopFixture::new("misplaced_manifest")?;
    let data_dir = temp.write_game_data(Game::Poe1, "data")?;
    let misplaced = sample_manifest(Game::Poe2, "poe2-commit");
    write_desktop_asset(
        &data_dir,
        Game::Poe1,
        "manifest.json",
        &serde_json::to_vec(&misplaced)?,
    )?;
    let sessions = sessions(&temp);
    load_poe1_data(&sessions, data_dir)?;

    let err = sessions
        .assets()
        .game_asset_manifest(Game::Poe1)
        .err()
        .ok_or("expected a game mismatch error")?;
    assert!(
        err.to_string().contains("belongs to poe2, expected poe1"),
        "{err}"
    );
    Ok(())
}

#[test]
fn loading_bundled_data_tracks_its_asset_dir() -> TestResult {
    let temp = DesktopFixture::new("bundled")?;
    let bundled = temp.write_game_data(Game::Poe2, "bundled")?;
    let manifest = sample_manifest(Game::Poe2, "bundled-commit");
    write_desktop_asset(
        &bundled,
        Game::Poe2,
        "manifest.json",
        &serde_json::to_vec(&manifest)?,
    )?;

    let sessions = sessions(&temp);
    sessions.load_game_data(&Ok(bundled));

    let loaded_manifest = sessions
        .assets()
        .game_asset_manifest(Game::Poe2)?
        .ok_or("expected bundled manifest")?;
    assert_eq!(loaded_manifest.upstream_commit, "bundled-commit");
    Ok(())
}

#[test]
fn decodes_exported_sprite_sheet_to_rgba_pixels() -> TestResult {
    let temp = DesktopFixture::new("sprite")?;
    let data = temp.write_game_data(Game::Poe1, "data")?;
    let path = data.join("assets/poe1/tree/sheet.png");
    std::fs::create_dir_all(path.parent().ok_or("sheet directory")?)?;
    let pixels = [0, 10, 100, 255, 12, 34, 56, 78];
    image::save_buffer(&path, &pixels, 2, 1, image::ColorType::Rgba8)?;

    let sessions = sessions(&temp);
    sessions.load_game_data(&Ok(data));
    let (_, session) = sessions.open(SessionKind::Windowless, Game::Poe1);
    assert!(
        session
            .status()?
            .session_status
            .loaded_games
            .contains(&Game::Poe1)
    );
    let sheet = sessions
        .assets()
        .decode_sprite_sheet(Game::Poe1, "tree/sheet.png")?;
    assert_eq!((sheet.width, sheet.height), (2, 1));
    assert_eq!(sheet.pixels, pixels);

    std::fs::write(&path, b"invalid image")?;
    assert!(matches!(
        sessions
            .assets()
            .decode_sprite_sheet(Game::Poe1, "tree/sheet.png"),
        Err(super::AssetError::SpriteDecode { .. })
    ));
    Ok(())
}

#[test]
fn resolves_atlas_tree_art_and_sheet_from_manifest() -> TestResult {
    let temp = DesktopFixture::new("atlas_art")?;
    let data = temp.write_game_data(Game::Poe1, "data")?;
    let mut manifest = sample_manifest(Game::Poe1, "atlas-commit");
    manifest.atlas_trees.insert(
        "3_30".to_owned(),
        TreeVersionArt {
            sprites: BTreeMap::from([(
                "wormholeActive".to_owned(),
                BTreeMap::from([(
                    "Wormhole".to_owned(),
                    SpriteRect {
                        sheet: "atlas/3_30/atlas-skills-3.webp".to_owned(),
                        x: 4,
                        y: 8,
                        w: 32,
                        h: 32,
                        orig_w: None,
                        orig_h: None,
                    },
                )]),
            )]),
            extra_images: Vec::new(),
            images: BTreeMap::new(),
            connection_art: BTreeMap::new(),
        },
    );
    write_desktop_asset(
        &data,
        Game::Poe1,
        "manifest.json",
        &serde_json::to_vec(&manifest)?,
    )?;
    write_desktop_asset(
        &data,
        Game::Poe1,
        "atlas/3_30/atlas-skills-3.webp",
        b"WEBPDATA",
    )?;

    let sessions = sessions(&temp);
    load_poe1_data(&sessions, data)?;

    let art = sessions
        .assets()
        .atlas_tree_art(Game::Poe1, "3.30")?
        .ok_or("expected atlas 3_30 art")?;
    assert!(art.sprites.contains_key("wormholeActive"));
    assert_eq!(sessions.assets().atlas_tree_art(Game::Poe1, "3_29")?, None);

    let (rect, sheet_path) = sessions
        .assets()
        .resolve_atlas_sprite(Game::Poe1, "3_30_ruthless", "wormholeActive", "Wormhole")?
        .ok_or("expected wormhole sprite")?;
    assert_eq!((rect.x, rect.y, rect.w, rect.h), (4, 8, 32, 32));
    assert_eq!(std::fs::read(sheet_path)?, b"WEBPDATA");
    Ok(())
}

#[test]
fn resolves_poe2_atlas_art_from_the_committed_manifest() -> TestResult {
    let assets = crate::assets::AssetStore::default();
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    assets.set_data_dir(Game::Poe2, &data);
    let art = assets
        .atlas_tree_art(Game::Poe2, "1.0")?
        .ok_or("expected PoE 2 atlas 1_0 art")?;
    assert!(art.sprites.contains_key("masterKeystones"));
    let (rect, sheet) = assets
        .resolve_atlas_sprite(Game::Poe2, "1_0", "startNode", "25703")?
        .ok_or("expected the main start node sprite")?;
    assert!(rect.w > 0 && sheet.is_file());
    Ok(())
}
