//! Hands the Windows update to the NSIS installer of the release.

use std::path::Path;
use std::process::Command;

/// The installer options: `/P` shows only a progress bar, `/R` starts pobrs when it is done, and
/// `/NS` does not create the shortcuts again.
const INSTALLER_ARGS: [&str; 3] = ["/P", "/R", "/NS"];

/// The command that runs the staged installer `setup`. The app must quit after it starts, because
/// the installer replaces the running executable.
pub(super) fn installer_command(setup: &Path) -> Command {
    let mut command = Command::new(setup);
    command.args(INSTALLER_ARGS);
    command
}
