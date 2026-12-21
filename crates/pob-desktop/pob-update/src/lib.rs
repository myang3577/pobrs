//! Windows restart swap helper (`pobrs-update.exe`) for `pobrs` self-updates.
//!
//! At Restart to Update, `pobrs.exe` launches this helper from `<install_dir>/.update/<version>/`
//! and exits. The helper derives `<install_dir>/.update/<version>/` from `--install-dir` and
//! `--version`, waits for `pobrs.exe` to exit, renames each staged item (`data/` when staged,
//! `pobrs-update.exe`, then `pobrs.exe` last) into place while moving the replaced copies to
//! `<install_dir>/.update/old/`, rolls back on any failure, updates the Windows Uninstall
//! `DisplayVersion` registry value, and starts `pobrs.exe` without arguments.

pub mod args;
pub mod ops;
pub mod swap;

#[cfg(test)]
mod tests;

use std::ffi::OsString;

use args::parse_args;
use ops::SystemOps;
use swap::{SwapOutcome, SwapTiming};

/// Parses `args` and runs the update swap using the real operating system.
///
/// # Errors
///
/// Returns an error message when argument parsing or the swap fails.
pub fn run_cli<I>(args: I) -> Result<SwapOutcome, String>
where
    I: IntoIterator<Item = OsString>,
{
    let config = parse_args(args).map_err(|err| err.to_string())?;
    swap::run(&config, &SystemOps, SwapTiming::default()).map_err(|err| err.to_string())
}
