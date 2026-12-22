//! Markdown scorecard of a [`VerifyReport`].

use std::fmt::Write as _;

use crate::build_export::BuildExportReport;
use crate::ledger::OutputKeyReport;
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
    out.push_str(&output_keys_section(&report.output_keys));
    out.push_str(&build_export_section(&report.build_export));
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
         Unimplemented: {}. Client data: {}. Extra emitted: {}.\n",
        g.label(),
        g.golden_keys,
        g.exact_keys,
        g.within_tolerance_keys,
        g.mismatched_keys,
        g.unimplemented_keys,
        g.client_data.values().sum::<usize>(),
        g.extra_keys,
    );
    out.push_str(&failure_list(g));
    out.push_str(&accuracy_table(g));
    out.push_str(&mismatch_table(g));
    out.push_str(&build_table(g));
    let ledgered: Vec<String> = g
        .ledger
        .ledgered
        .iter()
        .map(|id| match g.failure_detail(id) {
            Some(detail) => format!("`{id}`: {detail}"),
            None => format!("`{id}`"),
        })
        .collect();
    out.push_str(&bullet_list("Ledgered failing builds", &ledgered));
    out.push_str(&bullet_list(
        "Failing builds that the ledger does not have",
        &g.ledger.new_failure_lines(code),
    ));
    out.push_str(&bullet_list(
        "Ledger entries that do not fail",
        &g.ledger.stale_lines(code),
    ));
    out
}

/// A Markdown list with a title and its count.
pub(crate) fn bullet_list(title: &str, items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut out = format!("\n### {title}: {}\n\n", items.len());
    for item in items {
        let _ = writeln!(out, "- {item}");
    }
    out
}

/// A Markdown list of IDs as code.
pub(crate) fn id_list(title: &str, ids: &[String]) -> String {
    let items: Vec<String> = ids.iter().map(|id| code(id)).collect();
    bullet_list(title, &items)
}

/// An ID as Markdown code.
pub(crate) fn code(id: &str) -> String {
    format!("`{id}`")
}

/// The output keys that follow the client. A report without them has no section.
fn output_keys_section(output_keys: &OutputKeyReport) -> String {
    bullet_list(
        "Output keys that follow the client in every comparison",
        &output_keys.lines(code),
    ) + &bullet_list(
        "Output keys in the ledger on which no comparison differs",
        &output_keys.ledger.stale_lines(code),
    )
}

fn build_export_section(export: &BuildExportReport) -> String {
    let differing = export.files.saturating_sub(export.matched);
    let mut out = format!(
        "\n## build-export\n\n\
         Cases: {}. Files: {}. Matched: {}. Differing: {}.\n",
        export.cases, export.files, export.matched, differing,
    );
    out.push_str(&id_list("Upstream failures", &export.upstream_failures));
    out.push_str(&bullet_list("Case failures", &export.case_failures));
    let detail_line = |id: &String| match export.mismatch_details.get(id) {
        Some(detail) => format!("`{id}`: {detail}"),
        None => format!("`{id}`"),
    };
    let ledgered: Vec<String> = export.ledger.ledgered.iter().map(detail_line).collect();
    let new_failures: Vec<String> = export.ledger.new_failures.iter().map(detail_line).collect();
    out.push_str(&bullet_list("Ledgered failing files", &ledgered));
    out.push_str(&bullet_list(
        "Failing files that the ledger does not have",
        &new_failures,
    ));
    out.push_str(&id_list(
        "Ledger entries that do not fail",
        &export.ledger.stale,
    ));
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
         | Build | Golden | Exact | Tol | Mismatch | Unimpl | Client | Extra | Warn | Coverage |\n\
         |---|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for b in &g.builds {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            b.build_id,
            b.golden_keys,
            b.exact_keys,
            b.within_tolerance_keys,
            b.mismatched_keys,
            b.unimplemented_keys,
            b.client_data_keys,
            b.extra_keys,
            b.warnings,
            percent(b.coverage),
        );
    }
    out
}
