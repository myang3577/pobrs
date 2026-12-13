//! The ledger: IDs of corpus builds, build planner files, effect matrix cases, variations, and
//! missing nested output tables that are known to differ from upstream.
//!
//! Each ledger file under `<ledger>/<game>/` has one ID per line in strictly ascending order. A
//! line that starts with `# ` gives the reason for the next ID.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::verify::CorpusKind;

/// Start of a line with the reason of the next entry.
const REASON: &str = "# ";

/// IDs with their optional reasons.
pub(crate) type Entries = BTreeMap<String, Option<String>>;

/// Difference between the failing items and the ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerReport {
    /// Failing items that the ledger does not have.
    pub new_failures: Vec<String>,
    /// Ledger entries that pass, or that do not name a known item.
    pub stale: Vec<String>,
    /// Failing items that are in the ledger.
    pub ledgered: Vec<String>,
    /// Number of entries with a reason.
    pub with_reason: usize,
    /// Number of entries without a reason.
    pub without_reason: usize,
}

impl LedgerReport {
    /// Returns `true` when the ledger has exactly the failing items.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.new_failures.is_empty() && self.stale.is_empty()
    }
}

/// Which verification section owns a ledger entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    /// A real corpus build golden mismatch: `<game>/builds/<build_id>`.
    RealBuild,
    /// A synthetic corpus build golden mismatch: `<game>/builds/synthetic/<build_id>`.
    SyntheticBuild,
    /// A real corpus build upstream-save difference: `<game>/saved/<build_id>`.
    RealSaved,
    /// A synthetic corpus build upstream-save difference: `<game>/saved/synthetic/<build_id>`.
    SyntheticSaved,
    /// A build planner file: `<game>/build-export/<case>/<file>`.
    BuildExport,
    /// An effect matrix case, variation, or missing nested output table.
    Matrix,
}

/// Ledger ID of a corpus build's golden comparison.
#[must_use]
pub(crate) fn build_entry_id(game: Game, corpus: CorpusKind, build_id: &str) -> String {
    match corpus {
        CorpusKind::Real => format!("{game}/builds/{build_id}"),
        CorpusKind::Synthetic => format!("{game}/builds/synthetic/{build_id}"),
    }
}

/// Ledger ID of a corpus build's upstream-save comparison.
#[must_use]
pub(crate) fn saved_entry_id(game: Game, corpus: CorpusKind, build_id: &str) -> String {
    match corpus {
        CorpusKind::Real => format!("{game}/saved/{build_id}"),
        CorpusKind::Synthetic => format!("{game}/saved/synthetic/{build_id}"),
    }
}

/// Ledger ID of a build planner file.
#[must_use]
pub(crate) fn build_export_entry_id(game: Game, case_id: &str, file: &str) -> String {
    format!("{game}/build-export/{case_id}/{file}")
}

/// Classifies a ledger entry ID by its section.
#[must_use]
pub(crate) fn entry_kind(id: &str) -> EntryKind {
    let rest = id.split_once('/').map_or("", |(_, rest)| rest);
    if let Some(after_builds) = rest.strip_prefix("builds/") {
        if after_builds.starts_with("synthetic/") {
            EntryKind::SyntheticBuild
        } else {
            EntryKind::RealBuild
        }
    } else if let Some(after_saved) = rest.strip_prefix("saved/") {
        if after_saved.starts_with("synthetic/") {
            EntryKind::SyntheticSaved
        } else {
            EntryKind::RealSaved
        }
    } else if rest.starts_with("build-export/") {
        EntryKind::BuildExport
    } else {
        EntryKind::Matrix
    }
}

/// Returns the entries that belong to `kind`.
pub(crate) fn filter_kind(entries: &Entries, kind: EntryKind) -> Entries {
    entries
        .iter()
        .filter(|(id, _)| entry_kind(id) == kind)
        .map(|(id, reason)| (id.clone(), reason.clone()))
        .collect()
}

/// Returns the entries that belong to the real or synthetic build section (golden and saved).
pub(crate) fn filter_section(entries: &Entries, corpus: CorpusKind) -> Entries {
    let matches = |kind| match corpus {
        CorpusKind::Real => matches!(kind, EntryKind::RealBuild | EntryKind::RealSaved),
        CorpusKind::Synthetic => {
            matches!(kind, EntryKind::SyntheticBuild | EntryKind::SyntheticSaved)
        }
    };
    entries
        .iter()
        .filter(|(id, _)| matches(entry_kind(id)))
        .map(|(id, reason)| (id.clone(), reason.clone()))
        .collect()
}

/// Compares the failing IDs with the ledger entries.
#[must_use]
pub(crate) fn compare(failing: &BTreeSet<String>, entries: &Entries) -> LedgerReport {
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
        ledgered: failing
            .iter()
            .filter(|id| entries.contains_key(*id))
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

/// Loads all ledger entries of a game.
///
/// # Errors
///
/// Returns a message for an unreadable file, and for entries that are repeated, not in order, or of
/// another game. A game without a folder has no entries.
pub(crate) fn load(ledger: &Path, game: Game) -> Result<Entries, String> {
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

/// Returns all IDs in the ledger of a game.
///
/// # Errors
///
/// Returns a message if a ledger file is missing or invalid.
pub(crate) fn ids(ledger: &Path, game: Game) -> Result<BTreeSet<String>, String> {
    Ok(load(ledger, game)?.into_keys().collect())
}

/// Removes empty directories under `dir` (and `dir` itself if empty).
fn prune_empty_dirs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            prune_empty_dirs(&path);
        }
    }
    let _ = fs::remove_dir(dir);
}

/// Reads existing `# ` reasons from `root` and removes its old `.txt` files.
fn take_existing_reasons(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut reasons = BTreeMap::new();
    if !root.exists() {
        return Ok(reasons);
    }
    for path in files(root)? {
        let text = read(&path)?;
        let entries = parse(&text).map_err(|err| format!("{}: {err}", path.display()))?;
        for (id, reason) in entries {
            if let Some(reason) = reason {
                reasons.insert(id.to_owned(), reason.to_owned());
            }
        }
        fs::remove_file(&path)
            .map_err(|err| format!("failed to write {}: {err}", path.display()))?;
    }
    Ok(reasons)
}

/// Replaces the ledger of a game with `files_by_id` (entry ID -> ledger file path without `.txt`).
/// Each entry keeps its existing reason.
///
/// # Errors
///
/// Returns a message if a file cannot be read, written, or removed.
pub(crate) fn write_game(
    ledger: &Path,
    game: Game,
    files_by_id: &BTreeMap<String, String>,
) -> Result<(), String> {
    let root = ledger.join(game.as_str());
    let error = |path: &Path| {
        let path = path.display().to_string();
        move |err: std::io::Error| format!("failed to write {path}: {err}")
    };
    let reasons = take_existing_reasons(&root)?;
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    for (id, file) in files_by_id {
        let text = texts.entry(file.as_str()).or_default();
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
    prune_empty_dirs(&root);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_new_failures_stale_entries_ledgered_and_reasons() {
        let failing: BTreeSet<String> = ["a", "b"].map(str::to_owned).into();
        let entries = Entries::from([
            ("b".to_owned(), Some("an upstream error".to_owned())),
            ("c".to_owned(), None),
        ]);
        let report = compare(&failing, &entries);
        assert_eq!(report.new_failures, ["a"]);
        assert_eq!(report.stale, ["c"]);
        assert_eq!(report.ledgered, ["b"]);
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
    fn classifies_entry_kinds() {
        assert_eq!(entry_kind("poe2/builds/pobbin_a"), EntryKind::RealBuild);
        assert_eq!(
            entry_kind("poe2/builds/synthetic/tree_1_0_a"),
            EntryKind::SyntheticBuild
        );
        assert_eq!(entry_kind("poe2/saved/pobbin_a"), EntryKind::RealSaved);
        assert_eq!(
            entry_kind("poe2/saved/synthetic/tree_1_0_a"),
            EntryKind::SyntheticSaved
        );
        assert_eq!(
            entry_kind("poe2/build-export/pobbin_a/selected.build"),
            EntryKind::BuildExport
        );
        assert_eq!(entry_kind("poe2/variations/skills/a/b"), EntryKind::Matrix);
        assert_eq!(entry_kind("poe2/output/OffHand"), EntryKind::Matrix);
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
