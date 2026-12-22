//! Tests of the ledger.

use super::*;

fn entry(reason: Option<&str>, keys: Option<&[&str]>) -> Entry {
    Entry {
        reason: reason.map(str::to_owned),
        keys: keys.map(|keys| keys.iter().map(|&key| key.to_owned()).collect()),
    }
}

fn failures(cases: &[(&str, &[&str])]) -> Failures {
    cases
        .iter()
        .map(|(id, keys)| {
            (
                (*id).to_owned(),
                keys.iter().map(|&key| key.to_owned()).collect(),
            )
        })
        .collect()
}

/// A ledger with one client data entry for `id` that lists `keys`.
fn client_entry(id: &str, keys: &[&str]) -> Entries {
    let reason = "Client data: Mods.Stat1 overrides upstream Data/ModItem.lua:12";
    Entries::from([(id.to_owned(), entry(Some(reason), Some(keys)))])
}

#[test]
fn reports_new_failures_stale_entries_ledgered_and_reasons() {
    let failing = failures(&[("a", &[]), ("b", &["Life"])]);
    let entries = Entries::from([
        ("b".to_owned(), entry(Some("an upstream error"), None)),
        ("c".to_owned(), entry(None, None)),
    ]);
    let report = compare(&failing, &entries);
    assert_eq!(report.new_failures, ["a"]);
    assert_eq!(report.stale, ["c"]);
    assert_eq!(report.ledgered, ["b"]);
    assert_eq!((report.with_reason, report.without_reason), (1, 1));
    assert!(report.unlisted_keys.is_empty() && report.matching_keys.is_empty());
}

#[test]
fn a_client_data_entry_excuses_its_listed_keys() {
    let id = "poe2/mods/Added Life";
    let entries = client_entry(id, &["Life", "Minion.Life"]);
    // One listed key that differs is enough.
    let report = compare(&failures(&[(id, &["Minion.Life"])]), &entries);
    assert_eq!(report.ledgered, [id]);
    assert!(report.is_clean(), "{report:?}");
}

#[test]
fn a_client_data_entry_fails_for_a_key_that_it_does_not_list() {
    let id = "poe2/mods/Added Life";
    let entries = client_entry(id, &["Life"]);
    let report = compare(&failures(&[(id, &["Life", "MainHand.Speed"])]), &entries);
    assert_eq!(report.new_failures, [id]);
    assert_eq!(report.ledgered, Vec::<String>::new());
    assert_eq!(report.stale, Vec::<String>::new());
    assert_eq!(
        report.new_failure_lines(str::to_owned),
        [format!(
            "{id}: keys that the client data entry does not list: MainHand.Speed"
        )]
    );
}

#[test]
fn a_client_data_entry_whose_keys_all_match_is_stale() {
    let id = "poe2/builds/pobbin_a";
    let entries = client_entry(id, &["Life", "Minion.Life"]);
    let passing = compare(&Failures::new(), &entries);
    assert_eq!(passing.stale, [id]);
    assert_eq!(
        passing.stale_lines(str::to_owned),
        [format!("{id}: no listed key differs: Life, Minion.Life")]
    );
    // When only other keys differ, the case fails and the entry is stale.
    let other = compare(&failures(&[(id, &["Mana"])]), &entries);
    assert_eq!(other.new_failures, [id]);
    assert_eq!(other.stale, [id]);
}

#[test]
fn a_client_data_entry_does_not_excuse_a_failure_without_keys() {
    let id = "poe2/mods/Added Life";
    let report = compare(&failures(&[(id, &[])]), &client_entry(id, &["Life"]));
    assert_eq!(report.new_failures, [id]);
    assert_eq!(report.stale, Vec::<String>::new());
    assert_eq!(report.new_failure_lines(str::to_owned), [id]);
}

#[test]
fn a_client_data_reason_ends_with_the_output_keys() {
    let reason = "Client data: Mods.Stat1 overrides upstream Data/ModItem.lua:12.";
    let keys = |id: &str, reason: &str| client_data::client_keys(id, Some(reason));
    let id = "poe2/mods/Added Life";
    assert_eq!(
        keys(id, &format!("{reason} Keys: Minion.Life, Life")),
        Ok(Some(["Life", "Minion.Life"].map(str::to_owned).into()))
    );
    assert_eq!(
        keys(
            "poe2/variations/skills/a/b",
            &format!("{reason} Keys: OnWeapon 1")
        ),
        Ok(Some(["OnWeapon 1"].map(str::to_owned).into()))
    );
    for invalid in [
        " Keys: ",
        " Keys: Life, ",
        " Keys: Life, Life",
        " Keys:  Life",
    ] {
        assert!(
            keys(id, &format!("{reason}{invalid}")).is_err(),
            "{invalid}"
        );
    }
    let error = keys(id, reason).err().unwrap_or_default();
    assert!(
        error.contains("does not end with the output keys"),
        "{error}"
    );
    // Comparisons without output keys cannot have a client data entry.
    for id in [
        "poe2/saved/a",
        "poe2/build-export/a/selected.build",
        "poe2/output/Minion",
    ] {
        assert!(keys(id, &format!("{reason} Keys: Life")).is_err(), "{id}");
    }
    // Other reasons have no keys.
    assert_eq!(
        keys(id, "upstream reads the wrong stat. Keys: Life"),
        Ok(None)
    );
    assert_eq!(client_data::client_keys(id, None), Ok(None));
}

#[test]
fn the_id_of_an_output_key_entry_names_its_key() {
    let reason = "Client data: GameConstants.TrapBaseLimit overrides upstream CalcSetup.lua:1000";
    let keys = |id: &str, reason: &str| client_data::client_keys(id, Some(reason));
    for key in ["ActiveTrapLimit", "MainHand.Speed", "OnWeapon 1"] {
        assert_eq!(
            keys(&format!("poe2/output/{key}"), reason),
            Ok(Some([key.to_owned()].into()))
        );
    }
    assert!(keys("poe2/output/", reason).is_err());
    let error = keys("poe2/output/Life", &format!("{reason}. Keys: Life"));
    assert!(error.is_err_and(|error| error.contains("must not have a list of keys")));
    assert_eq!(
        keys("poe2/output/Life", "upstream reads the wrong stat"),
        Ok(None)
    );
}

#[test]
fn only_output_key_entries_with_a_client_data_reason_excuse_a_key_of_their_game() {
    let client = |id: &str, key: &str| client_entry(id, &[key]);
    let mut entries = client("poe2/output/Life", "Life");
    entries.extend(client("poe1/output/Mana", "Mana"));
    entries.extend(client("poe2/mods/Added Life", "Str"));
    entries.insert("poe2/output/Dex".to_owned(), entry(None, None));
    entries.insert("poe2/output/Minion".to_owned(), entry(None, None));
    assert_eq!(
        client_output_keys(&entries, Game::Poe2),
        BTreeSet::from(["Life".to_owned()])
    );
}

#[test]
fn a_client_data_entry_without_keys_does_not_load() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("pob-parity-ledger-keys-{}", std::process::id()));
    fs::create_dir_all(dir.join("poe2")).map_err(|err| err.to_string())?;
    let text = "# Client data: Mods.Stat1 overrides upstream Data/ModItem.lua:12
poe2/mods/a
";
    fs::write(dir.join("poe2/mods.txt"), text).map_err(|err| err.to_string())?;
    let loaded = load(&dir, Game::Poe2);
    fs::remove_dir_all(&dir).map_err(|err| err.to_string())?;
    let error = loaded.err().unwrap_or_default();
    assert!(
        error.contains("poe2/mods.txt: the `Client data:` reason"),
        "{error}"
    );
    Ok(())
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
    assert_eq!(entry_kind("poe2/output/Life"), EntryKind::OutputKey);
    assert_eq!(
        entry_kind("poe2/output/OffHand.Speed"),
        EntryKind::OutputKey
    );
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
