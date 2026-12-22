//! Data parity CLI runners for extracted game tables and passive trees.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use super::parse_build;
use crate::assets::game_files::GameInstall;
use crate::extract::bases::{BasesConfig, extract_bases};
use crate::extract::data_parity::small::{
    check_costs_parity, check_essence_parity, check_flavour_text_parity,
    check_liquid_emotions_parity,
};
use crate::extract::data_parity::tree::check_tree_parity;
use crate::extract::data_parity::{DataParityReport, check_bases_parity};
use crate::extract::flavour_text::extract_flavour_text;
use crate::extract::small::costs::extract_costs;
use crate::extract::small::essence::extract_essence;
use crate::extract::small::liquid_emotions::extract_liquid_emotions;
use crate::extract::stat_descriptions::cli::run_stat_descriptions_parity;
use crate::game_data::BaseItemDef;

/// Runs `data-parity` for bases and returns `(summary_json, Option<failure_message>)`.
///
/// # Errors
///
/// Returns an error if reading game files, upstream JSON, or the ledger fails.
pub fn run_data_parity(game: Game, args: [&str; 5]) -> Result<(Value, Option<String>), String> {
    let [install, client_build, upstream_path, ledger_dir, repo_root] = args;
    let extracted = extract_bases(&BasesConfig {
        game,
        install: GameInstall::vendored(PathBuf::from(install), parse_build(client_build)?),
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
    Ok(parity_summary(&report))
}

pub(in crate::extract) fn parity_summary(report: &DataParityReport) -> (Value, Option<String>) {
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
        "client_data_additions": report.client_data_additions,
    });
    let failure = (!report.is_clean()).then(|| report.failure_message());
    (summary, failure)
}

fn run_small_parity<T: serde::de::DeserializeOwned>(
    game: Game,
    args: [&str; 5],
    extract: impl FnOnce(Game, &GameInstall) -> Result<T, String>,
    check: impl FnOnce(Game, &T, &T, &Path, Option<&Path>) -> Result<DataParityReport, String>,
) -> Result<(Value, Option<String>), String> {
    let [install, client_build, upstream_path, ledger, repo] = args;
    let extracted = extract(
        game,
        &GameInstall::vendored(PathBuf::from(install), parse_build(client_build)?),
    )?;
    let bytes =
        fs::read(upstream_path).map_err(|err| format!("failed to read {upstream_path}: {err}"))?;
    let upstream: T = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid upstream JSON in {upstream_path}: {err}"))?;
    let report = check(
        game,
        &extracted,
        &upstream,
        Path::new(ledger),
        Some(Path::new(repo)),
    )?;
    Ok(parity_summary(&report))
}

/// Dispatches the data parity commands that extract a table from a game install and read
/// `[install, client_build, upstream, ledger, repo]`.
pub(super) fn dispatch_install_parity(
    cmd: &str,
    game: Game,
    args: [&str; 5],
) -> Option<Result<(Value, Option<String>), String>> {
    match cmd {
        "data-parity-stat-descriptions" => {
            let [install, client_build, upstream, ledger, repo] = args;
            Some(
                GameInstall::parse([install, client_build]).and_then(|install| {
                    let report =
                        run_stat_descriptions_parity(game, &install, [upstream, ledger, repo])?;
                    Ok(parity_summary(&report))
                }),
            )
        }
        "data-parity-costs" => Some(run_small_parity(
            game,
            args,
            extract_costs,
            |g, ext, up, ledger, repo| check_costs_parity(g, ext, up, ledger, repo),
        )),
        "data-parity-flavour-text" => Some(run_small_parity(
            game,
            args,
            extract_flavour_text,
            |g, ext, up, ledger, repo| check_flavour_text_parity(g, ext, up, ledger, repo),
        )),
        "data-parity-essence" => Some(run_small_parity(
            game,
            args,
            extract_essence,
            check_essence_parity,
        )),
        "data-parity-liquid-emotions" => Some(run_small_parity(
            game,
            args,
            extract_liquid_emotions,
            check_liquid_emotions_parity,
        )),
        "data-parity-tree" if game == Game::Poe2 => {
            let [install, client_build, upstream, ledger, repo] = args;
            Some(
                GameInstall::parse([install, client_build]).and_then(|install| {
                    let extracted = crate::tree::export::extract_poe2_tree("1_0", "", &install)?;
                    let report = check_tree_parity(
                        &extracted,
                        Path::new(upstream),
                        Path::new(ledger),
                        Some(Path::new(repo)),
                    )?;
                    Ok(parity_summary(&report))
                }),
            )
        }
        _ => None,
    }
}
