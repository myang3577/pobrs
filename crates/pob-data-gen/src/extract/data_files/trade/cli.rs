//! CLI dispatch for `export-trade` and `data-parity-trade`.

use std::path::Path;

use serde_json::Value;

use super::{StatsSource, export_trade};
use crate::extract::cli::{parity_summary, parse_game};
use crate::extract::data_parity::trade::{check_trade_parity, read_trade_export};

fn run_export_trade(
    game: &str,
    paths: [&str; 4],
    source: StatsSource<'_>,
) -> Result<(Value, Option<String>), String> {
    let [pins, data_src, install, out] = paths;
    let summary = export_trade(
        parse_game(game)?,
        Path::new(pins),
        Path::new(data_src),
        Path::new(install),
        Path::new(out),
        source,
    )?;
    let value =
        serde_json::to_value(&summary).map_err(|err| format!("failed to encode summary: {err}"))?;
    Ok((value, None))
}

fn run_trade_parity(game: &str, paths: [&str; 4]) -> Result<(Value, Option<String>), String> {
    let [extracted, upstream, ledger, repo] = paths;
    let game = parse_game(game)?;
    let extracted_data = read_trade_export(Path::new(extracted))?;
    let upstream_data = read_trade_export(Path::new(upstream))?;
    let report = check_trade_parity(
        game,
        &extracted_data,
        &upstream_data,
        Path::new(ledger),
        Some(Path::new(repo)),
    )?;
    Ok(parity_summary(&report))
}

/// Dispatches trade export and trade data parity commands.
pub(in crate::extract) fn dispatch_trade_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, pins, data_src, install, out] if cmd == "export-trade" => Some(
            run_export_trade(game, [pins, data_src, install, out], StatsSource::Live),
        ),
        [cmd, game, pins, data_src, install, out, flag, stats_file]
            if cmd == "export-trade" && flag == "--stats-file" =>
        {
            Some(run_export_trade(
                game,
                [pins, data_src, install, out],
                StatsSource::File(Path::new(stats_file)),
            ))
        }
        [cmd, game, extracted, upstream, ledger, repo] if cmd == "data-parity-trade" => {
            Some(run_trade_parity(game, [extracted, upstream, ledger, repo]))
        }
        _ => None,
    }
}
