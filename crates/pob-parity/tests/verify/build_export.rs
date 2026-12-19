//! The build planner files of the `PoE` 2 builds and their edited copies.

use std::fs;
use std::path::Path;

use pob_build::{
    BuildPlannerSets, BuildPlannerText, GameData, build_planner_file, import_build_input,
    settle_imported_build,
};
use pob_core::Game;
use pob_parity::verify::verify_corpus;

use crate::fixture::{both_games_fixture, build_xml, make_clean};
use crate::{TestResult, options};

fn export_dir(corpus: &Path) -> std::path::PathBuf {
    corpus.join("build-export/poe2")
}

/// Writes the files that `capture.lua` writes for `xml`: those of `pobrs`, so that they match.
fn write_files(dir: &Path, xml: &str, game_data: &GameData) -> TestResult {
    let mut doc = import_build_input(xml)?;
    settle_imported_build(&mut doc, game_data)?;
    let selected = BuildPlannerText {
        name: "Unnamed Build".to_owned(),
        author: "Author".to_owned(),
        description: String::new(),
        generated_item_text: true,
    };
    let active = BuildPlannerText {
        name: "Active Sets".to_owned(),
        author: "Exile".to_owned(),
        description: "First line\n{Second} line".to_owned(),
        generated_item_text: true,
    };
    let sets = BuildPlannerSets {
        tree_spec: 1,
        skill_set: 1,
        item_set: 1,
    };
    fs::create_dir_all(dir)?;
    let selected = build_planner_file(&doc, game_data, &selected, sets)?;
    fs::write(dir.join("selected.build"), selected)?;
    fs::write(
        dir.join("active.build"),
        build_planner_file(&doc, game_data, &active, sets)?,
    )?;
    Ok(())
}

/// Writes an edited copy of the good build, and the files of upstream for each `PoE` 2 build.
/// Upstream fails on the broken build.
pub(crate) fn write_build_export(corpus: &Path, data: &Path) -> TestResult {
    let game_data = GameData::load_from_dir(Game::Poe2, data)?;
    let dir = export_dir(corpus);
    let edited = build_xml(Game::Poe2).replace("level=\"20\"", "level=\"30\"");
    fs::create_dir_all(dir.join("edited"))?;
    fs::write(dir.join("edited/a_good.level.xml"), &edited)?;
    let upstream = dir.join("upstream");
    for id in ["a_good", "c_no_golden"] {
        write_files(&upstream.join(id), &build_xml(Game::Poe2), &game_data)?;
    }
    write_files(&upstream.join("a_good.level"), &edited, &game_data)?;
    fs::create_dir_all(upstream.join("b_broken"))?;
    fs::write(upstream.join("b_broken/error.txt"), "upstream fails\n")?;
    Ok(())
}

/// Removes the files of upstream of the builds that [`make_clean`] removes.
pub(crate) fn remove_removed_builds(corpus: &Path) -> TestResult {
    for id in ["b_broken", "c_no_golden"] {
        fs::remove_dir_all(export_dir(corpus).join("upstream").join(id))?;
    }
    Ok(())
}

#[test]
fn files_of_pobrs_and_upstream_match() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("build-export-match")?;
    make_clean(&corpus)?;
    let report = verify_corpus(&options(&corpus, &data))?;
    let export = &report.build_export;
    assert_eq!((export.cases, export.files, export.matched), (2, 4, 4));
    assert_eq!(export.upstream_failures, Vec::<String>::new());
    assert!(report.is_clean());
    Ok(())
}

#[test]
fn a_file_that_differs_and_a_case_that_upstream_fails_on_are_reported() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("build-export-differs")?;
    let active = export_dir(&corpus).join("upstream/a_good.level/active.build");
    let text = fs::read_to_string(&active)?.replace("Active Sets", "Other Sets");
    fs::write(&active, text)?;
    let export = verify_corpus(&options(&corpus, &data))?.build_export;
    assert_eq!(export.upstream_failures, ["b_broken"]);
    assert_eq!(export.mismatches.len(), 1);
    assert!(
        export.mismatches[0].starts_with("a_good.level active.build: name: pobrs \"Active Sets\""),
        "{:?}",
        export.mismatches
    );
    Ok(())
}

#[test]
fn a_build_without_files_of_upstream_is_an_error() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("build-export-missing")?;
    fs::remove_dir_all(export_dir(&corpus).join("upstream/c_no_golden"))?;
    let err = verify_corpus(&options(&corpus, &data))
        .err()
        .ok_or("no error")?;
    assert!(err.contains("Builds without files: c_no_golden"), "{err}");
    Ok(())
}
