//! Markdown scorecard of a [`VerifyReport`].

use std::fmt::Write as _;

use crate::matrix::render_section;

use super::report::{GameVerifyReport, VerifyReport, ratio};

/// Renders the report as a concise Markdown scorecard.
#[must_use]
pub fn render_markdown(report: &VerifyReport) -> String {
    let mut out = String::from("# pobrs parity scorecard\n");
    out.push_str(&summary_table(report));
    for game in &report.games {
        out.push_str(&game_section(game));
    }
    for matrix in &report.matrix {
        out.push_str(&render_section(matrix));
    }
    out
}

fn percent(value: f64) -> String {
    format!("{:.1}%", value * 100.0)
}

fn summary_table(report: &VerifyReport) -> String {
    let mut out = String::from(
        "\n| Section | Builds | Parse fail | Calc fail | Golden fail | Mean coverage |\n\
         |---|---:|---:|---:|---:|---:|\n",
    );
    for g in &report.games {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            g.label(),
            g.build_count,
            g.parse_failures,
            g.calc_failures,
            g.golden_failures,
            percent(g.mean_coverage),
        );
    }
    out
}

fn game_section(g: &GameVerifyReport) -> String {
    let mut out = format!(
        "\n## {}\n\n\
         Golden keys: {}. Exact: {}. Within tolerance: {}. Mismatched: {}. \
         Unimplemented: {}. Extra emitted: {}.\n",
        g.label(),
        g.golden_keys,
        g.exact_keys,
        g.within_tolerance_keys,
        g.mismatched_keys,
        g.unimplemented_keys,
        g.extra_keys,
    );
    out.push_str(&failure_list(g));
    out.push_str(&accuracy_table(g));
    out.push_str(&mismatch_table(g));
    out.push_str(&build_table(g));
    out
}

fn failure_list(g: &GameVerifyReport) -> String {
    if g.failures.is_empty() {
        return String::new();
    }
    let mut out = String::from("\n### Failures\n\n");
    for failure in &g.failures {
        let _ = writeln!(
            out,
            "- `{}` ({:?}): {}",
            failure.build_id, failure.stage, failure.message
        );
    }
    out
}

fn accuracy_table(g: &GameVerifyReport) -> String {
    let mut out = String::from(
        "\n### Core stat accuracy\n\n\
         | Key | Golden | Emitted | Matched | Accuracy |\n|---|---:|---:|---:|---:|\n",
    );
    for k in &g.key_accuracy {
        let accuracy = ratio(k.matched_builds, k.golden_builds);
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            k.key,
            k.golden_builds,
            k.emitted_builds,
            k.matched_builds,
            percent(accuracy),
        );
    }
    out
}

fn mismatch_table(g: &GameVerifyReport) -> String {
    if g.top_mismatches.is_empty() {
        return String::new();
    }
    let mut out =
        String::from("\n### Top mismatching emitted keys\n\n| Key | Builds |\n|---|---:|\n");
    for m in &g.top_mismatches {
        let _ = writeln!(out, "| {} | {} |", m.key, m.builds);
    }
    out
}

fn build_table(g: &GameVerifyReport) -> String {
    let mut out = String::from(
        "\n### Builds\n\n\
         | Build | Golden | Exact | Tol | Mismatch | Unimpl | Extra | Warn | Coverage |\n\
         |---|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for b in &g.builds {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            b.build_id,
            b.golden_keys,
            b.exact_keys,
            b.within_tolerance_keys,
            b.mismatched_keys,
            b.unimplemented_keys,
            b.extra_keys,
            b.warnings,
            percent(b.coverage),
        );
    }
    out
}
