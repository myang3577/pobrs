//! Temporary Git repositories.

use std::error::Error;
use std::path::Path;
use std::process::Command;

/// Runs Git in `dir` without the configuration of the user. Returns its output.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new("git")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {args:?}: {stderr}").into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

/// Makes `dir` a repository with all its files in one commit. Returns the commit.
pub(crate) fn init(dir: &Path) -> Result<String, Box<dyn Error>> {
    git(dir, &["init", "--quiet"])?;
    commit(dir)
}

/// Commits all files. Returns the commit.
pub(crate) fn commit(dir: &Path) -> Result<String, Box<dyn Error>> {
    git(dir, &["add", "--all"])?;
    git(dir, &["commit", "--quiet", "--allow-empty", "-m", "test"])?;
    git(dir, &["rev-parse", "HEAD"])
}
