//! Read the user's number settings through the host platform.

use crate::NumberLocale;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

pub(super) fn number_locale() -> NumberLocale {
    #[cfg(target_os = "macos")]
    let locale = macos::number_locale();
    #[cfg(windows)]
    let locale = windows::number_locale().unwrap_or_default();
    // Linux only runs the CI checks.
    #[cfg(not(any(target_os = "macos", windows)))]
    let locale = NumberLocale::default();
    locale
}
