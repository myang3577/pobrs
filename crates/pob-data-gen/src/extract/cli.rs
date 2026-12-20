//! Command-line handlers for game-file extraction (`export-item-art`, `export-bases`,
//! `data-parity`).

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use crate::assets::export::replace_file_atomic;
use crate::extract::bases::{BasesConfig, BasesSummary, extract_bases};
use crate::extract::data_parity::check_bases_parity;
use crate::game_data::BaseItemDef;
use crate::item_art::{ItemArtConfig, export_item_art};

fn parse_build(value: &str) -> Result<u32, String> {
    value
        .parse()
        .map_err(|err| format!("invalid client build '{value}': {err}"))
}

fn to_json(summary: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(summary).map_err(|err| format!("failed to encode summary: {err}"))
}

/// Runs `export-item-art` and returns its JSON summary.
///
/// # Errors
///
/// Returns an error if the build pin or export fails.
pub fn run_export_item_art(
    game: Game,
    install: &str,
    spec: &str,
    client_build: &str,
    out_dir: &str,
) -> Result<Value, String> {
    let summary = export_item_art(&ItemArtConfig {
        game,
        install: PathBuf::from(install),
        spec: PathBuf::from(spec),
        client_build: parse_build(client_build)?,
        out_dir: PathBuf::from(out_dir),
    })?;
    to_json(&summary)
}

/// Runs `export-bases`, writes sorted JSON to `out_path`, and returns its JSON summary.
///
/// # Errors
///
/// Returns an error if extraction or serialization fails.
pub fn run_export_bases(
    game: Game,
    install: &str,
    spec: &str,
    client_build: &str,
    out_path: &str,
) -> Result<Value, String> {
    let extracted = extract_bases(&BasesConfig {
        game,
        install: PathBuf::from(install),
        spec: PathBuf::from(spec),
        client_build: parse_build(client_build)?,
    })?;
    let mut encoded = serde_json::to_value(&extracted.bases)
        .map_err(|err| format!("failed to encode bases: {err}"))?;
    encoded.sort_all_objects();
    let text = serde_json::to_string(&encoded)
        .map_err(|err| format!("failed to serialize bases: {err}"))?;
    replace_file_atomic(Path::new(out_path), &text)?;
    to_json(&BasesSummary {
        game: extracted.game,
        client_build: extracted.client_build,
        base_count: extracted.bases.len(),
    })
}

/// Runs `data-parity` for bases and returns `(summary_json, Option<failure_message>)`.
///
/// # Errors
///
/// Returns an error if reading game files, upstream JSON, or the ledger fails.
pub fn run_data_parity(game: Game, args: [&str; 6]) -> Result<(Value, Option<String>), String> {
    let [
        install,
        spec,
        client_build,
        upstream_path,
        ledger_dir,
        repo_root,
    ] = args;
    let extracted = extract_bases(&BasesConfig {
        game,
        install: PathBuf::from(install),
        spec: PathBuf::from(spec),
        client_build: parse_build(client_build)?,
    })?;
    let upstream_bytes =
        fs::read(upstream_path).map_err(|err| format!("failed to read {upstream_path}: {err}"))?;
    let upstream: Vec<BaseItemDef> = serde_json::from_slice(&upstream_bytes)
        .map_err(|err| format!("invalid upstream bases in {upstream_path}: {err}"))?;
    let report = check_bases_parity(
        game,
        &extracted.bases,
        &upstream,
        Path::new(ledger_dir),
        Some(Path::new(repo_root)),
    )?;
    let summary = json!({
        "game": report.game,
        "table": report.table,
        "extracted_count": report.extracted_count,
        "upstream_count": report.upstream_count,
        "diff_count": report.diffs.len(),
        "ledgered_count": report.ledger.ledgered.len(),
        "new_failure_count": report.ledger.new_failures.len(),
        "stale_count": report.ledger.stale.len(),
        "disallowed_addition_count": report.disallowed_additions.len(),
    });
    let failure = (!report.is_clean()).then(|| report.failure_message());
    Ok((summary, failure))
}
