//! Argument handling of the `pob-parity` binary.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pob_app::PowerStat;
use pob_core::Game;

use crate::bench::{BenchOptions, run_bench};
use crate::synthetic;
use crate::verify::{DiffOptions, VerifyOptions, diff_build, render_markdown, verify_corpus};

const USAGE: &str = "usage: pob-parity verify --corpus <dir> --data <dir>\n\
    pob-parity diff --corpus <dir> --data <dir> --build <path>\n\
    pob-parity bench --corpus <dir> --data <dir> --game <poe1|poe2>\n\
    pob-parity generate-synthetic --out <dir>";

/// Text to print and whether the command succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutcome {
    /// Text for standard output.
    pub text: String,
    /// `false` when the process must exit with a failure code.
    pub success: bool,
}

/// Runs the command line.
///
/// # Errors
///
/// Returns a message for invalid arguments and unreadable inputs or outputs.
pub fn run(args: &[OsString]) -> Result<CliOutcome, String> {
    let Some((command, rest)) = args.split_first() else {
        return Err(USAGE.to_owned());
    };
    let command = command.to_string_lossy();
    let allowed: &[&str] = match &*command {
        "verify" => &["--corpus", "--data"],
        "diff" => &["--corpus", "--data", "--build"],
        "bench" => &["--corpus", "--data", "--game"],
        "generate-synthetic" => &["--out"],
        _ => return Err(USAGE.to_owned()),
    };
    let mut values = std::collections::BTreeMap::new();
    let mut iter = rest.iter();
    while let Some(flag) = iter.next() {
        let name = flag.to_string_lossy();
        if !allowed.contains(&name.as_ref()) || values.contains_key(name.as_ref()) {
            return Err(format!("unknown or repeated argument {name}\n{USAGE}"));
        }
        let value = iter
            .next()
            .ok_or_else(|| format!("missing value for {name}\n{USAGE}"))?;
        if value.to_string_lossy().starts_with("--") {
            return Err(format!("missing value for {name}\n{USAGE}"));
        }
        values.insert(name.into_owned(), value);
    }
    for flag in allowed {
        if !values.contains_key(*flag) {
            return Err(format!("missing {flag}\n{USAGE}"));
        }
    }
    let path = |key: &str| -> PathBuf { PathBuf::from(values[key]) };
    let (text, success) = match &*command {
        "verify" => {
            let report = verify_corpus(&VerifyOptions {
                corpus: path("--corpus"),
                data: path("--data"),
            })?;
            (render_markdown(&report), report.is_clean())
        }
        "diff" => (
            diff_build(&DiffOptions {
                corpus: path("--corpus"),
                data: path("--data"),
                build_id: values["--build"].to_string_lossy().into_owned(),
            })?,
            true,
        ),
        "bench" => {
            let game = match values["--game"].to_str() {
                Some("poe1") => Game::Poe1,
                Some("poe2") => Game::Poe2,
                _ => return Err("invalid --game: expected poe1 or poe2".to_owned()),
            };
            (
                run_bench(&BenchOptions {
                    corpus: path("--corpus"),
                    data: path("--data"),
                    games: vec![game],
                    iterations: 5,
                    sweep_nodes: 50,
                    include_synthetic: false,
                    node_power: true,
                    interactive: true,
                    power_stat: PowerStat::Dps,
                })?,
                true,
            )
        }
        "generate-synthetic" => {
            let out = Path::new(values["--out"]);
            let written = synthetic::write_all(out)?;
            (
                format!(
                    "wrote {} synthetic builds to {}",
                    written.len(),
                    out.display()
                ),
                true,
            )
        }
        _ => unreachable!(),
    };
    Ok(CliOutcome { text, success })
}
