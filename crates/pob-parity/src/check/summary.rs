//! Text of the check.

use std::collections::BTreeSet;
use std::env;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use super::CheckOptions;
use crate::matrix::MatrixReport;
use crate::verify::{CorpusKind, GameVerifyReport, VerifyReport};

/// Lines of a list that the check prints.
const LIST_LINES: usize = 20;

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Renders the counts of a check that passes.
pub(super) fn success(report: &VerifyReport, time: Duration) -> String {
    let builds: usize = report.games.iter().map(|game| game.build_count).sum();
    let scores = report.matrix.iter().flat_map(|matrix| &matrix.kinds);
    // Cases and passing cases of the matrix, then of the variations.
    let mut counts = [(0, 0); 2];
    for score in scores {
        let count = &mut counts[usize::from(score.is_variation())];
        count.0 += score.cases();
        count.1 += score.passed;
    }
    let [(cases, passed), (variations, variations_passed)] = counts;
    let sum = |count: fn(&MatrixReport) -> usize| report.matrix.iter().map(count).sum::<usize>();
    let with_reason = sum(|matrix| matrix.ledger.with_reason);
    let without_reason = sum(|matrix| matrix.ledger.without_reason);
    let export = &report.build_export;
    format!(
        "Parity check passed in {:.1} s: {builds} builds, {passed} of {cases} matrix cases, \
         {variations_passed} of {variations} variations, and {} of {} build planner files of {} \
         match upstream.\n\
         Ledger: {}, {with_reason} with a reason and {without_reason} without.\n",
        time.as_secs_f64(),
        export.matched,
        export.files,
        plural(export.cases, "build", "builds"),
        plural(with_reason + without_reason, "known gap", "known gaps"),
    )
}

/// Renders the title of the entries that a branch with new pins adds.
pub(super) fn new_entries(count: usize) -> String {
    format!(
        "\n{} for the new pins. List them in the pull request:\n",
        plural(count, "new ledger entry", "new ledger entries")
    )
}

/// Corpus path of a build, as `pob-parity diff` takes it.
fn build_path(game: &GameVerifyReport, id: &str) -> String {
    match game.corpus {
        CorpusKind::Real => format!("{}/{id}", game.game),
        CorpusKind::Synthetic => format!("synthetic/{}/{id}", game.game),
    }
}

/// Builds that fail, with the reason.
fn failing_builds(report: &VerifyReport) -> Vec<(String, String)> {
    let mut builds = Vec::new();
    for game in &report.games {
        for failure in &game.failures {
            let path = build_path(game, &failure.build_id);
            builds.push((path, failure.message.clone()));
        }
        for build in &game.builds {
            let (differ, missing) = (build.mismatched_keys, build.unimplemented_keys);
            if differ + missing > 0 {
                let path = build_path(game, &build.build_id);
                builds.push((path, format!("{differ} values differ, {missing} missing")));
            }
        }
    }
    builds
}

fn list(title: &str, lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut out = format!("\n{title}: {}\n", lines.len());
    for line in lines.iter().take(LIST_LINES) {
        let _ = writeln!(out, "  {line}");
    }
    if let Some(more @ 1..) = lines.len().checked_sub(LIST_LINES) {
        let _ = writeln!(out, "  and {more} more");
    }
    out
}

fn shell_word(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn command(name: &str, options: &CheckOptions) -> String {
    let program = env::current_exe().unwrap_or_else(|_| "pob-parity".into());
    let word = |path: &Path| shell_word(&path.display().to_string());
    format!(
        "  {} {name} --corpus {} --data {}",
        word(&program),
        word(&options.corpus),
        word(&options.data)
    )
}

/// Renders what failed. `added` has the ledger entries that the branch must not add.
pub(super) fn failure(
    report: &VerifyReport,
    added: &BTreeSet<String>,
    options: &CheckOptions,
) -> String {
    let builds = failing_builds(report);
    let matrix = |ids: fn(&MatrixReport) -> &Vec<String>| -> Vec<String> {
        report.matrix.iter().flat_map(ids).cloned().collect()
    };
    let new_failures = matrix(|matrix| &matrix.ledger.new_failures);
    let stale = matrix(|matrix| &matrix.ledger.stale);
    let added: Vec<String> = added.iter().cloned().collect();
    let build_lines: Vec<String> = builds
        .iter()
        .map(|(path, reason)| format!("{path}: {reason}"))
        .collect();

    let mut out = String::from("Parity check failed.\n");
    for (title, lines) in [
        ("Builds that fail", &build_lines),
        (
            "Base builds that do not match",
            &matrix(|matrix| &matrix.base_failures),
        ),
        (
            "Build planner files that differ from upstream",
            &report.build_export.mismatches,
        ),
        ("Failing cases that the ledger does not have", &new_failures),
        ("Ledger entries that pass. Write the ledger again", &stale),
        (
            "Ledger entries that origin/main does not have. Only a change of the pins can add entries",
            &added,
        ),
    ] {
        out.push_str(&list(title, lines));
    }
    let paths = builds.into_iter().map(|(path, _)| path);
    if let Some(id) = paths.chain(new_failures).chain(added).next() {
        let diff = command("diff", options);
        let _ = writeln!(out, "\nShow a case:\n{diff} --build {}", shell_word(&id));
    }
    if !stale.is_empty() {
        let write = command("write-ledger", options);
        let ledger = options.repository.join(super::LEDGER);
        let ledger = shell_word(&ledger.display().to_string());
        let _ = writeln!(out, "\nWrite the ledger:\n{write} --ledger {ledger}");
    }
    out
}
