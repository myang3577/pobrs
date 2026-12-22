//! The ledger: IDs of corpus builds, build planner files, effect matrix cases, variations, missing
//! nested output tables, and output keys that are known to differ from upstream.
//!
//! Each ledger file under `<ledger>/<game>/` has one ID per line in strictly ascending order. A
//! line that starts with `# ` gives the reason for the next ID. An entry excuses every difference
//! of its case, except that an entry with a client data reason excuses only the output keys that
//! the reason lists (see [`client_data`]). The entry of an output key excuses the key in every
//! comparison of the game (see [`output_keys`]).

mod client_data;
mod output_keys;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::verify::CorpusKind;

/// Start of a line with the reason of the next entry.
const REASON: &str = "# ";

pub(crate) use client_data::key_list;
pub use output_keys::OutputKeyReport;
pub(crate) use output_keys::{
    KeyCounts, NESTED_TABLES, client_output_keys, output_entry_id, output_ledger_file,
    output_ledger_files,
};

/// One ledger entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Reason on the line before the ID.
    pub(crate) reason: Option<String>,
    /// Output keys that an entry with a client data reason excuses. `None` excuses the case.
    pub(crate) keys: Option<BTreeSet<String>>,
}

/// Entries by ID.
pub(crate) type Entries = BTreeMap<String, Entry>;

/// Failing IDs with the output keys that differ. A failure that compares no output keys, such as
/// an engine error, has no keys.
pub(crate) type Failures = BTreeMap<String, BTreeSet<String>>;

/// Title of the output keys that a client data entry does not list.
const UNLISTED: &str = "keys that the client data entry does not list";

/// Difference between the failing items and the ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerReport {
    /// Failing items that the ledger does not have.
    pub new_failures: Vec<String>,
    /// Ledger entries that pass, or that do not name a known item.
    pub stale: Vec<String>,
    /// Failing items that are in the ledger.
    pub ledgered: Vec<String>,
    /// Output keys that differ in a case of a client data entry, and that the entry does not list.
    /// These cases are in `new_failures`.
    #[serde(default)]
    pub unlisted_keys: BTreeMap<String, BTreeSet<String>>,
    /// Output keys of the client data entries in `stale`. None of them differs.
    #[serde(default)]
    pub matching_keys: BTreeMap<String, BTreeSet<String>>,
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

    /// Adds the failure of a case with a client data entry that lists `listed`. A failure without
    /// output keys, such as an engine error, is a new failure.
    fn add_client_data_failure(
        &mut self,
        id: &str,
        listed: &BTreeSet<String>,
        differing: &BTreeSet<String>,
    ) {
        let unlisted: BTreeSet<String> = differing.difference(listed).cloned().collect();
        if differing.is_empty() {
            self.new_failures.push(id.to_owned());
        } else if unlisted.is_empty() {
            self.ledgered.push(id.to_owned());
        } else {
            self.new_failures.push(id.to_owned());
            self.unlisted_keys.insert(id.to_owned(), unlisted);
        }
    }

    /// The output keys that differ in the case `id` and that its client data entry does not list.
    #[must_use]
    pub fn unlisted_note(&self, id: &str) -> Option<String> {
        let keys = self.unlisted_keys.get(id)?;
        Some(format!("{UNLISTED}: {}", key_list(keys)))
    }

    /// Lines of the new failures, with the output keys that a client data entry does not list.
    #[must_use]
    pub fn new_failure_lines(&self, id_text: impl Fn(&str) -> String) -> Vec<String> {
        lines(&self.new_failures, &self.unlisted_keys, UNLISTED, id_text)
    }

    /// Lines of the stale entries, with the output keys of a client data entry.
    #[must_use]
    pub fn stale_lines(&self, id_text: impl Fn(&str) -> String) -> Vec<String> {
        let note = "no listed key differs";
        lines(&self.stale, &self.matching_keys, note, id_text)
    }
}

fn lines(
    ids: &[String],
    keys: &BTreeMap<String, BTreeSet<String>>,
    note: &str,
    id_text: impl Fn(&str) -> String,
) -> Vec<String> {
    ids.iter()
        .map(|id| match keys.get(id) {
            Some(keys) => format!("{}: {note}: {}", id_text(id), key_list(keys)),
            None => id_text(id),
        })
        .collect()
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
    /// An output key in every comparison of the game: `<game>/output/<key>`.
    OutputKey,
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
    } else if rest
        .strip_prefix("output/")
        .is_some_and(|name| !NESTED_TABLES.contains(&name))
    {
        EntryKind::OutputKey
    } else {
        EntryKind::Matrix
    }
}

/// Returns the entries that belong to `kind`.
pub(crate) fn filter_kind(entries: &Entries, kind: EntryKind) -> Entries {
    entries
        .iter()
        .filter(|(id, _)| entry_kind(id) == kind)
        .map(|(id, entry)| (id.clone(), entry.clone()))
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
        .map(|(id, entry)| (id.clone(), entry.clone()))
        .collect()
}

/// Compares the failures with the ledger entries.
///
/// An entry with output keys excuses a failure only if each key that differs is one of them. It is
/// stale if none of them differs.
#[must_use]
pub(crate) fn compare(failures: &Failures, entries: &Entries) -> LedgerReport {
    let with_reason = entries
        .values()
        .filter(|entry| entry.reason.is_some())
        .count();
    let mut report = LedgerReport {
        with_reason,
        without_reason: entries.len() - with_reason,
        ..LedgerReport::default()
    };
    for (id, differing) in failures {
        match entries.get(id).map(|entry| entry.keys.as_ref()) {
            None => report.new_failures.push(id.clone()),
            Some(None) => report.ledgered.push(id.clone()),
            Some(Some(listed)) => report.add_client_data_failure(id, listed, differing),
        }
    }
    for (id, entry) in entries
        .iter()
        .filter(|(id, entry)| is_stale(entry, failures.get(*id)))
    {
        report.stale.push(id.clone());
        if let Some(listed) = &entry.keys {
            report.matching_keys.insert(id.clone(), listed.clone());
        }
    }
    report
}

/// Returns `true` if the case of an entry passes, or if none of the keys of a client data entry
/// differs.
fn is_stale(entry: &Entry, differing: Option<&BTreeSet<String>>) -> bool {
    match (&entry.keys, differing) {
        (_, None) => true,
        (Some(listed), Some(differing)) => !differing.is_empty() && listed.is_disjoint(differing),
        (None, Some(_)) => false,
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
/// Returns a message for an unreadable file, for entries that are repeated, not in order, or of
/// another game, and for a client data reason without valid output keys. A game without a folder
/// has no entries.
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
            let entry = Entry {
                keys: client_data::client_keys(id, reason).map_err(error)?,
                reason: reason.map(str::to_owned),
            };
            if !id.starts_with(&prefix) || entries.insert(id.to_owned(), entry).is_some() {
                return Err(error(format!("invalid entry {id}")));
            }
            previous = id;
        }
    }
    Ok(entries)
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
mod tests;
