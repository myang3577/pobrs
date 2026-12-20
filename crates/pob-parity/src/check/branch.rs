//! What the current branch changes since it left `origin/main`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use super::LEDGER;

/// File with the pinned commits.
const PINS: &str = "docs/upstream-pins.toml";

/// Pinned commits by section, for example `poe1`.
pub(super) type Pins = BTreeMap<String, String>;

/// Tracked pin key/value pairs per section (`commit`, `client_build`, `extracted_tables`).
type PinValues = BTreeMap<(String, String), String>;

/// The current pins, and the state of the commit at which the branch left `origin/main`.
#[derive(Debug)]
pub(super) struct Branch {
    pub(super) pins: Pins,
    pin_values: PinValues,
    base_pin_values: PinValues,
    base_ledger: BTreeSet<String>,
}

impl Branch {
    /// Reads the branch of a checkout. It uses the local `origin/main`, without the network.
    pub(super) fn read(repository: &Path) -> Result<Self, String> {
        let path = repository.join(PINS);
        let pins = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let base = git(repository, &["merge-base", "origin/main", "HEAD"])?;
        let base = base.trim();
        let base_pins = git(repository, &["show", &format!("{base}:{PINS}")])?;
        // Every ID starts with the game, so the lines with a reason do not match.
        #[rustfmt::skip]
        let base_ledger = git(repository, &[
            "grep", "--no-color", "--no-line-number", "--no-column", "-h", "-e", "^poe", base, "--", LEDGER,
        ])?;
        let (commits, pin_values) = parse_pins(&pins);
        let (_, base_pin_values) = parse_pins(&base_pins);
        Ok(Self {
            pins: commits,
            pin_values,
            base_pin_values,
            base_ledger: base_ledger.lines().map(str::to_owned).collect(),
        })
    }

    /// Returns `true` when the branch changes a `commit`, `client_build`, or `extracted_tables`
    /// pin in `docs/upstream-pins.toml`.
    pub(super) fn changes_pins(&self) -> bool {
        self.pin_values != self.base_pin_values
    }

    /// Returns the entries that the branch adds to the ledger.
    pub(super) fn added(&self, ledger: &BTreeSet<String>) -> BTreeSet<String> {
        ledger.difference(&self.base_ledger).cloned().collect()
    }
}

fn parse_pins(text: &str) -> (Pins, PinValues) {
    let mut commits = Pins::new();
    let mut values = PinValues::new();
    let mut section = "";
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        } else if let Some((key, raw_value)) = trimmed.split_once(" = ")
            && matches!(key, "commit" | "client_build" | "extracted_tables")
        {
            let mut value = raw_value.trim().to_owned();
            while value.starts_with('[') && !value.ends_with(']') {
                let Some(next) = lines.next() else {
                    break;
                };
                value.push_str(next.trim());
            }
            let normalized = value.trim_matches('"').to_owned();
            if key == "commit" {
                commits.insert(section.to_owned(), normalized.clone());
            }
            values.insert((section.to_owned(), key.to_owned()), normalized);
        }
    }
    (commits, values)
}

/// Runs Git and returns its output.
fn git(repository: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(args)
        .output()
        .map_err(|err| format!("failed to run git: {err}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    // `git grep` fails without a message when no line matches.
    let no_match = args[0] == "grep" && stderr.is_empty();
    if !output.status.success() && !no_match {
        return Err(format!("git {} failed: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_commits_and_extraction_pins_of_each_section() {
        let text = "# Pins.\n[poe1]\nrepo = \"a/b\"\ncommit = \"c1\"\ntrees = [\"3_28\"]\n\
                    client_build = 333804\nextracted_tables = [\"bases\"]\n\n\
                    [parity]\ncommit = \"c2\"\n";
        let (commits, values) = parse_pins(text);
        let expected_commits = [("parity", "c2"), ("poe1", "c1")]
            .map(|(section, commit)| (section.to_owned(), commit.to_owned()));
        assert_eq!(commits, Pins::from(expected_commits));
        assert_eq!(
            values.get(&("poe1".to_owned(), "client_build".to_owned())),
            Some(&"333804".to_owned())
        );
        assert_eq!(
            values.get(&("poe1".to_owned(), "extracted_tables".to_owned())),
            Some(&"[\"bases\"]".to_owned())
        );
        assert!(!values.contains_key(&("poe1".to_owned(), "trees".to_owned())));
    }
}
