//! Tests for the saved builds store.

use super::*;
use crate::tests::TempDir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn saves_lists_loads_and_deletes_builds() -> TestResult {
    let dir = TempDir::new("saved_builds")?;
    let store = SavedBuildsStore::new(dir.0.join("builds"));
    assert_eq!(store.list()?, Vec::<String>::new());

    store.save("Zeta build", "<A/>")?;
    store.save("  alpha ", "<B/>")?;
    store.save("Zeta build", "<C/>")?;
    assert_eq!(store.list()?, vec!["Zeta build", "alpha"]);
    assert_eq!(store.load("Zeta build")?, "<C/>");
    assert_eq!(store.load("alpha")?, "<B/>");

    store.delete("alpha")?;
    assert_eq!(store.list()?, vec!["Zeta build"]);
    assert!(matches!(store.load("alpha"), Err(AppError::Storage(_))));
    assert!(matches!(store.delete("alpha"), Err(AppError::Storage(_))));
    Ok(())
}

#[test]
fn rejects_names_that_can_leave_the_directory() -> TestResult {
    let dir = TempDir::new("saved_builds_names")?;
    let store = SavedBuildsStore::new(dir.0.join("builds"));
    let too_long = "a".repeat(101);
    let bad = [
        "",
        "   ",
        "../evil",
        "a/b",
        "a\\b",
        "..",
        "a..b",
        ".hidden",
        "nul\0byte",
        "tab\tname",
        "new\nline",
        "c:evil",
        "a?b",
        &too_long,
    ];
    for name in bad {
        assert!(
            matches!(store.save(name, "<A/>"), Err(AppError::InvalidInput(_))),
            "save accepted {name:?}"
        );
        assert!(matches!(store.load(name), Err(AppError::InvalidInput(_))));
        assert!(matches!(store.delete(name), Err(AppError::InvalidInput(_))));
    }
    assert!(!dir.0.join("builds").exists());
    assert!(!dir.0.join("evil.xml").exists());
    Ok(())
}

#[test]
fn list_ignores_other_files() -> TestResult {
    let dir = TempDir::new("saved_builds_other")?;
    let store = SavedBuildsStore::new(&dir.0);
    store.save("mine", "<A/>")?;
    std::fs::write(dir.0.join("notes.txt"), "x")?;
    std::fs::write(dir.0.join(".hidden.xml"), "x")?;
    std::fs::create_dir(dir.0.join("folder.xml"))?;
    assert_eq!(store.list()?, vec!["mine"]);
    Ok(())
}
