//! Command-line argument parsing for `pobrs-update`.

use std::ffi::OsString;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use crate::swap::{OLD_DIR, UPDATE_DIR};

/// Validated arguments passed from `pobrs.exe` to `pobrs-update.exe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateConfig {
    /// Process ID of the exiting `pobrs.exe` to wait for before swapping files.
    pub pid: u32,
    /// Installation directory containing `pobrs.exe`, `pobrs-update.exe`, and `data/`.
    pub install_dir: PathBuf,
    /// Target release version used for `<install_dir>/.update/<version>` and `DisplayVersion`.
    pub version: String,
}

impl UpdateConfig {
    /// Derives the staging folder `<install_dir>/.update/<version>`.
    #[must_use]
    pub fn staging_dir(&self) -> PathBuf {
        self.install_dir.join(UPDATE_DIR).join(&self.version)
    }
}

/// Error returned when command-line arguments are missing or invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgError(String);

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ArgError {}

/// Parses `args` (excluding the executable name) into an [`UpdateConfig`].
///
/// # Errors
///
/// Returns [`ArgError`] if a required flag is missing, duplicated, unknown, or malformed.
pub fn parse_args<I>(args: I) -> Result<UpdateConfig, ArgError>
where
    I: IntoIterator<Item = OsString>,
{
    let mut iter = args.into_iter();
    let mut pid = None;
    let mut install_dir = None;
    let mut version = None;

    while let Some(flag) = iter.next() {
        let Some(name) = flag.to_str() else {
            return Err(ArgError(format!("unknown argument: {}", flag.display())));
        };
        let value = iter
            .next()
            .ok_or_else(|| ArgError(format!("missing value for {name}")))?;
        match name {
            "--pid" => set_once(&mut pid, name, parse_pid(&value)?)?,
            "--install-dir" => set_once(&mut install_dir, name, parse_install_dir(value)?)?,
            "--version" => set_once(&mut version, name, parse_version(&value)?)?,
            other => return Err(ArgError(format!("unknown argument: {other}"))),
        }
    }

    let config = UpdateConfig {
        pid: pid.ok_or_else(|| ArgError("missing required --pid".to_owned()))?,
        install_dir: install_dir
            .ok_or_else(|| ArgError("missing required --install-dir".to_owned()))?,
        version: version.ok_or_else(|| ArgError("missing required --version".to_owned()))?,
    };
    validate_config(&config)?;
    Ok(config)
}

/// Validates an [`UpdateConfig`] before waiting or touching the file system.
///
/// # Errors
///
/// Returns [`ArgError`] if `pid` is zero, `install_dir` is relative or contains `..`, or `version`
/// is not a single normal path component or equals `old`.
pub fn validate_config(config: &UpdateConfig) -> Result<(), ArgError> {
    if config.pid == 0 {
        return Err(ArgError("--pid must be non-zero".to_owned()));
    }
    validate_install_dir(&config.install_dir)?;
    validate_version(&config.version)?;
    Ok(())
}

fn set_once<T>(slot: &mut Option<T>, flag: &str, value: T) -> Result<(), ArgError> {
    if slot.is_some() {
        return Err(ArgError(format!("duplicate argument: {flag}")));
    }
    *slot = Some(value);
    Ok(())
}

fn parse_pid(value: &OsString) -> Result<u32, ArgError> {
    let text = value
        .to_str()
        .ok_or_else(|| ArgError("invalid --pid value".to_owned()))?;
    let pid: u32 = text
        .parse()
        .map_err(|_| ArgError(format!("invalid --pid value: {text}")))?;
    if pid == 0 {
        return Err(ArgError("--pid must be non-zero".to_owned()));
    }
    Ok(pid)
}

fn parse_install_dir(value: OsString) -> Result<PathBuf, ArgError> {
    let path = PathBuf::from(value);
    validate_install_dir(&path)?;
    Ok(path)
}

fn validate_install_dir(path: &Path) -> Result<(), ArgError> {
    if !path.is_absolute() {
        return Err(ArgError(
            "--install-dir must be an absolute path".to_owned(),
        ));
    }
    if path
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err(ArgError("--install-dir must not contain '..'".to_owned()));
    }
    Ok(())
}

fn parse_version(value: &OsString) -> Result<String, ArgError> {
    let text = value
        .to_str()
        .ok_or_else(|| ArgError("invalid --version value".to_owned()))?;
    validate_version(text)?;
    Ok(text.to_owned())
}

fn validate_version(version: &str) -> Result<(), ArgError> {
    if version.is_empty() || version.trim() != version {
        return Err(ArgError(
            "--version must not be empty or have surrounding whitespace".to_owned(),
        ));
    }
    if version.contains(['/', '\\', '\0']) {
        return Err(ArgError(
            "--version must not contain path separators".to_owned(),
        ));
    }
    if version.eq_ignore_ascii_case(OLD_DIR) {
        return Err(ArgError(format!("--version must not be '{OLD_DIR}'")));
    }
    let mut components = Path::new(version).components();
    if !matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    ) {
        return Err(ArgError(
            "--version must be a single normal path component".to_owned(),
        ));
    }
    Ok(())
}
