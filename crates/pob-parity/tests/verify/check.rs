//! The check before a pull request.

use std::fs;
use std::path::PathBuf;

use pob_core::Game;
use pob_parity::check::{CheckOptions, check};
use pob_parity::cli::CliOutcome;
use serde_json::json;

use crate::TestResult;
use crate::common::TempDir;
use crate::fixture::{
    both_games_fixture, case_id, change_every_golden, make_clean, matrix_dir, write_case_golden,
    write_zst,
};
use crate::git::{commit, git, init};

type Error = Box<dyn std::error::Error>;

/// A clean corpus, and a repository in which `origin/main` is the first commit.
struct Fixture {
    _dir: TempDir,
    options: CheckOptions,
}

impl Fixture {
    fn new(name: &str, ledger: &str) -> Result<Self, Error> {
        let (dir, corpus, data) = both_games_fixture(name)?;
        make_clean(&corpus)?;
        let fixture = Self {
            options: CheckOptions {
                repository: dir.0.join("repository"),
                corpus,
                data,
            },
            _dir: dir,
        };
        fixture.write("crates/pob-parity/ledger/poe2/entries.txt", "")?;
        fixture.write_ledger(ledger)?;
        fixture.write_pins("test", "a")?;
        init(&fixture.options.repository)?;
        fixture.set_origin_main()?;
        Ok(fixture)
    }

    fn write(&self, file: &str, text: &str) -> TestResult {
        let path: PathBuf = self.options.repository.join(file);
        fs::create_dir_all(path.parent().ok_or("no parent")?)?;
        fs::write(path, text)?;
        Ok(())
    }

    fn write_ledger(&self, text: &str) -> TestResult {
        self.write("crates/pob-parity/ledger/poe1/entries.txt", text)
    }

    fn write_pins(&self, upstream: &str, parity: &str) -> TestResult {
        let pin = |name, commit| format!("[{name}]\nrepo = \"r\"\ncommit = \"{commit}\"\n\n");
        let pins = pin("poe1", upstream) + &pin("poe2", upstream) + &pin("parity", parity);
        self.write("docs/upstream-pins.toml", &pins)
    }

    fn set_origin_main(&self) -> TestResult {
        let repository = &self.options.repository;
        git(
            repository,
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        )?;
        Ok(())
    }

    /// Makes the case of the first game fail. Returns its ID.
    fn fail_case(&self) -> Result<String, Error> {
        write_case_golden(&self.options.corpus, Game::Poe1, &json!({"Str": 1.0}))?;
        Ok(case_id(Game::Poe1))
    }

    /// The output keys that differ in the failing case `id`, as a client data entry lists them.
    fn differing_keys(&self, id: &str) -> Result<String, Error> {
        self.write_ledger(&client_entry(id, "Spirit"))?;
        let text = self.check()?.text;
        let note = format!("{id}: keys that the client data entry does not list: ");
        let start = text
            .find(&note)
            .ok_or_else(|| format!("no unlisted keys: {text}"))?;
        let rest = &text[start + note.len()..];
        Ok(rest.lines().next().unwrap_or_default().to_owned())
    }

    fn check(&self) -> Result<CliOutcome, Error> {
        Ok(check(&self.options)?)
    }

    /// Runs a check that must pass and list `id` as the only new ledger entry. Returns its text.
    fn check_one_new_entry(&self, id: &str) -> Result<String, Error> {
        let outcome = self.check()?;
        let text = outcome.text;
        assert!(outcome.success, "{text}");
        assert!(
            text.contains("1 new ledger entry. List them in the pull request:"),
            "{text}"
        );
        assert!(text.contains(&format!("\n    {id}\n")), "{text}");
        Ok(text)
    }
}

const ADDED: &str = "Ledger entries that origin/main does not have";

/// A client data entry for `id` that lists `keys`.
fn client_entry(id: &str, keys: &str) -> String {
    format!(
        "# Client data: Mods.Stat1 overrides upstream Data/ModItem.lua:12. Keys: {keys}\n{id}\n"
    )
}

#[test]
fn a_check_that_passes_prints_the_counts() -> TestResult {
    let fixture = Fixture::new("check-pass", "")?;
    let outcome = fixture.check()?;
    assert!(outcome.success, "{}", outcome.text);
    let text = &outcome.text;
    assert!(
        text.contains(
            "4 builds, 2 of 2 matrix cases, 2 of 2 variations, and 4 of 4 build planner files of 2 \
             builds match upstream"
        ),
        "{text}"
    );
    assert!(text.contains("Ledger: 0 known gaps"), "{text}");
    assert_eq!(text.lines().count(), 2, "{text}");
    Ok(())
}

#[test]
fn the_summary_counts_the_reasons() -> TestResult {
    let id = case_id(Game::Poe1);
    let fixture = Fixture::new("check-reason", &format!("# an upstream error\n{id}\n"))?;
    fixture.fail_case()?;
    let outcome = fixture.check()?;
    assert!(outcome.success, "{}", outcome.text);
    let expected = "1 known gap, 1 with a reason and 0 without";
    assert!(outcome.text.contains(expected), "{}", outcome.text);
    Ok(())
}

#[test]
fn a_check_that_fails_prints_only_what_failed() -> TestResult {
    let fixture = Fixture::new("check-fail", "")?;
    let id = fixture.fail_case()?;
    let outcome = fixture.check()?;
    assert!(!outcome.success);
    let text = &outcome.text;
    assert!(
        text.contains(&format!("does not have: 1\n  {id}\n")),
        "{text}"
    );
    assert!(text.contains(&format!("--build '{id}'")), "{text}");
    assert!(!text.contains("match upstream"), "{text}");
    assert!(!text.contains(ADDED), "{text}");
    Ok(())
}

#[test]
fn a_branch_cannot_add_a_ledger_entry() -> TestResult {
    let fixture = Fixture::new("check-added", "")?;
    let id = fixture.fail_case()?;
    fixture.write_ledger(&format!("{id}\n"))?;
    for _ in ["not committed", "committed"] {
        let outcome = fixture.check()?;
        assert!(!outcome.success);
        assert!(outcome.text.contains(ADDED), "{}", outcome.text);
        assert!(outcome.text.contains(&id), "{}", outcome.text);
        commit(&fixture.options.repository)?;
    }
    Ok(())
}

#[test]
fn a_branch_that_changes_a_pin_lists_the_new_entries_by_cause() -> TestResult {
    let fixture = Fixture::new("check-pins", "")?;
    let id = fixture.fail_case()?;
    fixture.write_ledger(&format!("{id}\n"))?;
    fixture.write_pins("test", "b")?;
    let text = fixture.check_one_new_entry(&id)?;
    assert!(text.contains("## Different result: 1 groups"), "{text}");
    assert!(!text.contains("`Client data:` reason"), "{text}");
    Ok(())
}

#[test]
fn a_branch_can_add_a_client_data_entry_and_lists_it_apart() -> TestResult {
    let fixture = Fixture::new("check-client-data", "")?;
    let id = fixture.fail_case()?;
    let all_keys = fixture.differing_keys(&id)?;
    fixture.write_ledger(&client_entry(&id, &all_keys))?;
    let text = fixture.check_one_new_entry(&id)?;
    let listed = format!("New entries with a `Client data:` reason: 1\n  {id}: {all_keys}\n");
    assert!(text.contains(&listed), "{text}");
    Ok(())
}

#[test]
fn a_client_data_entry_fails_for_a_key_that_it_does_not_list() -> TestResult {
    let fixture = Fixture::new("check-client-data-keys", "")?;
    let id = fixture.fail_case()?;
    fixture.write_ledger(&client_entry(&id, "Spirit"))?;
    let outcome = fixture.check()?;
    assert!(!outcome.success);
    let text = &outcome.text;
    let unlisted = format!("{id}: keys that the client data entry does not list: ");
    let line = text
        .lines()
        .find(|line| line.contains(&unlisted))
        .ok_or("no unlisted keys")?;
    assert!(
        line.contains(", Life, ") && line.contains(", Str, "),
        "{text}"
    );
    let stale = format!("{id}: no listed key differs: Spirit");
    assert!(text.contains(&stale), "{text}");
    Ok(())
}

#[test]
fn a_branch_can_add_an_output_key_only_with_a_client_data_reason() -> TestResult {
    let fixture = Fixture::new("check-output-key", "")?;
    change_every_golden(&fixture.options.corpus, Game::Poe1, "Life", 1.0)?;
    let id = "poe1/output/Life";
    let reason = "Mods.Stat1 overrides upstream Data/ModItem.lua:12";
    fixture.write_ledger(&format!("# Client data: {reason}\n{id}\n"))?;
    let outcome = fixture.check()?;
    let text = &outcome.text;
    assert!(outcome.success, "{text}");
    for expected in [
        "2 of 2 matrix cases, 2 of 2 variations",
        "Ledger: 1 known gap, 1 with a reason and 0 without",
        &format!("exclude them: 1\n  {id}: 5 comparisons differ\n"),
        "1 new ledger entry.",
        &format!("New entries with a `Client data:` reason: 1\n  {id}: Life\n"),
    ] {
        assert!(text.contains(expected), "{expected}: {text}");
    }

    // Without the marker, the entry is not allowed and excuses nothing.
    fixture.write_ledger(&format!("# {reason}\n{id}\n"))?;
    let outcome = fixture.check()?;
    let text = &outcome.text;
    assert!(!outcome.success, "{text}");
    for expected in [
        &format!("can add entries: 1\n  {id}\n"),
        "do not match: 1\n  plain: Life\n",
        &format!("Write the ledger again: 1\n  {id}\n"),
    ] {
        assert!(text.contains(expected), "{expected}: {text}");
    }
    Ok(())
}

#[test]
fn extracted_bases_pin_only_allows_base_cases_of_that_game() -> TestResult {
    let fixture = Fixture::new("check-extraction-pin", "")?;
    let mods_golden = matrix_dir(&fixture.options.corpus, Game::Poe1).join("golden/mods.jsonl.zst");
    let clean_mods = fs::read(&mods_golden)?;
    let unrelated = fixture.fail_case()?;
    let boots = "poe2/bases/Runemastered Studded Boots";
    let matrix = matrix_dir(&fixture.options.corpus, Game::Poe2);
    let case = json!({"id": boots, "base": "plain", "set": {}});
    fs::write(matrix.join("cases/bases.jsonl"), case.to_string())?;
    let golden = json!({"id": boots, "output": {"Str": 1.0}});
    write_zst(&matrix.join("golden/bases.jsonl.zst"), &golden.to_string())?;
    let ledger_path = "crates/pob-parity/ledger/poe2/entries.txt";
    let pins_path = "docs/upstream-pins.toml";
    let pins = fs::read_to_string(fixture.options.repository.join(pins_path))?
        .replace("[poe2]\n", "[poe2]\nclient_build = 334416\n");
    fixture.write(pins_path, &pins)?;
    commit(&fixture.options.repository)?;
    fixture.set_origin_main()?;
    fixture.write(ledger_path, &format!("{boots}\n"))?;

    let extracted = pins.replace("334416\n", "334416\nextracted_tables = ['bases']\n");
    fixture.write(pins_path, &extracted)?;
    let outcome = fixture.check()?;
    assert!(
        !outcome.success,
        "unledgered case should fail: {}",
        outcome.text
    );
    assert!(!outcome.text.contains(ADDED), "{}", outcome.text);

    fixture.write_ledger(&format!("{unrelated}\n"))?;
    let outcome = fixture.check()?;
    assert!(!outcome.success, "{}", outcome.text);
    assert!(
        outcome
            .text
            .contains(&format!("can add entries: 1\n  {unrelated}\n")),
        "{}",
        outcome.text
    );

    fs::write(&mods_golden, clean_mods)?;
    fixture.write_ledger("")?;
    let outcome = fixture.check()?;
    assert!(outcome.success, "{}", outcome.text);
    assert!(outcome.text.contains(boots), "{}", outcome.text);

    commit(&fixture.options.repository)?;
    fixture.set_origin_main()?;
    fixture.fail_case()?;
    fixture.write_ledger(&format!("{unrelated}\n"))?;
    fixture.write(
        pins_path,
        &extracted.replace("['bases']", "[\n  \"bases\", # same table\n]"),
    )?;
    let outcome = fixture.check()?;
    assert!(!outcome.success, "{}", outcome.text);
    assert!(outcome.text.contains(ADDED), "{}", outcome.text);
    Ok(())
}

#[test]
fn a_branch_can_remove_a_ledger_entry() -> TestResult {
    let id = case_id(Game::Poe1);
    let fixture = Fixture::new("check-removed", &format!("{id}\n"))?;
    let outcome = fixture.check()?;
    assert!(!outcome.success);
    assert!(outcome.text.contains("write-ledger"), "{}", outcome.text);
    fixture.write_ledger("")?;
    assert!(fixture.check()?.success);
    Ok(())
}

/// `origin/main` loses an entry after the branch starts. The branch did not add that entry.
#[test]
fn a_branch_behind_origin_main_does_not_add_entries() -> TestResult {
    let id = case_id(Game::Poe1);
    let fixture = Fixture::new("check-behind", &format!("{id}\n"))?;
    fixture.fail_case()?;
    let repository = &fixture.options.repository;
    fixture.write_ledger("")?;
    commit(repository)?;
    fixture.set_origin_main()?;
    git(repository, &["reset", "--quiet", "--hard", "HEAD~1"])?;
    let outcome = fixture.check()?;
    assert!(outcome.success, "{}", outcome.text);
    Ok(())
}

#[test]
fn rejects_data_of_another_upstream_commit() -> TestResult {
    let fixture = Fixture::new("check-data", "")?;
    fixture.write_pins("other", "a")?;
    let err = check(&fixture.options).err().ok_or("the check passed")?;
    assert!(err.contains("the pin is other"), "{err}");
    assert!(err.contains("task export:data"), "{err}");
    Ok(())
}

#[test]
fn needs_a_local_origin_main() -> TestResult {
    let fixture = Fixture::new("check-origin", "")?;
    let repository = &fixture.options.repository;
    git(
        repository,
        &["update-ref", "-d", "refs/remotes/origin/main"],
    )?;
    let err = check(&fixture.options).err().ok_or("the check passed")?;
    assert!(err.contains("origin/main"), "{err}");
    Ok(())
}
