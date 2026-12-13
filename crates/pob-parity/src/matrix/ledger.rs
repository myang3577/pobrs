//! The ledger: the IDs of the cases that fail. It has text files with one ID per line in order.
//! A line that starts with `# ` gives the reason of the next ID.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;

use super::LedgerReport;
use super::case::Matrix;
use super::topic::ledger_file;

/// Start of a line with the reason of the next entry.
const REASON: &str = "# ";

/// IDs with their reasons.
pub(super) type Entries = BTreeMap<String, Option<String>>;

/// Compares the failing cases with the ledger entries.
pub(super) fn compare(failing: &BTreeSet<String>, entries: &Entries) -> LedgerReport {
    let with_reason = entries.values().flatten().count();
    LedgerReport {
        new_failures: failing
            .iter()
            .filter(|id| !entries.contains_key(*id))
            .cloned()
            .collect(),
        stale: entries
            .keys()
            .filter(|id| !failing.contains(*id))
            .cloned()
            .collect(),
        with_reason,
        without_reason: entries.len() - with_reason,
    }
}

/// Returns the IDs of a file in order, with their reasons.
fn parse(text: &str) -> Result<Vec<(&str, Option<&str>)>, String> {
    let mut entries = Vec::new();
    let mut reason = None;
    for line in text.lines() {
        if let Some(text) = line.strip_prefix(REASON) {
            if reason.replace(text).is_some() {
                return Err(format!("the reason \"{text}\" follows another reason"));
            }
        } else {
            entries.push((line, reason.take()));
        }
    }
    reason.map_or(Ok(entries), |text| {
        Err(format!("the reason \"{text}\" has no entry"))
    })
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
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
/// another game. A game without a folder has no entries.
pub(super) fn load(ledger: &Path, game: Game) -> Result<Entries, String> {
    let mut entries = Entries::new();
    let prefix = format!("{game}/");
    let dir = ledger.join(game.as_str());
    // Git keeps no empty folder, so a game without known gaps has no folder.
    if !dir.exists() {
        return Ok(entries);
    }
    for path in files(&dir)? {
        let error = |message: String| format!("{}: {message}", path.display());
        let mut previous = "";
        let text = read(&path)?;
        for (id, reason) in parse(&text).map_err(error)? {
            if id <= previous {
                return Err(error(format!("{id} is not in order")));
            }
            let reason = reason.map(str::to_owned);
            if !id.starts_with(&prefix) || entries.insert(id.to_owned(), reason).is_some() {
                return Err(error(format!("invalid entry {id}")));
            }
            previous = id;
        }
    }
    Ok(entries)
}

/// Replaces the ledger of a game with the failing cases. An entry keeps its reason.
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
    let mut reasons: BTreeMap<String, String> = BTreeMap::new();
    for path in files(&root)? {
        let text = read(&path)?;
        let entries = parse(&text).map_err(|err| format!("{}: {err}", path.display()))?;
        for (id, reason) in entries {
            if let Some(reason) = reason {
                reasons.insert(id.to_owned(), reason.to_owned());
            }
        }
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
        if let Some(reason) = reasons.get(id) {
            let _ = writeln!(text, "{REASON}{reason}");
        }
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

    #[test]
    fn reports_new_failures_stale_entries_and_reasons() {
        let failing: BTreeSet<String> = ["a", "b"].map(str::to_owned).into();
        let entries = Entries::from([
            ("b".to_owned(), Some("an upstream error".to_owned())),
            ("c".to_owned(), None),
        ]);
        let report = compare(&failing, &entries);
        assert_eq!(report.new_failures, ["a"]);
        assert_eq!(report.stale, ["c"]);
        assert_eq!((report.with_reason, report.without_reason), (1, 1));
    }

    #[test]
    fn a_reason_belongs_to_the_next_entry() {
        let text = "poe1/mods/#% a\n# an upstream error\npoe1/mods/b\n";
        assert_eq!(
            parse(text),
            Ok(vec![
                ("poe1/mods/#% a", None),
                ("poe1/mods/b", Some("an upstream error"))
            ])
        );
        assert!(parse("# one\n# two\npoe1/mods/b\n").is_err());
        assert!(parse("poe1/mods/b\n# one\n").is_err());
    }

    #[test]
    fn a_game_without_a_folder_has_no_entries() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("pob-parity-ledger-{}", std::process::id()));
        fs::create_dir_all(dir.join("poe2")).map_err(|err| err.to_string())?;
        fs::write(dir.join("poe2/mods.txt"), "poe2/mods/a\n").map_err(|err| err.to_string())?;
        let poe1 = load(&dir, Game::Poe1);
        let poe2 = load(&dir, Game::Poe2);
        fs::remove_dir_all(&dir).map_err(|err| err.to_string())?;
        assert_eq!(poe1?, Entries::new());
        assert_eq!(poe2?.len(), 1);
        Ok(())
    }
}
