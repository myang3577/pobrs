//! Shrink-only ledger for known data-parity differences (such as upstream hand edits).
//!
//! Each file under `crates/pob-data-gen/ledger/<game>/<table>.txt` lists entry IDs in strictly
//! ascending order. Every entry must have a `# <reason>` line immediately before it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pob_core::Game;
use serde::Serialize;

const REASON_PREFIX: &str = "# ";
const PINS_PATH: &str = "docs/upstream-pins.toml";

/// Entry IDs mapped to their required reason text.
pub type LedgerEntries = BTreeMap<String, String>;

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

pub(super) fn ledger_file_path(ledger_root: &Path, game: Game, table: &str) -> PathBuf {
    ledger_root.join(game.as_str()).join(format!("{table}.txt"))
}

/// Loads and validates a ledger file. A missing file has zero entries.
///
/// # Errors
///
/// Returns an error if the file is unreadable, entries are out of order or duplicated, an entry
/// belongs to another game/table, or an entry lacks a `# <reason>` line.
pub fn load_ledger(ledger_root: &Path, game: Game, table: &str) -> Result<LedgerEntries, String> {
    let path = ledger_file_path(ledger_root, game, table);
    if !path.exists() {
        return Ok(LedgerEntries::new());
    }
    let text = fs::read_to_string(&path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    parse_ledger(&text, game, table).map_err(|err| format!("{}: {err}", path.display()))
}

fn parse_ledger(text: &str, game: Game, table: &str) -> Result<LedgerEntries, String> {
    let prefix = format!("{game}/{table}/");
    let mut entries = LedgerEntries::new();
    let mut pending_reason: Option<&str> = None;
    let mut previous = "";
    for line in text.lines() {
        if let Some(comment) = line.strip_prefix(REASON_PREFIX) {
            if comment.trim().is_empty() {
                return Err("empty reason line".to_owned());
            }
            if pending_reason.replace(comment).is_some() {
                return Err(format!("reason \"{comment}\" follows another reason"));
            }
            continue;
        }
        let Some(reason) = pending_reason.take() else {
            return Err(format!("entry '{line}' lacks a '# <reason>' line"));
        };
        if !line.starts_with(&prefix) {
            return Err(format!("entry '{line}' does not start with '{prefix}'"));
        }
        if line <= previous {
            return Err(format!("entry '{line}' is not in strictly ascending order"));
        }
        entries.insert(line.to_owned(), reason.to_owned());
        previous = line;
    }
    if let Some(dangling) = pending_reason {
        return Err(format!("reason \"{dangling}\" has no entry"));
    }
    Ok(entries)
}

/// Compares failing entry IDs against `entries`.
#[must_use]
pub fn compare_ledger(failing: &BTreeSet<String>, entries: &LedgerEntries) -> LedgerReport {
    let mut new_failures = Vec::new();
    let mut ledgered = Vec::new();
    for id in failing {
        if entries.contains_key(id) {
            ledgered.push(id.clone());
        } else {
            new_failures.push(id.clone());
        }
    }
    let stale = entries
        .keys()
        .filter(|id| !failing.contains(*id))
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
/// Additions are allowed only when `docs/upstream-pins.toml` changed on this branch, or when the
/// table's ledger file did not exist at the merge-base (first introduction of data parity for that
/// game and table).
///
/// # Errors
///
/// Returns an error if Git inspection fails.
pub fn check_shrink_only(
    repository: &Path,
    ledger_root: &Path,
    game: Game,
    table: &str,
    current: &LedgerEntries,
) -> Result<Vec<String>, String> {
    let merge_base = run_git(repository, &["merge-base", "origin/main", "HEAD"])?;
    let base_sha = merge_base.trim();
    let working_pins = fs::read_to_string(repository.join(PINS_PATH))
        .map_err(|err| format!("failed to read {PINS_PATH}: {err}"))?;
    let base_pins = run_git(repository, &["show", &format!("{base_sha}:{PINS_PATH}")])?;
    if extract_pin_values(&working_pins) != extract_pin_values(&base_pins) {
        return Ok(Vec::new());
    }

    let file = ledger_file_path(ledger_root, game, table);
    let rel = file.strip_prefix(repository).unwrap_or(&file);
    let rel_str = rel.to_string_lossy();
    let Some(base_text) = show_git_blob(repository, &format!("{base_sha}:{rel_str}"))? else {
        return Ok(Vec::new());
    };
    let base_entries = parse_ledger(&base_text, game, table)
        .map_err(|err| format!("{base_sha}:{rel_str}: {err}"))?;
    Ok(current
        .keys()
        .filter(|id| !base_entries.contains_key(*id))
        .cloned()
        .collect())
}

fn extract_pin_values(text: &str) -> Vec<(String, String, String)> {
    let mut section = String::new();
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            name.clone_into(&mut section);
        } else if let Some((key, val)) = line.split_once(" = ")
            && matches!(key, "commit" | "client_build")
        {
            out.push((
                section.clone(),
                key.to_owned(),
                val.trim_matches('"').to_owned(),
            ));
        }
    }
    out.sort();
    out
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
mod tests {
    use super::*;

    #[test]
    fn requires_reasons_and_ascending_order() {
        let valid =
            "# upstream hand edit\npoe2/bases/Metadata/A\n# another edit\npoe2/bases/Metadata/B\n";
        let entries = parse_ledger(valid, Game::Poe2, "bases");
        assert_eq!(entries.as_ref().map(BTreeMap::len), Ok(2));

        assert!(parse_ledger("poe2/bases/Metadata/A\n", Game::Poe2, "bases").is_err());
        assert!(
            parse_ledger(
                "# r1\npoe2/bases/Metadata/B\n# r2\npoe2/bases/Metadata/A\n",
                Game::Poe2,
                "bases"
            )
            .is_err()
        );
        assert!(parse_ledger("# r1\npoe1/bases/A\n", Game::Poe2, "bases").is_err());
        assert!(parse_ledger("# dangling\n", Game::Poe2, "bases").is_err());
    }

    #[test]
    fn compares_failing_items_with_ledger() {
        let failing = BTreeSet::from(["poe2/bases/A".to_owned(), "poe2/bases/B".to_owned()]);
        let entries = LedgerEntries::from([
            ("poe2/bases/B".to_owned(), "hand edit".to_owned()),
            ("poe2/bases/C".to_owned(), "fixed".to_owned()),
        ]);
        let report = compare_ledger(&failing, &entries);
        assert_eq!(report.new_failures, ["poe2/bases/A"]);
        assert_eq!(report.stale, ["poe2/bases/C"]);
        assert_eq!(report.ledgered, ["poe2/bases/B"]);
        assert!(!report.is_clean());
    }
}
