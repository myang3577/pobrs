//! Copies the builds folder of another program, such as upstream Path of Building, into the store.
//!
//! The copy never changes the source folder and never replaces a file of the store.

use std::fs;
use std::io::{Error, ErrorKind};
use std::path::Path;

use super::DocumentStore;
use super::files::{fill_new_file, is_real_dir, write_atomically};
use super::path::validate_name;
use crate::BuildError;

/// The result of a builds import.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BuildsImport {
    /// Paths of the copied builds, for example `Leveling/My build`.
    pub copied: Vec<String>,
    /// Paths of the builds and folders that the store has already. They were not copied.
    pub clashes: Vec<String>,
}

fn read_error(dir: &Path, err: &Error) -> BuildError {
    BuildError::Storage(format!("cannot read folder '{}': {err}", dir.display()))
}

fn copy_error(path: &str, err: &Error) -> BuildError {
    BuildError::Storage(format!("cannot copy '{path}': {err}"))
}

impl DocumentStore {
    /// Copies the builds and folders in `source` into the store. A build or folder name that the
    /// store does not accept stays out. A build whose path the store has already stays out and is
    /// a clash. Folders that the store has already get the builds that they do not have.
    ///
    /// # Errors
    ///
    /// Returns an error if `source` is not a folder, or a folder or file cannot be read or
    /// written. The builds copied before the error stay.
    pub fn import_builds(&self, source: &Path) -> Result<BuildsImport, BuildError> {
        if !is_real_dir(source) {
            return Err(BuildError::Storage(format!(
                "folder '{}' not found",
                source.display()
            )));
        }
        fs::create_dir_all(&self.dir).map_err(|err| copy_error("Builds", &err))?;
        let store = fs::canonicalize(&self.dir).map_err(|err| read_error(&self.dir, &err))?;
        let mut report = BuildsImport::default();
        import_dir(source, &self.dir, &store, "", &self.extension, &mut report)?;
        report.copied.sort_unstable();
        report.clashes.sort_unstable();
        Ok(report)
    }
}

/// Copies the builds and folders in `source` into `target`. `store` is the canonical path of the
/// store folder, which the walk skips.
fn import_dir(
    source: &Path,
    target: &Path,
    store: &Path,
    prefix: &str,
    extension: &str,
    report: &mut BuildsImport,
) -> Result<(), BuildError> {
    for entry in fs::read_dir(source).map_err(|err| read_error(source, &err))? {
        let entry = entry.map_err(|err| read_error(source, &err))?;
        let kind = entry.file_type().map_err(|err| read_error(source, &err))?;
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if kind.is_dir() {
            // The source can contain the store, and a copy of the store into itself never ends.
            if fs::canonicalize(entry.path()).is_ok_and(|path| path == store) {
                continue;
            }
            import_folder(
                &entry.path(),
                target,
                store,
                prefix,
                name,
                extension,
                report,
            )?;
        } else if kind.is_file() {
            import_file(&entry.path(), target, prefix, name, extension, report)?;
        }
    }
    Ok(())
}

/// Copies the folder `name` of the source folder `source` into `target`, and merges it into a
/// folder with that name.
fn import_folder(
    source: &Path,
    target: &Path,
    store: &Path,
    prefix: &str,
    name: &str,
    extension: &str,
    report: &mut BuildsImport,
) -> Result<(), BuildError> {
    if validate_name("folder", name, "").is_err() {
        return Ok(());
    }
    let path = format!("{prefix}{name}");
    let dir = target.join(name);
    match fs::create_dir(&dir) {
        Err(err) if err.kind() != ErrorKind::AlreadyExists => Err(copy_error(&path, &err)),
        _ if !is_real_dir(&dir) => {
            report.clashes.push(path);
            Ok(())
        }
        _ => import_dir(source, &dir, store, &format!("{path}/"), extension, report),
    }
}

/// Copies the document file `name` at `source` into `target` when `target` has no file with that
/// name.
fn import_file(
    source: &Path,
    target: &Path,
    prefix: &str,
    name: &str,
    extension: &str,
    report: &mut BuildsImport,
) -> Result<(), BuildError> {
    let file = Path::new(name);
    let Some(stem) = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|_| file.extension().is_some_and(|ext| ext == extension))
    else {
        return Ok(());
    };
    if validate_name("document", stem, extension).is_err() {
        return Ok(());
    }
    let path = format!("{prefix}{stem}");
    let bytes = fs::read(source).map_err(|err| copy_error(&path, &err))?;
    let copy = target.join(name);
    match fill_new_file(&copy, || write_atomically(&copy, &bytes)) {
        Ok(()) => report.copied.push(path),
        Err(err) if err.kind() == ErrorKind::AlreadyExists => report.clashes.push(path),
        Err(err) => return Err(copy_error(&path, &err)),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::BUILD_EXTENSION;
    use super::*;
    use crate::saved_builds::tests::{TestResult, build_paths};
    use crate::tests::TempDir;

    #[test]
    fn copies_builds_with_folders_and_reports_clashes() -> TestResult {
        let dir = TempDir::new("import_builds")?;
        let source = dir.0.join("Path of Building/Builds");
        fs::create_dir_all(source.join("Leveling/Acts"))?;
        fs::write(source.join("Mine.xml"), "<PathOfBuilding/>")?;
        fs::write(source.join("Leveling/Acts/Act 1.xml"), "<A/>")?;
        fs::write(source.join("Leveling/Kept.xml"), "<Upstream/>")?;
        fs::write(source.join("notes.txt"), "not a build")?;
        fs::write(source.join("Bad|name.xml"), "<B/>")?;

        let store = DocumentStore::new(dir.0.join("builds"), BUILD_EXTENSION);
        store.create_folder("Leveling")?;
        store.save("Leveling/Kept", "<Mine/>")?;

        let report = store.import_builds(&source)?;
        assert_eq!(report.copied, ["Leveling/Acts/Act 1", "Mine"]);
        assert_eq!(report.clashes, ["Leveling/Kept"]);
        assert_eq!(
            build_paths(&store)?,
            ["Leveling/Acts/Act 1", "Leveling/Kept", "Mine"]
        );
        assert_eq!(store.load("Leveling/Kept")?, "<Mine/>");
        assert_eq!(store.load("Leveling/Acts/Act 1")?, "<A/>");
        // The source folder does not change.
        assert_eq!(
            fs::read_to_string(source.join("Leveling/Kept.xml"))?,
            "<Upstream/>"
        );

        let again = store.import_builds(&source)?;
        assert_eq!(again.copied, Vec::<String>::new());
        assert_eq!(
            again.clashes,
            ["Leveling/Acts/Act 1", "Leveling/Kept", "Mine"]
        );
        Ok(())
    }

    #[test]
    fn a_source_that_contains_the_store_skips_the_store() -> TestResult {
        let dir = TempDir::new("import_builds_contains_store")?;
        let store = DocumentStore::new(dir.0.join("pobrs/builds"), BUILD_EXTENSION);
        store.save("Mine", "<Mine/>")?;
        fs::write(dir.0.join("Top.xml"), "<Top/>")?;

        let report = store.import_builds(&dir.0)?;
        assert_eq!(report.copied, ["Top"]);
        assert_eq!(build_paths(&store)?, ["Mine", "Top"]);
        // The copy of the folder that holds the store does not contain the store again.
        let copy = dir.0.join("pobrs/builds/pobrs");
        assert!(copy.is_dir());
        assert!(!copy.join("builds").exists());
        Ok(())
    }

    #[test]
    fn a_missing_source_is_an_error() -> TestResult {
        let dir = TempDir::new("import_builds_missing")?;
        let store = DocumentStore::new(dir.0.join("builds"), BUILD_EXTENSION);
        assert!(store.import_builds(&dir.0.join("missing")).is_err());
        assert!(!dir.0.join("builds").exists());
        Ok(())
    }
}
