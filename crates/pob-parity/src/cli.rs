//! Argument handling of the `pob-parity` binary.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;

use crate::synthetic;
use crate::verify::{DiffOptions, VerifyOptions, diff_build, render_markdown, verify_corpus};
use crate::{GoldenSnapshot, ParityTolerance, build_scorecard, compare_snapshot, supports_game};

const USAGE: &str = "usage: pob-parity [self-check <golden.json> | generate-synthetic --out <dir> \
    | verify --corpus <dir> \
    --data <dir> [--game poe1|poe2|all] [--include-synthetic] [--json <file>] \
    [--markdown <file>] [--fail-under <percent>] \
    | diff --corpus <dir> --data <dir> --build <build_id> [--game poe1|poe2] [--filter <substring>] [--synthetic]]";

/// Text to print and whether the command succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutcome {
    /// Text for standard output.
    pub text: String,
    /// `false` when the process must exit with a failure code.
    pub success: bool,
}

impl CliOutcome {
    fn ok(text: String) -> Self {
        Self {
            text,
            success: true,
        }
    }
}

/// Runs the command line.
///
/// # Errors
///
/// Returns a message for invalid arguments and unreadable inputs or outputs.
pub fn run(args: &[OsString]) -> Result<CliOutcome, String> {
    match args {
        [] => {
            let poe1 = supports_game(Game::Poe1);
            let poe2 = supports_game(Game::Poe2);
            Ok(CliOutcome::ok(format!(
                "pob-parity ready (poe1={poe1}, poe2={poe2})"
            )))
        }
        [cmd, path] if cmd == "self-check" => run_self_check(Path::new(path)).map(CliOutcome::ok),
        [cmd, rest @ ..] if cmd == "verify" => run_verify(rest),
        [cmd, rest @ ..] if cmd == "diff" => run_diff(rest),
        [cmd, flag, dir] if cmd == "generate-synthetic" && flag == "--out" => {
            run_generate_synthetic(Path::new(dir)).map(CliOutcome::ok)
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn run_generate_synthetic(out: &Path) -> Result<String, String> {
    let written = synthetic::write_all(out)?;
    Ok(format!(
        "wrote {} synthetic builds to {}",
        written.len(),
        out.display()
    ))
}

fn run_self_check(path: &Path) -> Result<String, String> {
    let golden = GoldenSnapshot::from_path(path)?;
    let report = compare_snapshot(&golden, &golden.output, ParityTolerance::default());
    let scorecard = build_scorecard(vec![report]);
    serde_json::to_string_pretty(&scorecard)
        .map_err(|err| format!("failed to serialize scorecard: {err}"))
}

/// Parsed arguments of `verify`.
struct VerifyArgs {
    options: VerifyOptions,
    json: Option<PathBuf>,
    markdown: Option<PathBuf>,
    fail_under: Option<f64>,
}

/// Returns the value that follows `flag`.
fn next_value<'a>(
    iter: &mut std::slice::Iter<'a, OsString>,
    flag: &OsString,
) -> Result<&'a OsString, String> {
    iter.next()
        .ok_or_else(|| format!("missing value for {}\n{USAGE}", flag.to_string_lossy()))
}

/// Stores the value of `--corpus` or `--data`. Returns `false` for any other flag.
fn set_path_flag(
    flag: &OsString,
    value: &OsString,
    corpus: &mut Option<PathBuf>,
    data: &mut Option<PathBuf>,
) -> bool {
    match flag.to_str() {
        Some("--corpus") => *corpus = Some(PathBuf::from(value)),
        Some("--data") => *data = Some(PathBuf::from(value)),
        _ => return false,
    }
    true
}

fn parse_games(value: &str) -> Result<Vec<Game>, String> {
    if value == "all" {
        return Ok(vec![Game::Poe1, Game::Poe2]);
    }
    value
        .parse::<Game>()
        .map(|game| vec![game])
        .map_err(|err| err.to_string())
}

fn parse_fail_under(text: &str) -> Result<f64, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("invalid --fail-under value '{text}'"))?;
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(format!(
            "invalid --fail-under value '{text}': expected a finite number in 0..=100"
        ));
    }
    Ok(value)
}

fn parse_verify_args(args: &[OsString]) -> Result<VerifyArgs, String> {
    let mut corpus = None;
    let mut data = None;
    let mut games = vec![Game::Poe1, Game::Poe2];
    let mut include_synthetic = false;
    let (mut json, mut markdown, mut fail_under) = (None, None, None);
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if flag == "--include-synthetic" {
            include_synthetic = true;
            continue;
        }
        let value = next_value(&mut iter, flag)?;
        if set_path_flag(flag, value, &mut corpus, &mut data) {
            continue;
        }
        match flag.to_str() {
            Some("--json") => json = Some(PathBuf::from(value)),
            Some("--markdown") => markdown = Some(PathBuf::from(value)),
            Some("--game") => games = parse_games(&value.to_string_lossy())?,
            Some("--fail-under") => fail_under = Some(parse_fail_under(&value.to_string_lossy())?),
            _ => {
                return Err(format!(
                    "unknown argument {}\n{USAGE}",
                    flag.to_string_lossy()
                ));
            }
        }
    }
    let options = VerifyOptions {
        corpus: corpus.ok_or_else(|| format!("missing --corpus\n{USAGE}"))?,
        data: data.ok_or_else(|| format!("missing --data\n{USAGE}"))?,
        games,
        include_synthetic,
        tolerance: ParityTolerance::default(),
    };
    Ok(VerifyArgs {
        options,
        json,
        markdown,
        fail_under,
    })
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|err| format!("failed to write {}: {err}", path.display()))
}

fn run_verify(args: &[OsString]) -> Result<CliOutcome, String> {
    let args = parse_verify_args(args)?;
    let report = verify_corpus(&args.options)?;
    let markdown = render_markdown(&report);
    if let Some(path) = &args.json {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|err| format!("failed to serialize report: {err}"))?;
        write_file(path, &format!("{json}\n"))?;
    }
    if let Some(path) = &args.markdown {
        write_file(path, &markdown)?;
    }
    let coverage = report.mean_coverage_percent();
    let meets_threshold = args.fail_under.is_none_or(|min| coverage >= min);
    Ok(CliOutcome {
        text: markdown,
        success: report.is_clean() && meets_threshold,
    })
}

fn parse_diff_args(args: &[OsString]) -> Result<DiffOptions, String> {
    let (mut corpus, mut data, mut build_id, mut filter, mut game) = (None, None, None, None, None);
    let mut synthetic = false;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if flag == "--synthetic" {
            synthetic = true;
            continue;
        }
        let value = next_value(&mut iter, flag)?;
        if set_path_flag(flag, value, &mut corpus, &mut data) {
            continue;
        }
        match flag.to_str() {
            Some("--build") => build_id = Some(value.to_string_lossy().into_owned()),
            Some("--filter") => filter = Some(value.to_string_lossy().into_owned()),
            Some("--game") => {
                game = Some(
                    value
                        .to_string_lossy()
                        .parse::<Game>()
                        .map_err(|err| err.to_string())?,
                );
            }
            _ => {
                return Err(format!(
                    "unknown argument {}\n{USAGE}",
                    flag.to_string_lossy()
                ));
            }
        }
    }
    Ok(DiffOptions {
        corpus: corpus.ok_or_else(|| format!("missing --corpus\n{USAGE}"))?,
        data: data.ok_or_else(|| format!("missing --data\n{USAGE}"))?,
        build_id: build_id.ok_or_else(|| format!("missing --build\n{USAGE}"))?,
        filter,
        game,
        synthetic,
    })
}

fn run_diff(args: &[OsString]) -> Result<CliOutcome, String> {
    diff_build(&parse_diff_args(args)?).map(CliOutcome::ok)
}
