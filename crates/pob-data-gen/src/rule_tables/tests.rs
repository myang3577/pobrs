//! The rule tables of the committed `data-src/` build the keys of the committed `data/`. The keys
//! that also read the game files (vestigial modifiers, rare-like unique bases, jewel radii, and
//! the `data.misc` expressions) need an export with the game installs.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{config_options, constants, display, items, jewels, lua_number};
use crate::game_data::GemDef;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data_src() -> PathBuf {
    repo().join("data-src")
}

fn committed<T: for<'de> Deserialize<'de>>(name: &str) -> Result<T, String> {
    super::read_json(&repo().join("data").join(name))
}

/// The keys of a committed game data bundle that the rule tables write.
#[derive(Deserialize)]
struct CommittedBundle {
    gems: Vec<GemDef>,
    config_options: Value,
    #[serde(default)]
    renamed_bases: Value,
    #[serde(default)]
    crucible: Map<String, Value>,
    legion: Value,
    #[serde(default)]
    timeless_index: Value,
}

#[test]
fn lua_number_writes_integral_values_without_a_fraction() -> Result<(), String> {
    assert_eq!(lua_number(90.0)?.to_string(), "90");
    assert_eq!(lua_number(-200.0)?.to_string(), "-200");
    assert_eq!(lua_number(0.0175)?.to_string(), "0.0175");
    assert!(lua_number(f64::NAN).is_err());
    Ok(())
}

#[test]
fn game_data_keys_match_the_committed_bundles() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let bundle: CommittedBundle = committed(&format!("game-data-{game}.json"))?;
        let dir = super::game_dir(&data_src(), game);
        assert_eq!(
            Value::Array(config_options::read(&dir, &bundle.gems)?),
            bundle.config_options,
            "{game}"
        );
        let names = match game {
            Game::Poe1 => jewels::abyss_notable_names(&dir)?,
            Game::Poe2 => {
                assert_eq!(items::renamed_bases(&dir)?, bundle.renamed_bases);
                Map::new()
            }
        };
        assert_eq!(jewels::legion(&dir, names)?, bundle.legion, "{game}");
        if game == Game::Poe1 {
            assert_eq!(jewels::timeless_index(&dir)?, bundle.timeless_index);
            let mut crucible = Map::new();
            items::merge_crucible_uniques(&dir, &mut crucible)?;
            for key in ["caster_uniques", "minion_uniques"] {
                assert_eq!(crucible.get(key), bundle.crucible.get(key), "{key}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_new_transfigured_gem_joins_the_skill_rules_of_its_base_gem() -> Result<(), String> {
    let mut bundle: CommittedBundle = committed("game-data-poe1.json")?;
    let base = bundle
        .gems
        .iter()
        .find(|gem| gem.name == "Bladestorm")
        .ok_or("no Bladestorm gem")?
        .clone();
    bundle.gems.push(GemDef {
        id: format!("{}AltZ", base.id),
        name: "Bladestorm of Testing".to_owned(),
        ..base
    });
    let dir = super::game_dir(&data_src(), Game::Poe1);
    let sections = config_options::read(&dir, &bundle.gems)?;
    let heading = sections
        .iter()
        .filter_map(|section| section["headings"].as_array())
        .flatten()
        .find(|heading| heading["label"] == "Bladestorm:")
        .ok_or("no Bladestorm heading")?;
    assert_eq!(
        heading["visibility"],
        json!([{
            "kind": "ifSkill",
            "values": ["bladestorm", "bladestorm of testing", "bladestorm of uncertainty"],
        }])
    );
    Ok(())
}

#[test]
fn display_lists_match_the_committed_files() -> Result<(), String> {
    let out = std::env::temp_dir().join(format!("pobrs-display-{}", std::process::id()));
    fs::create_dir_all(&out).map_err(|err| err.to_string())?;
    for game in [Game::Poe1, Game::Poe2] {
        let name = format!("display-{game}.json");
        let expected: Value = committed(&name)?;
        let commit = expected["upstream_commit"].as_str().ok_or("no commit")?;
        let path = out.join(&name);
        display::export(game, commit, &data_src(), &path)?;
        assert_eq!(super::read_json::<Value>(&path)?, expected, "{game}");
    }
    fs::remove_dir_all(&out).map_err(|err| err.to_string())
}

#[test]
fn constants_match_the_committed_files() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let expected: Value = committed(&format!("constants-{game}.json"))?;
        let source = constants::read_source(&data_src(), game)?;
        assert_eq!(
            serde_json::to_value(constants::high_precision_mods(&source.high_precision_mods))
                .map_err(|err| err.to_string())?,
            expected["high_precision_mods"],
            "{game}"
        );
        // The entries that are numbers in the source. The export evaluates the others with the
        // game constants of the game files.
        for (name, number) in constants::misc_numbers(&data_src(), game)? {
            assert_eq!(
                expected["misc_constants"][&name],
                lua_number(number)?,
                "{game} {name}"
            );
        }
    }
    Ok(())
}
