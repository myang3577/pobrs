//! Command-line entry point for `pob-parity`.

use std::env;
use std::io::Write as _;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = env::args_os().skip(1).collect();
    match pob_parity::cli::run(&args) {
        Ok(outcome) => {
            if writeln!(std::io::stdout().lock(), "{}", outcome.text).is_err() || !outcome.success {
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
