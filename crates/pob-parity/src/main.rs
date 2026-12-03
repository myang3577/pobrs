//! Command-line entry point for `pob-parity`.

use std::io::Write as _;
use std::process::ExitCode;

use pob_core::Game;
use pob_parity::supports_game;

fn main() -> ExitCode {
    let poe1 = supports_game(Game::Poe1);
    let poe2 = supports_game(Game::Poe2);
    let mut out = std::io::stdout().lock();
    if writeln!(out, "pob-parity ready (poe1={poe1}, poe2={poe2})").is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
