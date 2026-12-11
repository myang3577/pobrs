//! Tests for the saved builds store.

use std::sync::atomic::AtomicU64;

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
fn save_new_does_not_replace_a_saved_build() -> TestResult {
    let dir = TempDir::new("save_new")?;
    let store = SavedBuildsStore::new(&dir.0);
    store.save_new("mine", "<A/>")?;
    let taken = store.save_new(" mine ", "<B/>");
    assert!(
        matches!(&taken, Err(AppError::Storage(message)) if message.contains("'mine' already exists")),
        "{taken:?}"
    );
    assert_eq!(store.load("mine")?, "<A/>");
    Ok(())
}

#[test]
fn rejects_names_that_can_leave_the_directory() -> TestResult {
    let dir = TempDir::new("saved_builds_names")?;
    let store = SavedBuildsStore::new(dir.0.join("builds"));
    let too_long = "a".repeat(252);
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

#[test]
fn overwrite_is_atomic_and_leaves_no_temporary_files() -> TestResult {
    let dir = TempDir::new("saved_builds_atomic")?;
    let store = SavedBuildsStore::new(&dir.0);
    store.save("mine", "<A/>")?;
    store.save("mine", "<B/>")?;
    assert_eq!(store.load("mine")?, "<B/>");
    let files: Vec<_> = std::fs::read_dir(&dir.0)?
        .map(|entry| entry.map(|e| e.file_name()))
        .collect::<Result<_, _>>()?;
    assert_eq!(files, vec![std::ffi::OsString::from("mine.xml")]);
    Ok(())
}

#[test]
fn failed_save_keeps_the_old_build_and_removes_the_temporary_file() -> TestResult {
    let dir = TempDir::new("saved_builds_failed")?;
    let store = SavedBuildsStore::new(&dir.0);
    store.save("mine", "<A/>")?;
    // A directory at the target path makes the final rename fail.
    std::fs::create_dir(dir.0.join("blocked.xml"))?;
    assert!(matches!(
        store.save("blocked", "<B/>"),
        Err(AppError::Storage(_))
    ));
    assert_eq!(store.load("mine")?, "<A/>");
    let leftovers = std::fs::read_dir(&dir.0)?
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp"))
        .count();
    assert_eq!(leftovers, 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_listed_loaded_or_followed_by_save() -> TestResult {
    let dir = TempDir::new("saved_builds_symlink")?;
    let outside = dir.0.join("outside.txt");
    std::fs::write(&outside, "secret")?;
    let store_dir = dir.0.join("builds");
    let store = SavedBuildsStore::new(&store_dir);
    store.save("real", "<A/>")?;
    std::os::unix::fs::symlink(&outside, store_dir.join("link.xml"))?;

    assert_eq!(store.list()?, vec!["real"]);
    assert!(matches!(store.load("link"), Err(AppError::Storage(_))));
    assert!(matches!(store.delete("link"), Err(AppError::Storage(_))));
    assert!(store_dir.join("link.xml").symlink_metadata().is_ok());
    store.save("link", "<B/>")?;
    assert_eq!(std::fs::read_to_string(&outside)?, "secret");
    assert_eq!(store.load("link")?, "<B/>");
    Ok(())
}

#[test]
fn retries_already_exists_without_deleting_preexisting_temp_files() -> TestResult {
    let dir = TempDir::new("saved_builds_tmp_collision")?;
    let store = SavedBuildsStore::new(&dir.0);
    let pid = std::process::id();
    let stale = dir.0.join(format!(".tmp-{pid}-0.xml"));
    std::fs::write(&stale, "keep-me")?;

    let counter = AtomicU64::new(0);
    store.write_atomically_with_counter(&dir.0.join("mine.xml"), "<A/>", &counter)?;
    assert_eq!(store.load("mine")?, "<A/>");
    assert_eq!(std::fs::read_to_string(&stale)?, "keep-me");

    let exhausted_counter = AtomicU64::new(100);
    for idx in 100..116 {
        std::fs::write(dir.0.join(format!(".tmp-{pid}-{idx}.xml")), "existing")?;
    }
    let Err(err) =
        store.write_atomically_with_counter(&dir.0.join("other.xml"), "<B/>", &exhausted_counter)
    else {
        return Err("exhausted attempts should fail".into());
    };
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    for idx in 100..116 {
        assert_eq!(
            std::fs::read_to_string(dir.0.join(format!(".tmp-{pid}-{idx}.xml")))?,
            "existing"
        );
    }
    Ok(())
}

#[test]
fn rejects_windows_reserved_device_names() -> TestResult {
    let dir = TempDir::new("saved_builds_reserved")?;
    let store = SavedBuildsStore::new(dir.0.join("builds"));
    for name in [
        "CON",
        "nul",
        "Aux",
        "PRN",
        "COM1",
        "com9",
        "LPT5",
        "CON.foo",
        "nul.tar.gz",
    ] {
        assert!(
            matches!(store.save(name, "<A/>"), Err(AppError::InvalidInput(_))),
            "save accepted {name:?}"
        );
    }
    for name in ["CONSOLE", "COM0", "COM10", "LPT", "my CON", "xCON.foo"] {
        store.save(name, "<A/>")?;
    }
    Ok(())
}

#[test]
fn limits_names_by_utf8_bytes() -> TestResult {
    let dir = TempDir::new("saved_builds_bytes")?;
    let store = SavedBuildsStore::new(dir.0.join("builds"));
    // 80 characters, 240 bytes, 244 with the extension.
    store.save(&"漢".repeat(80), "<A/>")?;
    // 84 characters, 252 bytes, 256 with the extension.
    for name in ["漢".repeat(84), "😀".repeat(64)] {
        assert!(matches!(
            store.save(&name, "<A/>"),
            Err(AppError::InvalidInput(_))
        ));
    }
    store.save(&"😀".repeat(62), "<A/>")?;
    store.save(&"a".repeat(251), "<A/>")?;
    Ok(())
}
