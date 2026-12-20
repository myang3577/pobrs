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
    let expected = entries[ID].clone();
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

#[test]
fn an_existing_table_with_an_empty_or_deleted_ledger_cannot_add_waivers()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("data_parity_shrink")?;
    let repo = fixture.root();
    let pins = repo.join(PINS_PATH);
    fs::create_dir_all(repo.join("docs"))?;
    fs::write(&pins, "[poe2]\ncommit = 'a'\nclient_build = 334416\n")?;
    let ledger = repo.join("ledger");
    let file = ledger_file_path(&ledger, Game::Poe2, TABLE);
    fs::create_dir_all(ledger.join("poe2"))?;

    run_git(repo, &["init", "--quiet"])?;
    let commit_base = || -> Result<(), String> {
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
    };
    let current = parse_ledger(ENTRY, Game::Poe2, TABLE)?;
    let disallowed = || check_shrink_only(repo, &ledger, Game::Poe2, TABLE, &current);
    commit_base()?;
    assert_eq!(disallowed()?, Vec::<String>::new(), "first introduction");

    let registered = "[poe2]\ncommit = 'a'\nclient_build = 334416\nextracted_tables = ['bases']\n";
    fs::write(&pins, registered)?;
    fs::write(&file, "")?;
    commit_base()?;
    assert_eq!(disallowed()?, [ID], "empty ledger");

    fs::remove_file(&file)?;
    commit_base()?;
    assert_eq!(disallowed()?, [ID], "deleted ledger");

    fs::write(&pins, registered.replace("334416", "334417"))?;
    assert_eq!(disallowed()?, Vec::<String>::new(), "new pinned client");
    Ok(())
}
