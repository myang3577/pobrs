//! CLI dispatch for `export-trade`, `data-parity-trade`, and `compare-json`.

use std::path::Path;

use serde_json::Value;

use super::json_compare::compare_json_files;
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

/// Dispatches trade export, trade data parity, and reusable JSON comparison commands.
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
            Some(parse_game(game).and_then(|game| {
                let report = check_trade_parity(
                    game,
                    &read_trade_export(Path::new(extracted))?,
                    &read_trade_export(Path::new(upstream))?,
                    Path::new(ledger),
                    Some(Path::new(repo)),
                )?;
                Ok(parity_summary(&report))
            }))
        }
        [cmd, left, right] if cmd == "compare-json" => Some(
            compare_json_files(Path::new(left), Path::new(right)).and_then(|report| {
                let failure = (!report.equal).then(|| {
                    format!(
                        "JSON differs at {} path(s) between {left} and {right}",
                        report.diff_count
                    )
                });
                let value = serde_json::to_value(&report)
                    .map_err(|err| format!("failed to encode compare report: {err}"))?;
                Ok((value, failure))
            }),
        ),
        _ => None,
    }
}
