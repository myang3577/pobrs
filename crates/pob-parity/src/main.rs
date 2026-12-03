//! Command-line entry point for `pob-parity`.

use std::env;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

use pob_core::Game;
use pob_parity::{
    GoldenSnapshot, ParityTolerance, build_scorecard, compare_snapshot, supports_game,
};

fn run_self_check(path: &Path) -> Result<String, String> {
    let golden = GoldenSnapshot::from_path(path)?;
    let report = compare_snapshot(&golden, &golden.output, ParityTolerance::default());
    let scorecard = build_scorecard(vec![report]);
    serde_json::to_string_pretty(&scorecard)
        .map_err(|err| format!("failed to serialize scorecard: {err}"))
}

fn run_cli(args: &[std::ffi::OsString]) -> Result<String, String> {
    match args {
        [] => {
            let poe1 = supports_game(Game::Poe1);
            let poe2 = supports_game(Game::Poe2);
            Ok(format!("pob-parity ready (poe1={poe1}, poe2={poe2})"))
        }
        [cmd, path] if cmd == "self-check" => run_self_check(Path::new(path)),
        _ => Err("usage: pob-parity [self-check <golden.json>]".to_owned()),
    }
}

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = env::args_os().skip(1).collect();
    match run_cli(&args) {
        Ok(output) => {
            if writeln!(std::io::stdout().lock(), "{output}").is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = writeln!(std::io::stderr().lock(), "pob-parity error: {err}");
            ExitCode::FAILURE
        }
    }
}
