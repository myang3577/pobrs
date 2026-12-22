//! Puts a new table folder and the game data bundle with its node index in place together. The
//! index holds the byte offsets of the Glorious Vanity table, so the tables of one run with the
//! index of another give wrong passives with no error.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;

use crate::assets::export::{remove_dir_if_present, sibling_dir};

/// A file written next to its target, to rename into place later. Dropping it removes the
/// temporary file if it is still there.
pub(super) struct PendingFile {
    temp: PathBuf,
    target: PathBuf,
}

impl PendingFile {
    /// Writes `text` to a temporary file next to `target`.
    pub(super) fn write(target: &Path, text: &str) -> Result<Self, String> {
        let name = target
            .file_name()
            .ok_or_else(|| format!("target path {} has no file name", target.display()))?;
        let mut temp_name = name.to_os_string();
        temp_name.push(format!(".{}.tmp", std::process::id()));
        let pending = Self {
            temp: target.with_file_name(temp_name),
            target: target.to_path_buf(),
        };
        fs::write(&pending.temp, text)
            .map_err(|err| format!("failed to write {}: {err}", pending.temp.display()))?;
        Ok(pending)
    }

    /// Renames the temporary file to the target.
    pub(super) fn place(&self) -> Result<(), String> {
        fs::rename(&self.temp, &self.target)
            .map_err(|err| format!("failed to write {}: {err}", self.target.display()))
    }
}

impl Drop for PendingFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temp);
    }
}

/// A staging folder next to the table folder. Dropping it removes the folder if it is still
/// there.
pub(super) struct Staging {
    dir: PathBuf,
    out_dir: PathBuf,
}

impl Staging {
    /// Creates an empty staging folder next to `out_dir`.
    pub(super) fn new(out_dir: &Path) -> Result<Self, String> {
        let staging = Self {
            dir: sibling_dir(out_dir, Game::Poe1, "tmp")?,
            out_dir: out_dir.to_path_buf(),
        };
        remove_dir_if_present(&staging.dir)?;
        fs::create_dir_all(&staging.dir)
            .map_err(|err| format!("failed to create {}: {err}", staging.dir.display()))?;
        Ok(staging)
    }

    /// The staging folder.
    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// The target table folder that this staging folder replaces.
    pub(super) fn out_dir(&self) -> &Path {
        &self.out_dir
    }

    /// Swaps the staging folder into the table folder, then runs `place_bundle`. If a step fails,
    /// it puts the earlier table folder back. It removes the earlier folder only after both
    /// steps. If that removal fails, the new data stays, and it returns the failure as a warning.
    pub(super) fn swap_in(
        self,
        place_bundle: impl FnOnce() -> Result<(), String>,
    ) -> Result<Option<String>, String> {
        let backup = sibling_dir(&self.out_dir, Game::Poe1, "old")?;
        remove_dir_if_present(&backup)?;
        let had_previous = self.out_dir.exists();
        if had_previous {
            fs::rename(&self.out_dir, &backup)
                .map_err(|err| format!("failed to move aside {}: {err}", self.out_dir.display()))?;
        }
        let swapped = fs::rename(&self.dir, &self.out_dir).map_err(|err| {
            format!(
                "failed to move {} to {}: {err}",
                self.dir.display(),
                self.out_dir.display()
            )
        });
        if let Err(err) = swapped.and_then(|()| self.place_or_undo(place_bundle)) {
            return Err(self.restore(&backup, had_previous, err));
        }
        if !had_previous {
            return Ok(None);
        }
        Ok(remove_dir_if_present(&backup)
            .err()
            .map(|err| format!("the new tables are in place, but {err}")))
    }

    /// Runs `place_bundle`. If it fails, it moves the new tables back to the staging folder.
    fn place_or_undo(
        &self,
        place_bundle: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        place_bundle().map_err(|err| match fs::rename(&self.out_dir, &self.dir) {
            Ok(()) => err,
            Err(undo) => format!(
                "{err}; failed to move the new tables out of {}: {undo}",
                self.out_dir.display()
            ),
        })
    }

    /// Puts the earlier table folder back after a failed step.
    fn restore(&self, backup: &Path, had_previous: bool, err: String) -> String {
        if !had_previous {
            return err;
        }
        if self.out_dir.exists() {
            return format!("{err}; the earlier tables are in {}", backup.display());
        }
        match fs::rename(backup, &self.out_dir) {
            Ok(()) => err,
            Err(restore) => format!(
                "{err}; the earlier tables stay in {}: {restore}",
                backup.display()
            ),
        }
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{PendingFile, Staging};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A new folder with `timeless/old.zip` and `game-data-poe1.json`.
    fn setup(name: &str) -> Result<(PathBuf, PathBuf, PathBuf), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!(
            "pob-data-gen-timeless-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let out_dir = root.join("timeless");
        fs::create_dir_all(&out_dir)?;
        fs::write(out_dir.join("old.zip"), "old")?;
        let bundle = root.join("game-data-poe1.json");
        fs::write(&bundle, "old index")?;
        Ok((root, out_dir, bundle))
    }

    fn entries(dir: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let mut names = fs::read_dir(dir)?
            .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
            .collect::<Result<Vec<_>, _>>()?;
        names.sort();
        Ok(names)
    }

    #[test]
    fn tables_and_bundle_change_together() -> TestResult {
        let (root, out_dir, bundle) = setup("swap")?;
        let staging = Staging::new(&out_dir)?;
        fs::write(staging.dir().join("new.zip"), "new")?;
        let pending = PendingFile::write(&bundle, "new index")?;
        assert_eq!(staging.swap_in(|| pending.place())?, None);
        drop(pending);
        assert_eq!(entries(&out_dir)?, ["new.zip"]);
        assert_eq!(fs::read_to_string(&bundle)?, "new index");
        assert_eq!(entries(&root)?, ["game-data-poe1.json", "timeless"]);
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    #[test]
    fn a_failed_bundle_write_restores_the_earlier_tables() -> TestResult {
        let (root, out_dir, bundle) = setup("restore")?;
        let staging = Staging::new(&out_dir)?;
        fs::write(staging.dir().join("new.zip"), "new")?;
        let pending = PendingFile::write(&bundle, "new index")?;
        let result = staging.swap_in(|| Err("disk full".to_owned()));
        drop(pending);
        assert_eq!(result, Err("disk full".to_owned()));
        assert_eq!(entries(&out_dir)?, ["old.zip"]);
        assert_eq!(fs::read_to_string(&bundle)?, "old index");
        // No staging, backup, or temporary file stays.
        assert_eq!(entries(&root)?, ["game-data-poe1.json", "timeless"]);
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    #[test]
    fn a_first_export_with_a_failed_bundle_write_leaves_no_tables() -> TestResult {
        let (root, out_dir, bundle) = setup("first")?;
        fs::remove_dir_all(&out_dir)?;
        let staging = Staging::new(&out_dir)?;
        fs::write(staging.dir().join("new.zip"), "new")?;
        let result = staging.swap_in(|| Err("disk full".to_owned()));
        assert_eq!(result, Err("disk full".to_owned()));
        assert!(!out_dir.exists());
        assert_eq!(fs::read_to_string(&bundle)?, "old index");
        assert_eq!(entries(&root)?, ["game-data-poe1.json"]);
        fs::remove_dir_all(&root)?;
        Ok(())
    }
}
