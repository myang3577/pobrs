//! The committed game data has item art for each entry that shows an icon.

use std::fs;
use std::path::{Path, PathBuf};

use pob_data_gen::game_data::CatalystDef;
use pob_data_gen::item_art::ItemArtManifest;
use serde::Deserialize;
use serde::de::DeserializeOwned;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// The tables of `T` in the committed game data of `game`.
fn game_data<T: DeserializeOwned>(game: &str) -> Result<T, Box<dyn std::error::Error>> {
    let path = data_dir().join(format!("game-data-{game}.json"));
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

/// Checks that each base item of `base_ids` has an art file, and that there is at least one.
fn check_art<'a>(game: &str, base_ids: impl IntoIterator<Item = &'a str>) -> TestResult {
    let assets = data_dir().join("assets").join(game);
    let manifest = ItemArtManifest::from_path(&assets.join("items/manifest.json"))?;
    let mut count = 0;
    for id in base_ids {
        let path = manifest.bases.get(id);
        let path = path.ok_or_else(|| format!("{game} {id} has no art"))?;
        assert!(assets.join(path).is_file(), "{path}");
        count += 1;
    }
    assert_ne!(count, 0, "{game}");
    Ok(())
}

#[test]
fn every_committed_rune_has_art() -> TestResult {
    #[derive(Deserialize)]
    struct Runes {
        runes: Vec<Rune>,
    }
    #[derive(Deserialize)]
    struct Rune {
        base_id: String,
    }
    let data: Runes = game_data("poe2")?;
    check_art("poe2", data.runes.iter().map(|rune| rune.base_id.as_str()))
}

#[test]
fn every_committed_gem_has_art() -> TestResult {
    #[derive(Deserialize)]
    struct Gems {
        gems: Vec<Gem>,
    }
    #[derive(Deserialize)]
    struct Gem {
        game_id: String,
    }
    for game in ["poe1", "poe2"] {
        let data: Gems = game_data(game)?;
        check_art(game, data.gems.iter().map(|gem| gem.game_id.as_str()))?;
    }
    Ok(())
}

#[test]
fn every_committed_catalyst_has_art() -> TestResult {
    #[derive(Deserialize)]
    struct Catalysts {
        catalysts: Vec<CatalystDef>,
    }
    for game in ["poe1", "poe2"] {
        let data: Catalysts = game_data(game)?;
        for item_type in ["Ring", "Jewel"] {
            let ids = data
                .catalysts
                .iter()
                .map(|catalyst| catalyst.base_id_for(Some(item_type)));
            check_art(game, ids)?;
        }
    }
    Ok(())
}
