//! Command-line argument parsing for `pobrs-update`.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

/// Validated arguments passed from `pobrs.exe` to `pobrs-update.exe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateConfig {
    /// Process ID of the exiting `pobrs.exe` to wait for before swapping files.
    pub pid: u32,
    /// Installation directory containing `pobrs.exe`, `pobrs-update.exe`, and `data/`.
    pub install_dir: PathBuf,
    /// Staged version directory (`<install_dir>/.update/<version>`).
    pub staging_dir: PathBuf,
    /// Target release version written to the Windows Uninstall `DisplayVersion` value.
    pub version: String,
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
    let mut staging_dir = None;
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
            "--install-dir" => set_once(&mut install_dir, name, PathBuf::from(value))?,
            "--staging-dir" => set_once(&mut staging_dir, name, PathBuf::from(value))?,
            "--version" => set_once(&mut version, name, parse_version(&value)?)?,
            other => return Err(ArgError(format!("unknown argument: {other}"))),
        }
    }

    Ok(UpdateConfig {
        pid: pid.ok_or_else(|| ArgError("missing required --pid".to_owned()))?,
        install_dir: install_dir
            .ok_or_else(|| ArgError("missing required --install-dir".to_owned()))?,
        staging_dir: staging_dir
            .ok_or_else(|| ArgError("missing required --staging-dir".to_owned()))?,
        version: version.ok_or_else(|| ArgError("missing required --version".to_owned()))?,
    })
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

fn parse_version(value: &OsString) -> Result<String, ArgError> {
    let text = value
        .to_str()
        .ok_or_else(|| ArgError("invalid --version value".to_owned()))?
        .trim();
    if text.is_empty() {
        return Err(ArgError("--version must not be empty".to_owned()));
    }
    Ok(text.to_owned())
}
