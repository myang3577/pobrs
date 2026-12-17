//! Resolve the bundled game data directory for `pobrs`.
//!
//! Development runs load game data from the repository `data/` directory. Packaged release builds
//! load game data from the platform resource directory via [`pob_workbench::bundled_data`].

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
    /// Linux `.deb` or `.AppImage` layout (`usr/lib/pobrs/data`).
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
/// Returns [`WorkbenchError::ResourceDirectory`] when a release build cannot locate its executable
/// path or platform resource directory.
pub fn dir() -> Result<PathBuf, WorkbenchError> {
    let appdir = std::env::var_os("APPDIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    resolve(
        Platform::current(),
        cfg!(debug_assertions),
        std::env::current_exe,
        appdir.as_deref(),
        Path::is_dir,
    )
}

fn resolve<E: Display>(
    platform: Platform,
    debug_build: bool,
    current_exe: impl FnOnce() -> Result<PathBuf, E>,
    appdir: Option<&Path>,
    dir_exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf, WorkbenchError> {
    if debug_build {
        return Ok(development_data_dir());
    }

    if platform == Platform::Linux
        && let Some(root) = appdir
    {
        return Ok(resource_data_dir(&linux_prefix_resource_dir(
            &root.join("usr"),
        )));
    }

    let exe = current_exe().map_err(|err| WorkbenchError::ResourceDirectory(err.to_string()))?;
    match platform {
        Platform::MacOs => Ok(macos_bundle_resource_dir(&exe)
            .map_or_else(development_data_dir, |dir| resource_data_dir(&dir))),
        Platform::Linux => Ok(linux_bundle_resource_dir(&exe)
            .map_or_else(development_data_dir, |dir| resource_data_dir(&dir))),
        Platform::Windows => {
            let exe_dir = exe.parent().ok_or_else(|| {
                WorkbenchError::ResourceDirectory(format!(
                    "executable has no parent directory: {}",
                    exe.display()
                ))
            })?;
            let bundled = resource_data_dir(exe_dir);
            if dir_exists(&bundled) || !is_cargo_target_profile_dir(exe_dir) {
                Ok(bundled)
            } else {
                Ok(development_data_dir())
            }
        }
    }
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
    Some(linux_prefix_resource_dir(prefix))
}

fn linux_prefix_resource_dir(prefix: &Path) -> PathBuf {
    prefix.join("lib").join(BINARY_NAME)
}

/// Returns `true` when `dir` is a Cargo target profile output directory (`target/<profile>` or
/// `target/<triple>/<profile>`).
fn is_cargo_target_profile_dir(dir: &Path) -> bool {
    let Some(profile) = dir.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    if !matches!(profile, "debug" | "release" | "parity") {
        return false;
    }
    let Some(parent) = dir.parent() else {
        return false;
    };
    parent.file_name() == Some(OsStr::new("target"))
        || parent
            .parent()
            .is_some_and(|grandparent| grandparent.file_name() == Some(OsStr::new("target")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve_release(platform: Platform, exe: &str) -> Result<PathBuf, WorkbenchError> {
        resolve(
            platform,
            false,
            || Ok::<_, &str>(PathBuf::from(exe)),
            None,
            |_| false,
        )
    }

    #[test]
    fn debug_build_uses_development_data_dir_without_looking_up_executable()
    -> Result<(), WorkbenchError> {
        let mut called = false;
        let dir = resolve(
            Platform::MacOs,
            true,
            || {
                called = true;
                Err("unused")
            },
            None,
            |_| false,
        )?;
        assert_eq!(dir, development_data_dir());
        assert!(!called);
        Ok(())
    }

    #[test]
    fn macos_app_bundle_resolves_contents_resources_data() -> Result<(), WorkbenchError> {
        let dir = resolve_release(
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
    fn macos_release_dev_build_uses_development_data_dir() -> Result<(), WorkbenchError> {
        let dir = resolve_release(Platform::MacOs, "/work/pobrs/target/release/pobrs")?;
        assert_eq!(dir, development_data_dir());
        Ok(())
    }

    #[test]
    fn windows_install_dir_resolves_adjacent_data_dir() -> Result<(), WorkbenchError> {
        let dir = resolve(
            Platform::Windows,
            false,
            || Ok::<_, &str>(PathBuf::from("/Users/exile/AppData/Local/pobrs/pobrs.exe")),
            None,
            |path| path == Path::new("/Users/exile/AppData/Local/pobrs/data"),
        )?;
        assert_eq!(dir, PathBuf::from("/Users/exile/AppData/Local/pobrs/data"));
        Ok(())
    }

    #[test]
    fn windows_install_dir_keeps_adjacent_data_dir_when_missing() -> Result<(), WorkbenchError> {
        let dir = resolve_release(Platform::Windows, "/Program Files/pobrs/pobrs.exe")?;
        assert_eq!(dir, PathBuf::from("/Program Files/pobrs/data"));
        Ok(())
    }

    #[test]
    fn windows_cargo_release_dev_build_uses_development_data_dir() -> Result<(), WorkbenchError> {
        let dir = resolve_release(Platform::Windows, "/work/pobrs/target/release/pobrs.exe")?;
        assert_eq!(dir, development_data_dir());
        Ok(())
    }

    #[test]
    fn windows_cross_target_release_dev_build_uses_development_data_dir()
    -> Result<(), WorkbenchError> {
        let dir = resolve_release(
            Platform::Windows,
            "/work/pobrs/target/x86_64-pc-windows-msvc/release/pobrs.exe",
        )?;
        assert_eq!(dir, development_data_dir());
        Ok(())
    }

    #[test]
    fn linux_appimage_resolves_appdir_usr_lib_data() -> Result<(), WorkbenchError> {
        let dir = resolve(
            Platform::Linux,
            false,
            || Err("APPDIR avoids exe lookup"),
            Some(Path::new("/tmp/.mount_pobrs123456")),
            |_| false,
        )?;
        assert_eq!(
            dir,
            PathBuf::from("/tmp/.mount_pobrs123456/usr/lib/pobrs/data")
        );
        Ok(())
    }

    #[test]
    fn linux_deb_install_resolves_usr_lib_data() -> Result<(), WorkbenchError> {
        let dir = resolve_release(Platform::Linux, "/usr/bin/pobrs")?;
        assert_eq!(dir, PathBuf::from("/usr/lib/pobrs/data"));
        Ok(())
    }

    #[test]
    fn linux_release_dev_build_uses_development_data_dir() -> Result<(), WorkbenchError> {
        let dir = resolve_release(Platform::Linux, "/work/pobrs/target/release/pobrs")?;
        assert_eq!(dir, development_data_dir());
        Ok(())
    }

    #[test]
    fn release_build_reports_current_exe_lookup_failure() {
        let result = resolve(
            Platform::MacOs,
            false,
            || Err("unknown path"),
            None,
            |_| false,
        );
        assert!(matches!(
            result,
            Err(WorkbenchError::ResourceDirectory(ref reason)) if reason == "unknown path"
        ));
    }
}
