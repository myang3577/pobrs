//! Ledger entries for corpus builds (real and synthetic) and build planner files.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_parity::check::{CheckOptions, check};
use pob_parity::cli;
use pob_parity::verify::{DiffOptions, FailureStage, diff_build, render_markdown, verify_corpus};
use serde_json::{Value, json};

use crate::fixture::{both_games_fixture, make_clean, write_json};
use crate::git::{git, init};
use crate::{TestResult, options};

fn break_golden(path: &Path) -> TestResult {
    let mut snapshot: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    let output = snapshot["output"].as_object_mut().ok_or("missing output")?;
    output.insert("Life".to_owned(), json!(1.0));
    write_json(path, &snapshot)
}

fn break_build_export(corpus: &Path) -> TestResult {
    let active = corpus.join("build-export/poe2/upstream/a_good.level/active.build");
    let text = fs::read_to_string(&active)?.replace("Active Sets", "Other Sets");
    fs::write(&active, text)?;
    Ok(())
}

fn run_write_ledger(
    corpus: &Path,
    data: &Path,
    ledger: &Path,
) -> Result<String, Box<dyn std::error::Error>> {
    let args: Vec<OsString> = [
        "write-ledger",
        "--corpus",
        &corpus.to_string_lossy(),
        "--data",
        &data.to_string_lossy(),
        "--ledger",
        &ledger.to_string_lossy(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    Ok(cli::run(&args)?.text)
}

fn write_differing_upstream_save(corpus: &Path) -> TestResult {
    let saved_dir = corpus.join("poe2/saved");
    fs::create_dir_all(&saved_dir)?;
    let tree = pob_data_gen::default_tree_version(Game::Poe2);
    fs::write(
        saved_dir.join("a_good.xml"),
        format!(
            "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\" mainSocketGroup=\"1\">\
             <PlayerStat stat=\"Life\" value=\"999999\"/></Build>\
             <Tree activeSpec=\"1\"><Spec treeVersion=\"{tree}\" classId=\"1\" nodes=\"\"/>\
             </Tree></PathOfBuilding2>"
        ),
    )?;
    Ok(())
}

#[test]
fn real_and_synthetic_builds_use_separate_golden_and_saved_ledgers() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("build-ledger-golden-saved")?;
    make_clean(&corpus)?;
    let ledger = dir.0.join("ledger");

    // Break the golden of the synthetic PoE 2 build and the upstream save of the real PoE 2 build.
    break_golden(&corpus.join("synthetic/poe2/golden/a_good.json"))?;
    write_differing_upstream_save(&corpus)?;

    let report = verify_corpus(&options(&corpus, &data))?;
    assert!(!report.is_clean());
    assert_eq!(report.games[1].ledger.new_failures, ["poe2/saved/a_good"]);
    assert_eq!(report.games[1].evaluated_builds, 1);
    assert_eq!(report.games[1].builds[0].mismatched_keys, 0);
    assert_eq!(
        report.games[3].ledger.new_failures,
        ["poe2/builds/synthetic/a_good"]
    );

    // `diff_build` resolves saved and build ledger IDs and prints upstream-save differences.
    let diff = diff_build(&DiffOptions {
        corpus: corpus.clone(),
        data: data.clone(),
        build_id: "poe2/saved/a_good".to_owned(),
    })?;
    assert!(diff.contains("upstream-save:"), "{diff}");
    let synth_diff = diff_build(&DiffOptions {
        corpus: corpus.clone(),
        data: data.clone(),
        build_id: "poe2/builds/synthetic/a_good".to_owned(),
    })?;
    assert!(synth_diff.contains("Life |"), "{synth_diff}");

    // `write-ledger` splits golden (`poe2/builds.txt`) and save diffs (`poe2/saved.txt`).
    let out = run_write_ledger(&corpus, &data, &ledger)?;
    assert_eq!(out, "poe1: 0 entries\npoe2: 2 entries\n");
    let builds_txt = ledger.join("poe2/builds.txt");
    let saved_txt = ledger.join("poe2/saved.txt");
    assert_eq!(
        fs::read_to_string(&builds_txt)?,
        "poe2/builds/synthetic/a_good\n"
    );
    assert_eq!(fs::read_to_string(&saved_txt)?, "poe2/saved/a_good\n");

    // Add reasons and verify `write-ledger` preserves them in both files.
    let annotated_builds = "# upstream tree flag missing\npoe2/builds/synthetic/a_good\n";
    let annotated_saved = "# upstream save differs\npoe2/saved/a_good\n";
    fs::write(&builds_txt, annotated_builds)?;
    fs::write(&saved_txt, annotated_saved)?;
    let _ = run_write_ledger(&corpus, &data, &ledger)?;
    assert_eq!(fs::read_to_string(&builds_txt)?, annotated_builds);
    assert_eq!(fs::read_to_string(&saved_txt)?, annotated_saved);

    // `verify` passes and the Markdown report lists both ledgered entries.
    let report = verify_corpus(&options(&corpus, &data))?;
    assert!(report.is_clean(), "{report:?}");
    assert_eq!(report.games[1].ledger.ledgered, ["poe2/saved/a_good"]);
    assert_eq!(
        report.games[3].ledger.ledgered,
        ["poe2/builds/synthetic/a_good"]
    );
    assert_eq!(report.games[1].ledger.with_reason, 1);
    assert_eq!(report.games[3].ledger.with_reason, 1);
    let md = render_markdown(&report);
    assert!(md.contains("### Ledgered failing builds: 1"), "{md}");
    assert!(md.contains("`poe2/saved/a_good`"), "{md}");
    assert!(md.contains("`poe2/builds/synthetic/a_good`"), "{md}");

    // Fixing the upstream-save difference makes the ledger entry stale and fails `verify`.
    fs::remove_dir_all(corpus.join("poe2/saved"))?;
    let stale_report = verify_corpus(&options(&corpus, &data))?;
    assert!(!stale_report.is_clean());
    assert_eq!(stale_report.games[1].ledger.stale, ["poe2/saved/a_good"]);
    Ok(())
}

#[test]
fn ledgered_upstream_save_does_not_hide_golden_regression() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("saved-guards-golden")?;
    make_clean(&corpus)?;
    let ledger = dir.0.join("ledger");

    write_differing_upstream_save(&corpus)?;
    fs::write(ledger.join("poe2/saved.txt"), "poe2/saved/a_good\n")?;
    let clean = verify_corpus(&options(&corpus, &data))?;
    assert!(clean.is_clean(), "{clean:?}");
    assert_eq!(clean.games[1].evaluated_builds, 1);
    assert_eq!(clean.games[1].passed_builds(), 0);

    // A golden regression on the same build must still fail under `poe2/builds/a_good`.
    break_golden(&corpus.join("poe2/golden/a_good.json"))?;
    let regressed = verify_corpus(&options(&corpus, &data))?;
    assert!(!regressed.is_clean());
    assert_eq!(
        regressed.games[1].ledger.new_failures,
        ["poe2/builds/a_good"]
    );
    assert_eq!(regressed.games[1].ledger.ledgered, ["poe2/saved/a_good"]);

    // Ledgering both entries passes cleanly.
    fs::write(ledger.join("poe2/builds.txt"), "poe2/builds/a_good\n")?;
    let both = verify_corpus(&options(&corpus, &data))?;
    assert!(both.is_clean(), "{both:?}");
    assert_eq!(
        both.games[1].ledger.ledgered,
        ["poe2/builds/a_good", "poe2/saved/a_good"]
    );
    Ok(())
}

#[test]
fn a_client_data_build_entry_excuses_only_its_output_keys() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("builds-client-data")?;
    make_clean(&corpus)?;
    let ledger = dir.0.join("ledger");
    let id = "poe2/builds/a_good";
    break_golden(&corpus.join("poe2/golden/a_good.json"))?;
    let entry = |keys: &str| {
        format!(
            "# Client data: Stats.Life overrides upstream Data/Global.lua:1. Keys: {keys}\n{id}\n"
        )
    };

    fs::write(ledger.join("poe2/builds.txt"), entry("Life"))?;
    let listed = verify_corpus(&options(&corpus, &data))?;
    assert!(listed.is_clean(), "{listed:?}");
    assert_eq!(listed.games[1].ledger.ledgered, [id]);

    fs::write(ledger.join("poe2/builds.txt"), entry("Str"))?;
    let unlisted = verify_corpus(&options(&corpus, &data))?;
    assert_eq!(unlisted.games[1].ledger.new_failures, [id]);
    assert_eq!(unlisted.games[1].ledger.stale, [id]);
    let markdown = render_markdown(&unlisted);
    assert!(
        markdown.contains(&format!(
            "`{id}`: keys that the client data entry does not list: Life"
        )),
        "{markdown}"
    );
    assert!(
        markdown.contains(&format!("`{id}`: no listed key differs: Str")),
        "{markdown}"
    );
    Ok(())
}

fn assert_poe2_hard_failure(
    corpus: &Path,
    data: &Path,
    ledger: &Path,
    stage: FailureStage,
) -> TestResult {
    let report = verify_corpus(&options(corpus, data))?;
    assert!(!report.is_clean());
    assert!(report.games[1].has_hard_failures());
    assert_eq!(report.games[1].failures[0].stage, stage);
    assert!(run_write_ledger(corpus, data, ledger).is_err());
    Ok(())
}

#[test]
fn self_round_trip_failure_fails_even_when_build_is_ledgered() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("self-rt-unledgerable")?;
    make_clean(&corpus)?;
    let ledger = dir.0.join("ledger");

    // Put an unknown dropdown value in `<Skills>` so `export_xml` rewrites it and
    // `round_trip::check_build` fails with `FailureStage::RoundTrip`.
    let build_path = corpus.join("poe2/builds/a_good.xml");
    let xml = fs::read_to_string(&build_path)?.replace(
        "</PathOfBuilding2>",
        "<Skills sortGemsByDPSField=\"UnknownField\"/></PathOfBuilding2>",
    );
    fs::write(&build_path, xml)?;
    break_golden(&corpus.join("poe2/golden/a_good.json"))?;
    write_differing_upstream_save(&corpus)?;
    fs::write(ledger.join("poe2/builds.txt"), "poe2/builds/a_good\n")?;
    fs::write(ledger.join("poe2/saved.txt"), "poe2/saved/a_good\n")?;

    assert_poe2_hard_failure(&corpus, &data, &ledger, FailureStage::RoundTrip)
}

#[test]
fn hard_error_in_upstream_save_check_cannot_be_ledgered() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("saved-hard-error")?;
    make_clean(&corpus)?;
    let ledger = dir.0.join("ledger");
    let saved_dir = corpus.join("poe2/saved");
    fs::create_dir_all(&saved_dir)?;
    fs::write(saved_dir.join("a_good.xml"), "<PathOfBuilding2>")?;
    fs::write(ledger.join("poe2/saved.txt"), "poe2/saved/a_good\n")?;

    assert_poe2_hard_failure(&corpus, &data, &ledger, FailureStage::Parse)?;

    // An I/O error reading `saved/<id>.xml` (directory in its place) is also a hard parse error.
    fs::remove_file(saved_dir.join("a_good.xml"))?;
    fs::create_dir_all(saved_dir.join("a_good.xml"))?;
    assert_poe2_hard_failure(&corpus, &data, &ledger, FailureStage::Parse)
}

#[test]
fn invalid_build_planner_json_is_a_hard_failure() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("planner-invalid-json")?;
    make_clean(&corpus)?;
    let ledger = dir.0.join("ledger");

    let active = corpus.join("build-export/poe2/upstream/a_good.level/active.build");
    fs::write(&active, "{invalid json")?;
    fs::write(
        ledger.join("poe2/build-export.txt"),
        "poe2/build-export/a_good.level/active.build\n",
    )?;

    let report = verify_corpus(&options(&corpus, &data))?;
    assert!(!report.is_clean());
    assert!(!report.build_export.is_clean());
    assert!(
        report
            .build_export
            .case_failures
            .iter()
            .any(|msg| msg.contains("invalid upstream planner JSON")),
        "{:?}",
        report.build_export.case_failures
    );
    assert!(run_write_ledger(&corpus, &data, &ledger).is_err());
    Ok(())
}

#[test]
fn build_planner_files_use_the_ledger_and_preserve_reasons() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("build-export-ledger")?;
    make_clean(&corpus)?;
    let ledger = dir.0.join("ledger");
    break_build_export(&corpus)?;

    let id = "poe2/build-export/a_good.level/active.build";
    let report = verify_corpus(&options(&corpus, &data))?;
    assert!(!report.is_clean());
    assert_eq!(report.build_export.ledger.new_failures, [id]);

    // `diff_build` handles build planner ledger IDs.
    let diff = diff_build(&DiffOptions {
        corpus: corpus.clone(),
        data: data.clone(),
        build_id: id.to_owned(),
    })?;
    assert!(
        diff.contains("a_good.level active.build: name: pobrs \"Active Sets\""),
        "{diff}"
    );

    // `write-ledger` writes `poe2/build-export.txt` and preserves reasons.
    let out = run_write_ledger(&corpus, &data, &ledger)?;
    assert_eq!(out, "poe1: 0 entries\npoe2: 1 entries\n");
    let export_txt = ledger.join("poe2/build-export.txt");
    assert_eq!(fs::read_to_string(&export_txt)?, format!("{id}\n"));
    let annotated = format!("# upstream omits default attack\n{id}\n");
    fs::write(&export_txt, &annotated)?;
    let _ = run_write_ledger(&corpus, &data, &ledger)?;
    assert_eq!(fs::read_to_string(&export_txt)?, annotated);

    // `verify` passes and Markdown lists the ledgered build planner file.
    let report = verify_corpus(&options(&corpus, &data))?;
    assert!(report.is_clean(), "{report:?}");
    assert_eq!(report.build_export.ledger.ledgered, [id]);
    assert_eq!(report.build_export.ledger.with_reason, 1);
    let md = render_markdown(&report);
    assert!(md.contains("## build-export"), "{md}");
    assert!(md.contains("### Ledgered failing files: 1"), "{md}");
    assert!(md.contains(id), "{md}");

    // A stale `poe1/build-export/...` entry fails `verify`.
    fs::create_dir_all(ledger.join("poe1"))?;
    fs::write(
        ledger.join("poe1/build-export.txt"),
        "poe1/build-export/a_good/active.build\n",
    )?;
    let stale_report = verify_corpus(&options(&corpus, &data))?;
    assert!(!stale_report.is_clean());
    assert_eq!(
        stale_report.build_export.ledger.stale,
        ["poe1/build-export/a_good/active.build"]
    );
    Ok(())
}

#[test]
fn check_enforces_pin_gate_and_lists_ledgered_builds_and_planner_files() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("check-build-export-ledger")?;
    make_clean(&corpus)?;
    let repository = dir.0.join("repository");
    let write_repo = |file: &str, text: &str| -> TestResult {
        let path = repository.join(file);
        fs::create_dir_all(path.parent().ok_or("no parent")?)?;
        fs::write(path, text)?;
        Ok(())
    };
    let write_pins = |upstream: &str, parity: &str| -> TestResult {
        let pin = |name, commit| format!("[{name}]\nrepo = \"r\"\ncommit = \"{commit}\"\n\n");
        write_repo(
            "docs/upstream-pins.toml",
            &(pin("poe1", upstream) + &pin("poe2", upstream) + &pin("parity", parity)),
        )
    };
    write_repo("crates/pob-parity/ledger/poe1/entries.txt", "")?;
    write_pins("test", "a")?;
    init(&repository)?;
    git(
        &repository,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    )?;

    break_golden(&corpus.join("synthetic/poe2/golden/a_good.json"))?;
    write_differing_upstream_save(&corpus)?;
    break_build_export(&corpus)?;
    let build_id = "poe2/builds/synthetic/a_good";
    let saved_id = "poe2/saved/a_good";
    let export_id = "poe2/build-export/a_good.level/active.build";
    write_repo(
        "crates/pob-parity/ledger/poe2/builds.txt",
        &format!("# missing upstream flag\n{build_id}\n"),
    )?;
    write_repo(
        "crates/pob-parity/ledger/poe2/saved.txt",
        &format!("# upstream save order\n{saved_id}\n"),
    )?;
    write_repo(
        "crates/pob-parity/ledger/poe2/build-export.txt",
        &format!("# missing upstream attack\n{export_id}\n"),
    )?;

    let check_options = CheckOptions {
        repository: repository.clone(),
        corpus: corpus.clone(),
        data: data.clone(),
    };

    // Without a pin change, adding build, saved, or build-export ledger entries fails `check`.
    let blocked = check(&check_options)?;
    assert!(!blocked.success, "{}", blocked.text);
    assert!(
        blocked
            .text
            .contains("Ledger entries that origin/main does not have"),
        "{}",
        blocked.text
    );
    assert!(blocked.text.contains(build_id), "{}", blocked.text);
    assert!(blocked.text.contains(saved_id), "{}", blocked.text);
    assert!(blocked.text.contains(export_id), "{}", blocked.text);

    // With a pin change, `check` passes, counts all reasons, and lists the ledgered failures.
    write_pins("test", "b")?;
    let passed = check(&check_options)?;
    assert!(passed.success, "{}", passed.text);
    assert!(passed.text.contains("2 of 4 builds"), "{}", passed.text);
    assert!(
        passed
            .text
            .contains("3 known gaps, 3 with a reason and 0 without"),
        "{}",
        passed.text
    );
    assert!(
        passed.text.contains("Ledgered builds that fail: 2"),
        "{}",
        passed.text
    );
    assert!(
        passed
            .text
            .contains("Ledgered build planner files that differ from upstream: 1"),
        "{}",
        passed.text
    );
    assert!(
        passed
            .text
            .contains("3 new ledger entries. List them in the pull request:"),
        "{}",
        passed.text
    );
    assert!(!passed.text.contains("Not a case:"), "{}", passed.text);
    Ok(())
}

#[test]
fn hard_parse_and_golden_failures_cannot_be_ledgered() -> TestResult {
    let (dir, corpus, data) = both_games_fixture("hard-fail-ledger")?;
    let ledger = dir.0.join("ledger");
    fs::write(
        ledger.join("poe1/builds.txt"),
        "poe1/builds/a_good\npoe1/builds/b_broken\npoe1/builds/c_no_golden\n",
    )?;
    let report = verify_corpus(&options(&corpus, &data))?;
    assert!(!report.games[0].is_clean());
    assert!(report.games[0].has_hard_failures());
    assert!(run_write_ledger(&corpus, &data, &ledger).is_err());
    Ok(())
}
