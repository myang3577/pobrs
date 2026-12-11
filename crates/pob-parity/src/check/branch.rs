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

/// The current pins, and the state of the commit at which the branch left `origin/main`.
#[derive(Debug)]
pub(super) struct Branch {
    pub(super) pins: Pins,
    base_pins: Pins,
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
        Ok(Self {
            pins: parse_pins(&pins),
            base_pins: parse_pins(&base_pins),
            base_ledger: base_ledger.lines().map(str::to_owned).collect(),
        })
    }

    /// Returns `true` when the branch changes the commit of a pin.
    pub(super) fn changes_pins(&self) -> bool {
        self.pins != self.base_pins
    }

    /// Returns the entries that the branch adds to the ledger.
    pub(super) fn added(&self, ledger: &BTreeSet<String>) -> BTreeSet<String> {
        ledger.difference(&self.base_ledger).cloned().collect()
    }
}

fn parse_pins(text: &str) -> Pins {
    let mut pins = Pins::new();
    let mut section = "";
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        } else if let Some(("commit", value)) = line.split_once(" = ") {
            pins.insert(section.to_owned(), value.trim_matches('"').to_owned());
        }
    }
    pins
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
    fn reads_the_commit_of_each_pin() {
        let text = "# Pins.\n[poe1]\nrepo = \"a/b\"\ncommit = \"c1\"\ntrees = [\"3_28\"]\n\n\
                    [parity]\ncommit = \"c2\"\n";
        let pins = [("parity", "c2"), ("poe1", "c1")];
        let pins = pins.map(|(section, commit)| (section.to_owned(), commit.to_owned()));
        assert_eq!(parse_pins(text), Pins::from(pins));
    }
}
