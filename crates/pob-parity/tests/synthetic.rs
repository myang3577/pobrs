//! `generate-synthetic` output: parseable, complete, and deterministic.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};
use pob_parity::cli;
use pob_parity::synthetic;

mod common;

use common::TempDir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn read_all(dir: &Path, game: Game) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir.join(game.as_str()).join("builds"))? {
        let path = entry?.path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        files.push((name.ok_or("no file name")?, fs::read_to_string(&path)?));
    }
    files.sort();
    Ok(files)
}

#[test]
fn writes_parseable_builds_for_both_games() -> TestResult {
    let temp = TempDir::new("parse")?;
    let written = synthetic::write_all(&temp.0)?;
    assert_eq!(
        written.len(),
        synthetic::builds(Game::Poe1).len() + synthetic::builds(Game::Poe2).len()
    );
    for game in [Game::Poe1, Game::Poe2] {
        let files = read_all(&temp.0, game)?;
        assert!(files.len() >= 10, "{game} has {} builds", files.len());
        assert_eq!(files.len(), synthetic::builds(game).len());
        for (name, xml) in &files {
            let doc = BuildDocument::parse(xml).map_err(|err| format!("{game} {name}: {err}"))?;
            assert_eq!(doc.game, game, "{name}");
            let expected_target = match game {
                Game::Poe1 => "3_0",
                Game::Poe2 => "0_1",
            };
            assert_eq!(
                doc.meta.target_version.as_deref(),
                Some(expected_target),
                "{name}"
            );
            assert!(doc.meta.class_name.is_some(), "{name}");
            assert_eq!(doc.skill_sets.len(), 1, "{name}");
            assert_eq!(doc.config_sets.len(), 1, "{name}");
        }
    }
    Ok(())
}

#[test]
fn ids_are_unique_and_classes_belong_to_the_game() {
    for game in [Game::Poe1, Game::Poe2] {
        let builds = synthetic::builds(game);
        let mut ids: Vec<&str> = builds.iter().map(|b| b.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), builds.len(), "duplicate id in {game}");
        assert!(builds.iter().all(|b| !b.class_name.is_empty()));
    }
}

#[test]
fn output_is_deterministic() -> TestResult {
    let first = TempDir::new("first")?;
    let second = TempDir::new("second")?;
    synthetic::write_all(&first.0)?;
    synthetic::write_all(&second.0)?;
    for game in [Game::Poe1, Game::Poe2] {
        assert_eq!(read_all(&first.0, game)?, read_all(&second.0, game)?);
    }
    Ok(())
}

#[test]
fn custom_mods_survive_the_round_trip() -> TestResult {
    let temp = TempDir::new("mods")?;
    synthetic::write_all(&temp.0)?;
    let files = read_all(&temp.0, Game::Poe1)?;
    let (_, xml) = files
        .iter()
        .find(|(name, _)| name == "block_spell_block_suppression.xml")
        .ok_or("missing build")?;
    let doc = BuildDocument::parse(xml)?;
    let custom = doc.config_sets[0]
        .inputs
        .iter()
        .find(|input| input.name() == "customMods")
        .ok_or("missing customMods")?;
    let ConfigInput::Text { value, .. } = custom else {
        return Err("customMods is not text".into());
    };
    assert_eq!(value.lines().count(), 3);
    assert!(value.contains("+60% chance to Suppress Spell Damage"));
    assert!(xml.contains("<CustomModifierBlock title=\"Default\" enabled=\"true\">"));

    let poe2_files = read_all(&temp.0, Game::Poe2)?;
    let (_, warrior_xml) = poe2_files
        .iter()
        .find(|(name, _)| name == "bare_warrior.xml")
        .ok_or("missing bare_warrior")?;
    assert_eq!(
        BuildDocument::parse(warrior_xml)?.specs[0].class_id,
        Some(6)
    );
    Ok(())
}

#[test]
fn cli_generates_synthetic_builds() -> TestResult {
    let temp = TempDir::new("cli")?;
    let args: Vec<OsString> = vec![
        "generate-synthetic".into(),
        "--out".into(),
        temp.0.clone().into_os_string(),
    ];
    let outcome = cli::run(&args)?;
    assert!(outcome.success);
    assert!(outcome.text.starts_with("wrote "));
    assert!(temp.0.join("poe1/builds/bare_marauder.xml").is_file());
    assert!(temp.0.join("poe2/builds/bare_warrior.xml").is_file());
    let missing = cli::run(&["generate-synthetic".into()]);
    assert!(missing.is_err());
    Ok(())
}
