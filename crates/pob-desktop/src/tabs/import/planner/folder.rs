//! Opens a folder in the file manager of the system.

use std::io;
use std::process::Command;

/// The program that opens a folder.
const OPENER: &str = if cfg!(target_os = "macos") {
    "open"
} else if cfg!(target_os = "windows") {
    "explorer"
} else {
    "xdg-open"
};

/// Opens `dir` in the file manager.
pub(super) fn open(dir: &str) -> io::Result<()> {
    Command::new(OPENER).arg(dir).spawn().map(|_| ())
}
