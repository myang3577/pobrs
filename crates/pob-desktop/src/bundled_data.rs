//! Resolve the bundled game data directory for `pobrs`.
//!
//! Non-packaged builds always load game data from the repository `data/` directory. Packaged
//! builds (`cfg(packaged_bundle)`, set by `build.rs` when `CARGO_PACKAGER_FORMATS` is non-empty)
//! always load game data from the platform resource directory via [`pob_workbench::bundled_data`].

use std::ffi::OsStr;
use std::fmt::Display;
use std::path::{Path, PathBuf};

use pob_workbench::WorkbenchError;
use pob_workbench::bundled_data::{development_data_dir, resource_data_dir};

const BINARY_NAME: &str = "pobrs";

/// Target desktop platform packaging layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS `.app` bundle (`Contents/Resources/data`).
    MacOs,
    /// Windows installer directory (`<install_dir>/data`).
    Windows,
    /// Linux `.deb` or `.AppImage` layout (`<prefix>/lib/pobrs/data`).
    Linux,
}

impl Platform {
    /// Returns the packaging layout of the current target operating system.
    #[must_use]
    pub const fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Self::Linux
        }
    }
}

/// Resolves the bundled game data directory for the running executable.
///
/// # Errors
///
/// Returns [`WorkbenchError::ResourceDirectory`] when a packaged build cannot locate its
/// executable path or is not running inside the expected platform bundle layout.
pub fn dir() -> Result<PathBuf, WorkbenchError> {
    resolve(
        Platform::current(),
        cfg!(packaged_bundle),
        std::env::current_exe,
    )
}

fn resolve<E: Display>(
    platform: Platform,
    packaged: bool,
    current_exe: impl FnOnce() -> Result<PathBuf, E>,
) -> Result<PathBuf, WorkbenchError> {
    if !packaged {
        return Ok(development_data_dir());
    }

    let exe = current_exe().map_err(|err| WorkbenchError::ResourceDirectory(err.to_string()))?;
    let resource_dir = match platform {
        Platform::MacOs => macos_bundle_resource_dir(&exe).ok_or_else(|| {
            WorkbenchError::ResourceDirectory(format!(
                "packaged macOS executable is not inside Contents/MacOS: {}",
                exe.display()
            ))
        })?,
        Platform::Linux => linux_bundle_resource_dir(&exe).ok_or_else(|| {
            WorkbenchError::ResourceDirectory(format!(
                "packaged Linux executable is not inside <prefix>/bin: {}",
                exe.display()
            ))
        })?,
        Platform::Windows => exe
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .ok_or_else(|| {
                WorkbenchError::ResourceDirectory(format!(
                    "packaged Windows executable has no parent directory: {}",
                    exe.display()
                ))
            })?,
    };
    Ok(resource_data_dir(&resource_dir))
}

/// Returns `<App>.app/Contents/Resources` when `exe` is inside a macOS application bundle.
fn macos_bundle_resource_dir(exe: &Path) -> Option<PathBuf> {
    let macos_dir = exe.parent()?;
    if macos_dir.file_name() != Some(OsStr::new("MacOS")) {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name() != Some(OsStr::new("Contents")) {
        return None;
    }
    Some(contents_dir.join("Resources"))
}

/// Returns `<prefix>/lib/pobrs` when `exe` is installed under `<prefix>/bin/`.
fn linux_bundle_resource_dir(exe: &Path) -> Option<PathBuf> {
    let bin_dir = exe.parent()?;
    if bin_dir.file_name() != Some(OsStr::new("bin")) {
        return None;
    }
    let prefix = bin_dir.parent()?;
    Some(prefix.join("lib").join(BINARY_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve_packaged(platform: Platform, exe: &str) -> Result<PathBuf, WorkbenchError> {
        resolve(platform, true, || Ok::<_, &str>(PathBuf::from(exe)))
    }

    #[test]
    fn non_packaged_builds_use_development_data_dir_without_looking_up_executable()
    -> Result<(), WorkbenchError> {
        for platform in [Platform::MacOs, Platform::Linux, Platform::Windows] {
            let mut called = false;
            let dir = resolve(platform, false, || {
                called = true;
                Err("unused")
            })?;
            assert_eq!(dir, development_data_dir());
            assert!(!called);
        }
        Ok(())
    }

    #[test]
    fn packaged_macos_app_bundle_resolves_contents_resources_data() -> Result<(), WorkbenchError> {
        let dir = resolve_packaged(
            Platform::MacOs,
            "/Applications/pobrs.app/Contents/MacOS/pobrs",
        )?;
        assert_eq!(
            dir,
            PathBuf::from("/Applications/pobrs.app/Contents/Resources/data")
        );
        Ok(())
    }

    #[test]
    fn packaged_macos_unexpected_layout_returns_error() {
        let result = resolve_packaged(Platform::MacOs, "/work/pobrs/target/release/pobrs");
        assert!(matches!(result, Err(WorkbenchError::ResourceDirectory(_))));
    }

    #[test]
    fn packaged_linux_deb_install_resolves_usr_lib_data() -> Result<(), WorkbenchError> {
        let dir = resolve_packaged(Platform::Linux, "/usr/bin/pobrs")?;
        assert_eq!(dir, PathBuf::from("/usr/lib/pobrs/data"));
        Ok(())
    }

    #[test]
    fn packaged_linux_appimage_resolves_mount_usr_lib_data() -> Result<(), WorkbenchError> {
        let dir = resolve_packaged(Platform::Linux, "/tmp/.mount_pobrs123456/usr/bin/pobrs")?;
        assert_eq!(
            dir,
            PathBuf::from("/tmp/.mount_pobrs123456/usr/lib/pobrs/data")
        );
        Ok(())
    }

    #[test]
    fn packaged_linux_unexpected_layout_returns_error() {
        let result = resolve_packaged(Platform::Linux, "/work/pobrs/target/release/pobrs");
        assert!(matches!(result, Err(WorkbenchError::ResourceDirectory(_))));
    }

    #[test]
    fn packaged_windows_install_dir_resolves_adjacent_data_dir() -> Result<(), WorkbenchError> {
        let dir = resolve_packaged(
            Platform::Windows,
            "/Users/exile/AppData/Local/pobrs/pobrs.exe",
        )?;
        assert_eq!(dir, PathBuf::from("/Users/exile/AppData/Local/pobrs/data"));
        Ok(())
    }

    #[test]
    fn packaged_windows_missing_parent_returns_error() {
        let root_result = resolve_packaged(Platform::Windows, "/");
        assert!(matches!(
            root_result,
            Err(WorkbenchError::ResourceDirectory(_))
        ));

        let bare_result = resolve_packaged(Platform::Windows, "pobrs.exe");
        assert!(matches!(
            bare_result,
            Err(WorkbenchError::ResourceDirectory(_))
        ));
    }

    #[test]
    fn packaged_build_reports_current_exe_lookup_failure() {
        let result = resolve(Platform::MacOs, true, || Err("unknown path"));
        assert!(matches!(
            result,
            Err(WorkbenchError::ResourceDirectory(ref reason)) if reason == "unknown path"
        ));
    }

    #[test]
    fn dir_matches_packaged_bundle_cfg() -> Result<(), WorkbenchError> {
        #[cfg(not(packaged_bundle))]
        {
            assert_eq!(dir()?, development_data_dir());
            Ok(())
        }
        #[cfg(all(packaged_bundle, not(target_os = "windows")))]
        {
            assert!(matches!(dir(), Err(WorkbenchError::ResourceDirectory(_))));
            Ok(())
        }
        #[cfg(all(packaged_bundle, target_os = "windows"))]
        {
            let expected = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(resource_data_dir));
            assert_eq!(dir().ok(), expected);
            Ok(())
        }
    }
}
