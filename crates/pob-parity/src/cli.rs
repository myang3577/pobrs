//! Argument handling of the `pob-parity` binary.

use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pob_app::GameBundle;
use pob_core::Game;

use crate::bench::{BenchOptions, run_bench};
use crate::build_planner_fixture::{FixtureOptions, write_fixture};
use crate::check::{CheckOptions, check};
use crate::matrix::{list_gaps, write_ledger};
use crate::synthetic;
use crate::verify::{DiffOptions, VerifyOptions, diff_build, render_markdown, verify_corpus};

const USAGE: &str = "usage: pob-parity verify --corpus <dir> --data <dir> --ledger <dir>\n\
    pob-parity check --repository <dir> --corpus <dir> --data <dir>\n\
    pob-parity diff --corpus <dir> --data <dir> --build <build path or case ID>\n\
    pob-parity gaps --corpus <dir> --data <dir> --game <poe1|poe2>\n\
    pob-parity write-ledger --corpus <dir> --data <dir> --ledger <dir>\n\
    pob-parity bench --corpus <dir> --data <dir> --game <poe1|poe2>\n\
    pob-parity generate-synthetic --out <dir>\n\
    pob-parity build-planner-fixture --data <dir> --build <xml> --out <dir>";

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

fn load_bundle(game: Game, data: &Path) -> Result<GameBundle, String> {
    GameBundle::load_from_dir(game, data).map_err(|err| err.to_string())
}

fn planner_fixture(path: &dyn Fn(&str) -> PathBuf) -> Result<String, String> {
    write_fixture(&FixtureOptions {
        data: &path("--data"),
        build: &path("--build"),
        out: &path("--out"),
    })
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
        "generate-synthetic" => &["--out"],
        "build-planner-fixture" => &["--data", "--build", "--out"],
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
            let mut text = String::new();
            for game in [Game::Poe1, Game::Poe2] {
                let bundle = load_bundle(game, &path("--data"))?;
                let count = write_ledger(&path("--corpus"), &path("--ledger"), &bundle)?;
                let _ = writeln!(text, "{game}: {count} entries");
            }
            (text, true)
        }
        "gaps" => {
            let bundle = load_bundle(parse_game(values["--game"])?, &path("--data"))?;
            (list_gaps(&path("--corpus"), &bundle)?, true)
        }
        "bench" => (
            run_bench(&BenchOptions {
                corpus: path("--corpus"),
                data: path("--data"),
                game: parse_game(values["--game"])?,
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
        "build-planner-fixture" => (planner_fixture(&path)?, true),
        _ => unreachable!(),
    };
    Ok(CliOutcome { text, success })
}
