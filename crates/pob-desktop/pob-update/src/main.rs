//! Entry point for `pobrs-update.exe`, the Windows restart swap helper.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    match pob_update::run_cli(std::env::args_os().skip(1)) {
        Ok(outcome) => {
            if let Some(warning) = outcome.registry_warning {
                let _ = writeln!(
                    io::stderr(),
                    "pobrs-update: updated files but could not update DisplayVersion: {warning}"
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = writeln!(io::stderr(), "pobrs-update: {err}");
            ExitCode::FAILURE
        }
    }
}
