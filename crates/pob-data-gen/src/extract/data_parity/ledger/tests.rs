use std::path::{Path, PathBuf};

use pob_fixtures::DesktopFixture;
use serde_json::json;

use super::*;

const TABLE: ExtractedTable = ExtractedTable::Bases;
const ID: &str = "poe2/bases/Metadata/A";
const ENTRY: &str = "# upstream hand edit\npoe2/bases/Metadata/A\t{\"req_level\":[12,10]}\n";

#[test]
fn requires_reasons_order_and_expected_differences() -> Result<(), String> {
    assert_eq!(parse_ledger(ENTRY, Game::Poe2, TABLE)?.len(), 1);

    for invalid in [
        "poe2/bases/Metadata/A\t{\"req_level\":[12,10]}\n",
        "# reason\npoe2/bases/Metadata/A\n",
        "# reason\npoe2/bases/Metadata/A\t{}\n",
        "# reason\npoe2/bases/Metadata/A\t{\"req_level\":[12,12]}\n",
        "# reason\npoe2/bases/Metadata/B\t{\"req_level\":[12,10]}\n",
        "# dangling\n",
    ] {
        let text = if invalid.contains("Metadata/B") {
            format!("{invalid}{ENTRY}")
        } else {
            invalid.to_owned()
        };
        assert!(parse_ledger(&text, Game::Poe2, TABLE).is_err(), "{text}");
    }
    assert!(parse_ledger(ENTRY, Game::Poe1, TABLE).is_err());
    Ok(())
}

#[test]
fn rejects_extra_or_changed_values_on_an_already_waived_item() -> Result<(), String> {
    let entries = parse_ledger(ENTRY, Game::Poe2, TABLE)?;
    let expected = entries[ID].fields.clone();
    let report_for = |fields| {
        compare_ledger(
            &BTreeMap::from([(
                ID.to_owned(),
                ItemDiff {
                    kind: "field_mismatch".to_owned(),
                    fields,
                },
            )]),
            &entries,
        )
    };
    assert!(report_for(expected.clone()).is_clean());

    let mut extra = expected.clone();
    extra.insert("implicit".to_owned(), [json!("+10 Life"), json!(null)]);
    let changed = FieldDiffs::from([("req_level".to_owned(), [json!(14), json!(10)])]);
    for fields in [extra, changed] {
        let report = report_for(fields);
        assert!(!report.is_clean());
        assert_eq!(report.new_failures, [ID]);
        assert_eq!(report.ledgered, Vec::<String>::new());
    }
    Ok(())
}

/// A repository in which `origin/main` has the pins and the ledger folder of [`TABLE`].
struct Repository {
    fixture: DesktopFixture,
}

impl Repository {
    fn new(label: &str, pins: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let repository = Self {
            fixture: DesktopFixture::new(label)?,
        };
        fs::create_dir_all(repository.root().join("docs"))?;
        fs::create_dir_all(repository.ledger().join("poe2"))?;
        fs::write(repository.root().join(PINS_PATH), pins)?;
        run_git(repository.root(), &["init", "--quiet"])?;
        repository.commit_base()?;
        Ok(repository)
    }

    fn root(&self) -> &Path {
        self.fixture.root()
    }

    fn ledger(&self) -> PathBuf {
        self.root().join("ledger")
    }

    fn file(&self) -> PathBuf {
        ledger_file_path(&self.ledger(), Game::Poe2, TABLE)
    }

    /// Commits all files and makes the commit `origin/main`.
    fn commit_base(&self) -> Result<(), String> {
        let repo = self.root();
        run_git(repo, &["add", "-A"])?;
        run_git(
            repo,
            &[
                "-c",
                "user.name=Parity Test",
                "-c",
                "user.email=parity@example.test",
                "commit",
                "--quiet",
                "--allow-empty",
                "-m",
                "Set parity baseline",
            ],
        )?;
        run_git(repo, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
        Ok(())
    }

    fn additions(&self, ledger: &str) -> Result<Additions, String> {
        let current = parse_ledger(ledger, Game::Poe2, TABLE)?;
        check_shrink_only(self.root(), &self.ledger(), Game::Poe2, TABLE, &current)
    }
}

const REGISTERED: &str =
    "[poe2]\ncommit = 'a'\nclient_build = 334416\nextracted_tables = ['bases']\n";

#[test]
fn an_existing_table_with_an_empty_or_deleted_ledger_cannot_add_waivers()
-> Result<(), Box<dyn std::error::Error>> {
    let repo = Repository::new(
        "data_parity_shrink",
        "[poe2]\ncommit = 'a'\nclient_build = 334416\n",
    )?;
    let disallowed = || repo.additions(ENTRY).map(|additions| additions.disallowed);
    assert_eq!(disallowed()?, Vec::<String>::new(), "first introduction");

    fs::write(repo.root().join(PINS_PATH), REGISTERED)?;
    fs::write(repo.file(), "")?;
    repo.commit_base()?;
    assert_eq!(disallowed()?, [ID], "empty ledger");

    fs::remove_file(repo.file())?;
    repo.commit_base()?;
    assert_eq!(disallowed()?, [ID], "deleted ledger");

    fs::write(
        repo.root().join(PINS_PATH),
        REGISTERED.replace("334416", "334417"),
    )?;
    assert_eq!(disallowed()?, Vec::<String>::new(), "new pinned client");
    Ok(())
}

const CLIENT_DATA: &str = "# Client data: BaseItemTypes.DropLevel overrides upstream \
    Data/Bases/ring.lua:12\npoe2/bases/Metadata/A\t{\"req_level\":[12,10]}\n";

#[test]
fn a_client_data_reason_allows_a_waiver_without_a_pin_change()
-> Result<(), Box<dyn std::error::Error>> {
    let repo = Repository::new("data_parity_client_data", REGISTERED)?;
    let additions = repo.additions(CLIENT_DATA)?;
    assert_eq!(additions.client_data, [ID]);
    assert_eq!(additions.disallowed, Vec::<String>::new());

    let additions = repo.additions(ENTRY)?;
    assert_eq!(additions.client_data, Vec::<String>::new());
    assert_eq!(additions.disallowed, [ID], "no client data reason");
    Ok(())
}

#[test]
fn a_client_data_reason_allows_only_its_own_waiver() -> Result<(), Box<dyn std::error::Error>> {
    let repo = Repository::new("data_parity_client_data_scope", REGISTERED)?;
    let next = "poe2/bases/Metadata/B";
    let additions = repo.additions(&format!(
        "{CLIENT_DATA}# upstream hand edit\n{next}\t{{\"req_level\":[7,5]}}\n"
    ))?;
    assert_eq!(additions.client_data, [ID]);
    assert_eq!(additions.disallowed, [next]);
    Ok(())
}
