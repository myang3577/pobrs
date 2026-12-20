//! Shrink-only ledger for known data-parity differences (such as upstream hand edits).
//!
//! Each file under `crates/pob-data-gen/ledger/<game>/<table>.txt` lists entry IDs in strictly
//! ascending order. Each line has the ID, a tab, and expected differences as JSON. Every entry
//! must have a `# <reason>` line immediately before it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pob_core::Game;
use serde::Serialize;

use crate::extract::pins::{ExtractedTable, PINS_PATH, game_pin, parse_pins};

use super::compare::{FieldDiffs, ItemDiff};

const REASON_PREFIX: &str = "# ";

type LedgerEntries = BTreeMap<String, FieldDiffs>;

/// Result of comparing failing items against a table's ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LedgerReport {
    /// Failing items missing from the ledger.
    pub new_failures: Vec<String>,
    /// Ledger entries whose items now match (or no longer exist).
    pub stale: Vec<String>,
    /// Failing items explained by the ledger.
    pub ledgered: Vec<String>,
}

impl LedgerReport {
    /// Returns `true` when the ledger matches the failing items exactly.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.new_failures.is_empty() && self.stale.is_empty()
    }
}

fn ledger_file_path(ledger_root: &Path, game: Game, table: ExtractedTable) -> PathBuf {
    ledger_root
        .join(game.as_str())
        .join(format!("{}.txt", table.as_str()))
}

/// Loads and validates a ledger file. A missing file has zero entries.
///
/// # Errors
///
/// Returns an error if the file is unreadable, entries are out of order or duplicated, an entry
/// belongs to another game/table, or an entry lacks a `# <reason>` line.
pub(super) fn load_ledger(
    ledger_root: &Path,
    game: Game,
    table: ExtractedTable,
) -> Result<LedgerEntries, String> {
    let path = ledger_file_path(ledger_root, game, table);
    if !path.exists() {
        return Ok(LedgerEntries::new());
    }
    let text = fs::read_to_string(&path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    parse_ledger(&text, game, table).map_err(|err| format!("{}: {err}", path.display()))
}

fn parse_ledger(text: &str, game: Game, table: ExtractedTable) -> Result<LedgerEntries, String> {
    let prefix = format!("{game}/{}/", table.as_str());
    let mut entries = LedgerEntries::new();
    let mut lines = text.lines();
    let mut previous = "";
    while let Some(reason) = lines.next() {
        let reason = reason
            .strip_prefix(REASON_PREFIX)
            .filter(|reason| !reason.trim().is_empty())
            .ok_or_else(|| format!("expected a '# <reason>' line, found '{reason}'"))?;
        let line = lines
            .next()
            .ok_or_else(|| format!("reason '{reason}' has no entry"))?;
        let (id, expected) = line
            .split_once('\t')
            .ok_or_else(|| format!("entry '{line}' lacks expected field differences"))?;
        if !id.starts_with(&prefix) || id.len() == prefix.len() {
            return Err(format!(
                "entry '{id}' must start with '{prefix}' and name an item"
            ));
        }
        if id <= previous {
            return Err(format!("entry '{id}' is not in strictly ascending order"));
        }
        entries.insert(id.to_owned(), parse_fields(id, expected)?);
        previous = id;
    }
    Ok(entries)
}

fn parse_fields(id: &str, expected: &str) -> Result<FieldDiffs, String> {
    let fields: FieldDiffs = serde_json::from_str(expected)
        .map_err(|err| format!("invalid expected differences for '{id}': {err}"))?;
    if fields.is_empty()
        || fields
            .values()
            .any(|[extracted, upstream]| extracted == upstream)
    {
        return Err(format!("entry '{id}' must record differing field values"));
    }
    Ok(fields)
}

/// Waives an item only when all its differences match the recorded values.
#[must_use]
pub(super) fn compare_ledger(
    diffs: &BTreeMap<String, ItemDiff>,
    entries: &LedgerEntries,
) -> LedgerReport {
    let mut new_failures = Vec::new();
    let mut ledgered = Vec::new();
    for (id, diff) in diffs {
        if entries.get(id) == Some(&diff.fields) {
            ledgered.push(id.clone());
        } else {
            new_failures.push(id.clone());
        }
    }
    let stale = entries
        .keys()
        .filter(|id| !diffs.contains_key(*id))
        .cloned()
        .collect();
    LedgerReport {
        new_failures,
        stale,
        ledgered,
    }
}

/// Enforces the shrink-only rule against `origin/main`.
///
/// Allows additions for a new table or when the game's upstream commit or client build changes.
pub(super) fn check_shrink_only(
    repository: &Path,
    ledger_root: &Path,
    game: Game,
    table: ExtractedTable,
    current: &LedgerEntries,
) -> Result<Vec<String>, String> {
    let merge_base = run_git(repository, &["merge-base", "origin/main", "HEAD"])?;
    let base_sha = merge_base.trim();
    let working_pins = fs::read_to_string(repository.join(PINS_PATH))
        .map_err(|err| format!("failed to read {PINS_PATH}: {err}"))?;
    let working_pins = parse_pins(&working_pins)?;
    let working_pin = game_pin(&working_pins, game)?;
    let base_pins = run_git(repository, &["show", &format!("{base_sha}:{PINS_PATH}")])?;
    let base_pins = parse_pins(&base_pins)?;
    let base_pin = game_pin(&base_pins, game)?;
    if working_pin.commit != base_pin.commit || working_pin.client_build != base_pin.client_build {
        return Ok(Vec::new());
    }

    let file = ledger_file_path(ledger_root, game, table);
    let rel = file.strip_prefix(repository).unwrap_or(&file);
    let spec = format!("{base_sha}:{}", rel.display());
    let base_entries = match show_git_blob(repository, &spec)? {
        Some(text) => parse_ledger(&text, game, table).map_err(|err| format!("{spec}: {err}"))?,
        None if base_pin.extracted_build(table).is_none() => return Ok(Vec::new()),
        None => LedgerEntries::new(),
    };
    Ok(current
        .iter()
        .filter(|(id, fields)| {
            !base_entries.get(*id).is_some_and(|previous| {
                fields
                    .iter()
                    .all(|(field, values)| previous.get(field) == Some(values))
            })
        })
        .map(|(id, _)| id.clone())
        .collect())
}

fn run_git(repository: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(repository)
        .args(args)
        .output()
        .map_err(|err| format!("failed to execute git: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {} failed: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn show_git_blob(repository: &Path, spec: &str) -> Result<Option<String>, String> {
    let output = Command::new("git")
        .current_dir(repository)
        .args(["show", spec])
        .output()
        .map_err(|err| format!("failed to execute git: {err}"))?;
    if output.status.success() {
        return Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()));
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("does not exist") || stderr.contains("exists on disk, but not in") {
        return Ok(None);
    }
    Err(format!("git show {spec} failed: {}", stderr.trim()))
}

#[cfg(test)]
mod tests;
