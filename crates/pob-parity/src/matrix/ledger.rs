//! The ledger: the IDs of the cases that fail. It has text files with one ID per line in order.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;

use super::case::Matrix;
use super::topic::ledger_file;

/// Difference between the failing cases and the ledger of a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct LedgerDiff {
    /// Failing cases that the ledger does not have.
    pub(super) new_failures: Vec<String>,
    /// Ledger entries that pass, or that are not a case.
    pub(super) stale: Vec<String>,
}

/// Compares the failing cases with the ledger entries.
pub(super) fn compare(failing: &BTreeSet<String>, ledger: &BTreeSet<String>) -> LedgerDiff {
    LedgerDiff {
        new_failures: failing.difference(ledger).cloned().collect(),
        stale: ledger.difference(failing).cloned().collect(),
    }
}

fn files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let error = |err: std::io::Error| format!("failed to read {}: {err}", dir.display());
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(error)? {
        let path = entry.map_err(error)?.path();
        if path.is_dir() {
            paths.extend(files(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "txt") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Loads the ledger of a game.
///
/// # Errors
///
/// Returns a message for an unreadable file, and for entries that are repeated, not in order, or of
/// another game.
pub(super) fn load(ledger: &Path, game: Game) -> Result<BTreeSet<String>, String> {
    let mut entries = BTreeSet::new();
    let prefix = format!("{game}/");
    for path in files(&ledger.join(game.as_str()))? {
        let text = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let mut previous = "";
        for line in text.lines() {
            if line <= previous {
                return Err(format!("{}: {line} is not in order", path.display()));
            }
            if !line.starts_with(&prefix) || !entries.insert(line.to_owned()) {
                return Err(format!("{}: invalid entry {line}", path.display()));
            }
            previous = line;
        }
    }
    Ok(entries)
}

/// Replaces the ledger of a game with the failing cases.
///
/// # Errors
///
/// Returns a message if a file cannot be read, written, or removed.
pub(super) fn write(
    ledger: &Path,
    matrix: &Matrix,
    failing: &BTreeSet<String>,
) -> Result<(), String> {
    let root = ledger.join(matrix.game.as_str());
    let error = |path: &Path| {
        let path = path.display().to_string();
        move |err: std::io::Error| format!("failed to write {path}: {err}")
    };
    fs::create_dir_all(&root).map_err(error(&root))?;
    for path in files(&root)? {
        fs::remove_file(&path).map_err(error(&path))?;
    }
    let case_files: BTreeMap<&str, String> = matrix
        .cases
        .iter()
        .map(|case| (case.id.as_str(), ledger_file(case)))
        .collect();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for id in failing {
        let file = case_files
            .get(id.as_str())
            .cloned()
            .unwrap_or_else(|| format!("{}/output", matrix.game));
        let text = texts.entry(file).or_default();
        text.push_str(id);
        text.push('\n');
    }
    for (file, text) in texts {
        let path = ledger.join(format!("{file}.txt"));
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(error(dir))?;
        }
        fs::write(&path, text).map_err(error(&path))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn reports_new_failures_and_stale_entries() {
        let diff = compare(&ids(&["a", "b"]), &ids(&["b", "c"]));
        assert_eq!(diff.new_failures, ["a"]);
        assert_eq!(diff.stale, ["c"]);
        assert_eq!(compare(&ids(&["a"]), &ids(&["a"])), LedgerDiff::default());
    }
}
