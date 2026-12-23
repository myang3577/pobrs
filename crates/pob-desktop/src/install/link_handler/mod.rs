//! Makes pobrs the handler of `pob://` and `pob2://` links, so that the links open in pobrs also
//! when upstream Path of Building is installed. A packaged app claims both schemes at its first
//! launch and after each update. The app data folder records the version that last claimed them.
//! A development build does not claim them.

#[cfg(any(target_os = "macos", test))]
mod macos;
#[cfg(any(target_os = "windows", test))]
mod registry;
#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui::{App, AppContext};
use rubigo::Toasts;

use crate::windows::toast_window;

/// The link schemes of upstream Path of Building for `PoE` 1 and `PoE` 2.
pub const SCHEMES: [&str; 2] = ["pob", "pob2"];

/// The file in the app data folder with the app version that last claimed the schemes.
const VERSION_FILE: &str = "link-handler-version";

/// The calls that make the operating system open link schemes with this app.
pub trait SchemeHandlers {
    /// Makes this app the handler of `schemes`. It returns when the system answers.
    ///
    /// # Errors
    ///
    /// Returns why the system did not make this app the handler.
    fn claim(&self, schemes: &[&str]) -> Result<(), String>;
}

/// The handler calls of the current operating system.
#[cfg(target_os = "macos")]
fn system() -> impl SchemeHandlers {
    macos::LaunchServices
}

/// The handler calls of the current operating system.
#[cfg(target_os = "windows")]
fn system() -> impl SchemeHandlers {
    registry::UserClasses
}

/// Linux only runs the CI checks and has no packaged app that claims the schemes.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
struct Unsupported;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl SchemeHandlers for Unsupported {
    fn claim(&self, _schemes: &[&str]) -> Result<(), String> {
        Err("pobrs supports only macOS and Windows".to_owned())
    }
}

/// The handler calls of the current operating system.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn system() -> impl SchemeHandlers {
    Unsupported
}

/// Makes a packaged pobrs the handler of [`SCHEMES`] in the background when the app data folder
/// `data_dir` has no record of this version. A failure shows a toast in the active window.
pub fn claim_schemes(data_dir: PathBuf, cx: &mut App) {
    let claim = cx.background_spawn(async move {
        claim_for_version(
            &data_dir,
            cfg!(packaged_bundle),
            env!("CARGO_PKG_VERSION"),
            &system(),
        )
    });
    cx.spawn(async move |cx| {
        if let Err(error) = claim.await {
            cx.update(|cx| show_failure(&error, cx));
        }
    })
    .detach();
}

/// Claims the schemes with `system` when `packaged` and the app data folder `data_dir` records
/// another `version` or none. It then records `version`, also after a failure, so that the
/// system asks the user only once for each version.
///
/// # Errors
///
/// Returns why the system did not make the app the handler, or why the record cannot be written.
pub fn claim_for_version(
    data_dir: &Path,
    packaged: bool,
    version: &str,
    system: &impl SchemeHandlers,
) -> Result<(), String> {
    let record = data_dir.join(VERSION_FILE);
    let recorded = fs::read_to_string(&record).ok();
    if !needs_claim(packaged, recorded.as_deref(), version) {
        return Ok(());
    }
    let claimed = system.claim(&SCHEMES);
    let written = fs::write(&record, version).map_err(|error| record_error(&record, &error));
    claimed.and(written)
}

/// Whether a `packaged` app of `version` claims the schemes, when the app data folder records
/// the `recorded` version.
fn needs_claim(packaged: bool, recorded: Option<&str>, version: &str) -> bool {
    packaged && recorded.map(str::trim) != Some(version)
}

fn record_error(record: &Path, error: &io::Error) -> String {
    format!("couldn't write {}: {error}", record.display())
}

/// Shows `error` in the active window of the app, or in its first window.
fn show_failure(error: &str, cx: &mut App) {
    if let Some(window) = toast_window(cx) {
        let message = format!(
            "Links may open in another app\nCouldn't register pobrs as the default handler for \
             pob:// and pob2:// links: {error}"
        );
        Toasts::add(window, message, cx);
    }
}
