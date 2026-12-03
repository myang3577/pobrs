//! Entry point for the `pobrs` Tauri desktop application.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write as _;
use std::process::ExitCode;

fn main() -> ExitCode {
    if let Err(err) = pobrs_desktop_lib::run() {
        let _ = writeln!(std::io::stderr().lock(), "pobrs desktop error: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
