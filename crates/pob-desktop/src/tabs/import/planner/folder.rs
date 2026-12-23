//! Opens a folder in the file manager of the system.

use std::io;
use std::process::Command;

/// The program that opens a folder.
#[cfg(target_os = "macos")]
const OPENER: &str = "open";
/// The program that opens a folder.
#[cfg(target_os = "windows")]
const OPENER: &str = "explorer";
/// The program that opens a folder.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const OPENER: &str = "xdg-open";

/// Opens `dir` in the file manager.
pub(super) fn open(dir: &str) -> io::Result<()> {
    Command::new(OPENER).arg(dir).spawn().map(|_| ())
}
