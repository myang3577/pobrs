//! Linux: the `xdg-mime` default of the `x-scheme-handler` MIME type of each scheme.

use std::process::Command;

/// The desktop file that the Linux packages install.
const DESKTOP_FILE: &str = "pobrs.desktop";

/// Makes `pobrs.desktop` the default of each scheme with `xdg-mime`.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) struct XdgMime;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl super::SchemeHandlers for XdgMime {
    fn claim(&self, schemes: &[&str]) -> Result<(), String> {
        let output = default_command(schemes)
            .output()
            .map_err(|error| format!("xdg-mime does not start: {error}"))?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!(
            "xdg-mime failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// The `xdg-mime default` command that makes `pobrs.desktop` the handler of `schemes`.
pub(super) fn default_command(schemes: &[&str]) -> Command {
    let mut command = Command::new("xdg-mime");
    command.arg("default").arg(DESKTOP_FILE);
    command.args(
        schemes
            .iter()
            .map(|scheme| format!("x-scheme-handler/{scheme}")),
    );
    command
}
