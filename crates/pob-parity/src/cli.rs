//! Argument handling of the `pob-parity` binary.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pob_build::GameData;
use pob_core::Game;

use crate::bench::{BenchOptions, run_bench};
use crate::check::{CheckOptions, check};
use crate::matrix::list_gaps;
use crate::patch_report::{PatchReportOptions, patch_report};
use crate::synthetic;
use crate::verify::{
    DiffOptions, VerifyOptions, diff_build, render_markdown, verify_corpus, write_ledger,
};

const USAGE: &str = "usage: pob-parity verify --corpus <dir> --data <dir> --ledger <dir>\n\
    pob-parity check --repository <dir> --corpus <dir> --data <dir>\n\
    pob-parity diff --corpus <dir> --data <dir> --build <build path or case ID>\n\
    pob-parity gaps --corpus <dir> --data <dir> --game <poe1|poe2>\n\
    pob-parity write-ledger --corpus <dir> --data <dir> --ledger <dir>\n\
    pob-parity bench --corpus <dir> --data <dir> --game <poe1|poe2>\n\
    pob-parity patch-report --game <poe1|poe2> --old <dir> --new <dir>\n\
    pob-parity generate-synthetic --out <dir>";

/// Text to print and whether the command succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutcome {
    /// Text for standard output.
    pub text: String,
    /// `false` when the process must exit with a failure code.
    pub success: bool,
}

fn parse_game(value: &OsStr) -> Result<Game, String> {
    match value.to_str() {
        Some("poe1") => Ok(Game::Poe1),
        Some("poe2") => Ok(Game::Poe2),
        _ => Err("invalid --game: expected poe1 or poe2".to_owned()),
    }
}

fn load_game_data(game: Game, data: &Path) -> Result<GameData, String> {
    GameData::load_from_dir(game, data).map_err(|err| err.to_string())
}

/// Reads the values of the flags in `allowed`. Each flag is required.
fn parse_flags<'a>(
    args: &'a [OsString],
    allowed: &[&str],
) -> Result<BTreeMap<String, &'a OsString>, String> {
    let mut values = BTreeMap::new();
    let mut iter = args.iter();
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
    Ok(values)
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
        "verify" | "write-ledger" => &["--corpus", "--data", "--ledger"],
        "check" => &["--repository", "--corpus", "--data"],
        "diff" => &["--corpus", "--data", "--build"],
        "bench" | "gaps" => &["--corpus", "--data", "--game"],
        "patch-report" => &["--game", "--old", "--new"],
        "generate-synthetic" => &["--out"],
        _ => return Err(USAGE.to_owned()),
    };
    let values = parse_flags(rest, allowed)?;
    let path = |key: &str| -> PathBuf { PathBuf::from(values[key]) };
    let (text, success) = match &*command {
        "verify" => {
            let report = verify_corpus(&VerifyOptions {
                corpus: path("--corpus"),
                data: path("--data"),
                ledger: path("--ledger"),
            })?;
            (render_markdown(&report), report.is_clean())
        }
        "check" => {
            return check(&CheckOptions {
                repository: path("--repository"),
                corpus: path("--corpus"),
                data: path("--data"),
            });
        }
        "diff" => (
            diff_build(&DiffOptions {
                corpus: path("--corpus"),
                data: path("--data"),
                build_id: values["--build"].to_string_lossy().into_owned(),
            })?,
            true,
        ),
        "write-ledger" => {
            let counts = write_ledger(&VerifyOptions {
                corpus: path("--corpus"),
                data: path("--data"),
                ledger: path("--ledger"),
            })?;
            let mut text = String::new();
            for (game, count) in counts {
                let _ = writeln!(text, "{game}: {count} entries");
            }
            (text, true)
        }
        "gaps" => {
            let game_data = load_game_data(parse_game(values["--game"])?, &path("--data"))?;
            (list_gaps(&path("--corpus"), &game_data)?, true)
        }
        "bench" => (
            run_bench(&BenchOptions {
                corpus: path("--corpus"),
                data: path("--data"),
                game: parse_game(values["--game"])?,
            })?,
            true,
        ),
        "patch-report" => (
            patch_report(&PatchReportOptions {
                game: parse_game(values["--game"])?,
                old: path("--old"),
                new: path("--new"),
            })?,
            true,
        ),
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
