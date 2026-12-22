//! Text of the check.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use pob_data_gen::extract::pins::CLIENT_DATA_REASON;

use super::CheckOptions;
use crate::ledger::{self, EntryKind, LedgerReport};
use crate::matrix::MatrixReport;
use crate::verify::{CorpusKind, GameVerifyReport, VerifyReport};

/// Lines of a list that the check prints.
const LIST_LINES: usize = 20;

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// All ledger reports across builds, build planner files, effect matrix, and output keys.
fn all_ledgers(report: &VerifyReport) -> impl Iterator<Item = &LedgerReport> {
    report
        .games
        .iter()
        .map(|game| &game.ledger)
        .chain(report.matrix.iter().map(|matrix| &matrix.ledger))
        .chain([&report.build_export.ledger, &report.output_keys.ledger])
}

/// Ledgered failing builds formatted as `<id>: <detail>`.
fn ledgered_builds(report: &VerifyReport) -> Vec<String> {
    let mut lines = Vec::new();
    for game in &report.games {
        for id in &game.ledger.ledgered {
            match game.failure_detail(id) {
                Some(detail) => lines.push(format!("{id}: {detail}")),
                None => lines.push(id.clone()),
            }
        }
    }
    lines
}

/// Ledgered failing build planner files formatted as `<id>: <detail>`.
fn ledgered_exports(report: &VerifyReport) -> Vec<String> {
    report
        .build_export
        .ledger
        .ledgered
        .iter()
        .map(|id| match report.build_export.mismatch_details.get(id) {
            Some(detail) => format!("{id}: {detail}"),
            None => id.clone(),
        })
        .collect()
}

/// Renders the counts of a check that passes.
pub(super) fn success(report: &VerifyReport, time: Duration) -> String {
    let builds: usize = report.games.iter().map(|game| game.build_count).sum();
    let passed_builds: usize = report
        .games
        .iter()
        .map(GameVerifyReport::passed_builds)
        .sum();
    let scores = report.matrix.iter().flat_map(|matrix| &matrix.kinds);
    // Cases and passing cases of the matrix, then of the variations.
    let mut counts = [(0, 0); 2];
    for score in scores {
        let count = &mut counts[usize::from(score.is_variation())];
        count.0 += score.cases();
        count.1 += score.passed;
    }
    let [(cases, passed), (variations, variations_passed)] = counts;
    let with_reason: usize = all_ledgers(report).map(|l| l.with_reason).sum();
    let without_reason: usize = all_ledgers(report).map(|l| l.without_reason).sum();
    let export = &report.build_export;
    let mut out = format!(
        "Parity check passed in {:.1} s: {passed_builds} of {builds} builds, {passed} of {cases} \
         matrix cases, {variations_passed} of {variations} variations, and {} of {} build planner \
         files of {} match upstream.\n\
         Ledger: {}, {with_reason} with a reason and {without_reason} without.\n",
        time.as_secs_f64(),
        export.matched,
        export.files,
        plural(export.cases, "build", "builds"),
        plural(with_reason + without_reason, "known gap", "known gaps"),
    );
    out.push_str(&list(
        "Output keys that follow the client. The counts above exclude them",
        &report.output_keys.lines(str::to_owned),
    ));
    out.push_str(&list("Ledgered builds that fail", &ledgered_builds(report)));
    out.push_str(&list(
        "Ledgered build planner files that differ from upstream",
        &ledgered_exports(report),
    ));
    out
}

/// Lists the corpus build and build planner file ledger entries that the branch adds.
pub(super) fn added_non_matrix(report: &VerifyReport, added: &BTreeSet<String>) -> String {
    let mut builds = Vec::new();
    let mut exports = Vec::new();
    for id in added {
        match ledger::entry_kind(id) {
            EntryKind::RealBuild
            | EntryKind::SyntheticBuild
            | EntryKind::RealSaved
            | EntryKind::SyntheticSaved => {
                let detail = report.games.iter().find_map(|game| game.failure_detail(id));
                match detail {
                    Some(detail) => builds.push(format!("{id}: {detail}")),
                    None => builds.push(id.clone()),
                }
            }
            EntryKind::BuildExport => match report.build_export.mismatch_details.get(id) {
                Some(detail) => exports.push(format!("{id}: {detail}")),
                None => exports.push(id.clone()),
            },
            // The list of the client data entries has the output keys.
            EntryKind::OutputKey | EntryKind::Matrix => {}
        }
    }
    let mut out = String::new();
    out.push_str(&list("New ledgered builds", &builds));
    out.push_str(&list("New ledgered build planner files", &exports));
    out
}

/// Renders the title of the entries that the branch adds.
pub(super) fn new_entries(count: usize) -> String {
    format!(
        "\n{}. List them in the pull request:\n",
        plural(count, "new ledger entry", "new ledger entries")
    )
}

/// Lists the new entries that follow the game client and not upstream, with the output keys that
/// they excuse, for a separate review.
pub(super) fn client_data(entries: &BTreeMap<String, BTreeSet<String>>) -> String {
    let lines: Vec<String> = entries
        .iter()
        .map(|(id, keys)| format!("{id}: {}", ledger::key_list(keys)))
        .collect();
    list(
        &format!("New entries with a `{CLIENT_DATA_REASON}` reason"),
        &lines,
    )
}

/// Corpus path of a build, as `pob-parity diff` takes it.
fn build_path(game: &GameVerifyReport, id: &str) -> String {
    match game.corpus {
        CorpusKind::Real => format!("{}/{id}", game.game),
        CorpusKind::Synthetic => format!("synthetic/{}/{id}", game.game),
    }
}

/// Why the golden output of a build fails, with the keys that its client data entry does not list.
fn golden_failure(
    game: &GameVerifyReport,
    entry_id: &str,
    differ: usize,
    missing: usize,
) -> String {
    let counts = format!("{differ} values differ, {missing} missing");
    match game.ledger.unlisted_note(entry_id) {
        Some(note) => format!("{counts}, {note}"),
        None => counts,
    }
}

/// Unledgered builds that fail (hard failures plus failing builds absent from the ledger).
fn failing_builds(report: &VerifyReport) -> Vec<(String, String)> {
    let mut builds = Vec::new();
    for game in &report.games {
        let new_failures: BTreeSet<&str> = game
            .ledger
            .new_failures
            .iter()
            .map(String::as_str)
            .collect();
        for failure in &game.failures {
            let path = build_path(game, &failure.build_id);
            builds.push((path, failure.message.clone()));
        }
        for build in &game.builds {
            let entry_id = ledger::build_entry_id(game.game, game.corpus, &build.build_id);
            let (differ, missing) = (build.mismatched_keys, build.unimplemented_keys);
            if differ + missing > 0 && new_failures.contains(entry_id.as_str()) {
                let path = build_path(game, &build.build_id);
                builds.push((path, golden_failure(game, &entry_id, differ, missing)));
            }
        }
        for (build_id, detail) in &game.saved_mismatches {
            let entry_id = ledger::saved_entry_id(game.game, game.corpus, build_id);
            if new_failures.contains(entry_id.as_str()) {
                builds.push((entry_id, detail.clone()));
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
    let new_failure_lines: Vec<String> = report
        .matrix
        .iter()
        .flat_map(|matrix| matrix.ledger.new_failure_lines(str::to_owned))
        .collect();
    let stale: Vec<String> = all_ledgers(report)
        .flat_map(|ledger| ledger.stale_lines(str::to_owned))
        .collect();
    let added: Vec<String> = added.iter().cloned().collect();
    let build_lines: Vec<String> = builds
        .iter()
        .map(|(path, reason)| format!("{path}: {reason}"))
        .collect();
    let mut export_lines = report.build_export.case_failures.clone();
    export_lines.extend(report.build_export.ledger.new_failures.iter().map(|id| {
        match report.build_export.mismatch_details.get(id) {
            Some(detail) => format!("{id}: {detail}"),
            None => id.clone(),
        }
    }));

    let added_title = format!(
        "Ledger entries that origin/main does not have. Only a change of the pins or a \
         `{CLIENT_DATA_REASON}` reason can add entries"
    );

    let mut out = String::from("Parity check failed.\n");
    for (title, lines) in [
        ("Builds that fail", &build_lines),
        (
            "Base builds that do not match",
            &matrix(|matrix| &matrix.base_failures),
        ),
        (
            "Build planner files that differ from upstream",
            &export_lines,
        ),
        (
            "Failing cases that the ledger does not have",
            &new_failure_lines,
        ),
        ("Ledger entries that pass. Write the ledger again", &stale),
        (added_title.as_str(), &added),
    ] {
        out.push_str(&list(title, lines));
    }
    let paths = builds.into_iter().map(|(path, _)| path);
    let export_ids = report.build_export.ledger.new_failures.iter().cloned();
    if let Some(id) = paths
        .chain(export_ids)
        .chain(new_failures)
        .chain(added)
        .next()
    {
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
