//! Text reports of the matrix.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::case::{KINDS, Matrix};
use super::cause::Cause;
use super::evaluate::{MatrixRun, Outcome};
use super::{KindScore, MatrixReport};

/// Keys in the title of a group of cases with a different result.
const TITLE_KEYS: usize = 5;

/// Counts the outcomes of each kind.
pub(super) fn kind_scores(matrix: &Matrix, run: &MatrixRun) -> Vec<KindScore> {
    let mut scores: BTreeMap<&str, KindScore> = KINDS
        .iter()
        .map(|kind| {
            let score = KindScore {
                kind: (*kind).to_owned(),
                no_effect: matrix.no_effect.get(*kind).copied().unwrap_or_default(),
                ..KindScore::default()
            };
            (*kind, score)
        })
        .collect();
    for (case, outcome) in matrix.cases.iter().zip(&run.outcomes) {
        let kind = case.kind();
        let score = scores.entry(kind).or_insert_with(|| KindScore {
            kind: kind.to_owned(),
            ..KindScore::default()
        });
        match outcome {
            Outcome::Pass => score.passed += 1,
            Outcome::Uncompared => score.uncompared += 1,
            Outcome::Differ(_) | Outcome::Error(_) => score.failed += 1,
        }
    }
    scores.into_values().collect()
}

fn id_list(title: &str, ids: &[String]) -> String {
    if ids.is_empty() {
        return String::new();
    }
    let mut out = format!("\n### {title}: {}\n\n", ids.len());
    for id in ids {
        let _ = writeln!(out, "- `{id}`");
    }
    out
}

/// Renders the scorecard section of a game.
pub(crate) fn render_section(report: &MatrixReport) -> String {
    let mut out = format!(
        "\n## {}-matrix\n\n\
         | Kind | Cases | Pass | Fail | Not compared | No effect |\n\
         |---|---:|---:|---:|---:|---:|\n",
        report.game
    );
    for score in &report.kinds {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            score.kind,
            score.cases(),
            score.passed,
            score.failed,
            score.uncompared,
            score.no_effect,
        );
    }
    if !report.missing_tables.is_empty() {
        let _ = writeln!(
            out,
            "\nTables with values that are not emitted: `{}`.",
            report.missing_tables.join("`, `")
        );
    }
    out.push_str(&id_list(
        "Base builds that do not match",
        &report.base_failures,
    ));
    out.push_str(&id_list("Ledgered failing cases", &report.ledger.ledgered));
    out.push_str(&id_list(
        "Failing cases that the ledger does not have",
        &report.ledger.new_failures,
    ));
    out.push_str(&id_list(
        "Ledger entries that do not fail",
        &report.ledger.stale,
    ));
    out
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "case" } else { "cases" }
}

fn group_list(groups: &mut [(String, Vec<String>)]) -> String {
    groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    let mut out = String::new();
    for (title, ids) in groups {
        let _ = writeln!(out, "\n{} {}: {title}", ids.len(), plural(ids.len()));
        for id in ids {
            let _ = writeln!(out, "    {id}");
        }
    }
    out
}

fn key_title(keys: &[String]) -> String {
    let title = keys
        .iter()
        .take(TITLE_KEYS)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    match keys.len().checked_sub(TITLE_KEYS) {
        None | Some(0) => title,
        Some(more) => format!("{title}, and {more} more"),
    }
}

/// Lists the failing cases of a game by cause.
pub(super) fn render_gaps(matrix: &Matrix, causes: BTreeMap<Cause, Vec<String>>) -> String {
    format!(
        "# {} failing matrix cases\n{}",
        matrix.game,
        render_groups(causes)
    )
}

/// Lists cases by cause.
pub(super) fn render_groups(causes: BTreeMap<Cause, Vec<String>>) -> String {
    let mut not_parsed: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut differ: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut errors: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (cause, ids) in causes {
        match cause {
            Cause::NotParsed(wordings) => {
                for wording in wordings {
                    not_parsed.entry(wording).or_default().extend(ids.clone());
                }
            }
            Cause::Differ(keys) => differ.entry(key_title(&keys)).or_default().extend(ids),
            Cause::Error(message) => errors.entry(message).or_default().extend(ids),
        }
    }
    let mut out = String::new();
    for (title, groups) in [
        ("Line not parsed", not_parsed),
        ("Different result", differ),
        ("Error", errors),
    ] {
        let _ = writeln!(out, "\n## {title}: {} groups", groups.len());
        out.push_str(&group_list(&mut groups.into_iter().collect::<Vec<_>>()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_show_the_first_keys() {
        let keys: Vec<String> = (0..7).map(|n| format!("K{n}")).collect();
        assert_eq!(key_title(&keys[..2]), "K0, K1");
        assert_eq!(key_title(&keys), "K0, K1, K2, K3, K4, and 2 more");
    }

    #[test]
    fn groups_start_with_the_largest() {
        let ids = |n: usize| (0..n).map(|i| i.to_string()).collect::<Vec<_>>();
        let mut groups = vec![("small".to_owned(), ids(1)), ("large".to_owned(), ids(2))];
        let text = group_list(&mut groups);
        assert!(text.starts_with("\n2 cases: large\n    0\n    1\n\n1 case: small\n"));
    }
}
