//! Tests for the saved builds store.

use std::sync::atomic::AtomicU64;

use super::files::write_atomically_with_counter;
use super::*;
use crate::tests::TempDir;

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The paths of the saved documents.
pub(super) fn build_paths(store: &DocumentStore) -> Result<Vec<String>, BuildError> {
    Ok(store
        .list_builds()?
        .builds
        .into_iter()
        .map(|b| b.path)
        .collect())
}

#[test]
fn saves_lists_loads_and_deletes_builds() -> TestResult {
    let dir = TempDir::new("saved_builds")?;
    let store = DocumentStore::new(dir.0.join("builds"), BUILD_EXTENSION);
    assert_eq!(store.list_builds()?, SavedBuildList::default());

    store.save("Zeta build", "<A/>")?;
    assert_eq!(store.save_new("  alpha ", "<B/>")?, "alpha");
    store.save("Zeta build", "<C/>")?;
    assert_eq!(build_paths(&store)?, ["Zeta build", "alpha"]);
    assert_eq!(store.load("Zeta build")?, "<C/>");
    assert_eq!(store.load("alpha")?, "<B/>");

    store.delete("alpha")?;
    assert_eq!(build_paths(&store)?, ["Zeta build"]);
    assert!(matches!(store.load("alpha"), Err(BuildError::Storage(_))));
    assert!(matches!(store.delete("alpha"), Err(BuildError::Storage(_))));
    Ok(())
}

#[test]
fn save_new_does_not_replace_a_saved_build() -> TestResult {
    let dir = TempDir::new("save_new")?;
    let store = DocumentStore::new(&dir.0, BUILD_EXTENSION);
    store.save_new("mine", "<A/>")?;
    let taken = store.save_new(" mine ", "<B/>");
    assert!(
        matches!(&taken, Err(BuildError::Storage(message)) if message.contains("'mine' already exists")),
        "{taken:?}"
    );
    assert_eq!(store.load("mine")?, "<A/>");
    Ok(())
}

#[test]
fn rejects_names_that_can_leave_the_directory() -> TestResult {
    let dir = TempDir::new("saved_builds_names")?;
    let store = DocumentStore::new(dir.0.join("builds"), BUILD_EXTENSION);
    let too_long = "a".repeat(252);
    let bad = [
        "",
        "   ",
        "../evil",
        "a/../../evil",
        "/evil",
        "a//b",
        "a/",
        "a\\b",
        ".",
        "..",
        "./evil",
        "nul\0byte",
        "tab\tname",
        "new\nline",
        "c:evil",
        "a?b",
        &too_long,
    ];
    for name in bad {
        assert!(
            matches!(store.save(name, "<A/>"), Err(BuildError::InvalidInput(_))),
            "save accepted {name:?}"
        );
        assert!(matches!(store.load(name), Err(BuildError::InvalidInput(_))));
        assert!(matches!(
            store.delete(name),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert!(!dir.0.join("builds").exists());
    assert!(!dir.0.join("evil.xml").exists());
    Ok(())
}

#[test]
fn list_ignores_other_files() -> TestResult {
    let dir = TempDir::new("saved_builds_other")?;
    let store = DocumentStore::new(&dir.0, BUILD_EXTENSION);
    store.save("mine", "<A/>")?;
    fs::write(dir.0.join("notes.txt"), "x")?;
    fs::write(dir.0.join("no-extension"), "x")?;
    fs::create_dir(dir.0.join("folder.xml"))?;
    assert_eq!(build_paths(&store)?, ["mine"]);
    Ok(())
}

#[test]
fn overwrite_is_atomic_and_leaves_no_temporary_files() -> TestResult {
    let dir = TempDir::new("saved_builds_atomic")?;
    let store = DocumentStore::new(&dir.0, BUILD_EXTENSION);
    store.save("mine", "<A/>")?;
    store.save("mine", "<B/>")?;
    assert_eq!(store.load("mine")?, "<B/>");
    let files: Vec<_> = fs::read_dir(&dir.0)?
        .map(|entry| entry.map(|e| e.file_name()))
        .collect::<Result<_, _>>()?;
    assert_eq!(files, vec![std::ffi::OsString::from("mine.xml")]);
    Ok(())
}

#[test]
fn failed_save_keeps_the_old_build_and_removes_the_temporary_file() -> TestResult {
    let dir = TempDir::new("saved_builds_failed")?;
    let store = DocumentStore::new(&dir.0, BUILD_EXTENSION);
    store.save("mine", "<A/>")?;
    // A directory at the target path makes the final rename fail.
    fs::create_dir(dir.0.join("blocked.xml"))?;
    assert!(matches!(
        store.save("blocked", "<B/>"),
        Err(BuildError::Storage(_))
    ));
    assert_eq!(store.load("mine")?, "<A/>");
    let leftovers = fs::read_dir(&dir.0)?
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(leftovers, 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_listed_loaded_or_followed_by_save() -> TestResult {
    let dir = TempDir::new("saved_builds_symlink")?;
    let outside = dir.0.join("outside.txt");
    fs::write(&outside, "secret")?;
    let store_dir = dir.0.join("builds");
    let store = DocumentStore::new(&store_dir, BUILD_EXTENSION);
    store.save("real", "<A/>")?;
    std::os::unix::fs::symlink(&outside, store_dir.join("link.xml"))?;

    assert_eq!(build_paths(&store)?, ["real"]);
    assert!(matches!(store.load("link"), Err(BuildError::Storage(_))));
    assert!(matches!(store.delete("link"), Err(BuildError::Storage(_))));
    assert!(store_dir.join("link.xml").symlink_metadata().is_ok());
    store.save("link", "<B/>")?;
    assert_eq!(fs::read_to_string(&outside)?, "secret");
    assert_eq!(store.load("link")?, "<B/>");
    Ok(())
}

#[test]
fn retries_already_exists_without_deleting_preexisting_temp_files() -> TestResult {
    let dir = TempDir::new("saved_builds_tmp_collision")?;
    let store = DocumentStore::new(&dir.0, BUILD_EXTENSION);
    let pid = std::process::id();
    let stale = dir.0.join(format!(".pobrs-{pid}-0.tmp"));
    fs::write(&stale, "keep-me")?;

    let counter = AtomicU64::new(0);
    write_atomically_with_counter(&dir.0.join("mine.xml"), b"<A/>", &counter)?;
    assert_eq!(store.load("mine")?, "<A/>");
    assert_eq!(fs::read_to_string(&stale)?, "keep-me");

    let exhausted_counter = AtomicU64::new(100);
    for idx in 100..116 {
        fs::write(dir.0.join(format!(".pobrs-{pid}-{idx}.tmp")), "existing")?;
    }
    let Err(err) =
        write_atomically_with_counter(&dir.0.join("other.xml"), b"<B/>", &exhausted_counter)
    else {
        return Err("exhausted attempts should fail".into());
    };
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    for idx in 100..116 {
        assert_eq!(
            fs::read_to_string(dir.0.join(format!(".pobrs-{pid}-{idx}.tmp")))?,
            "existing"
        );
    }
    Ok(())
}

#[test]
fn rejects_windows_reserved_device_names() -> TestResult {
    let dir = TempDir::new("saved_builds_reserved")?;
    let store = DocumentStore::new(dir.0.join("builds"), BUILD_EXTENSION);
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
            matches!(store.save(name, "<A/>"), Err(BuildError::InvalidInput(_))),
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
    let store = DocumentStore::new(dir.0.join("builds"), BUILD_EXTENSION);
    // 80 characters, 240 bytes, 244 with the extension.
    store.save(&"漢".repeat(80), "<A/>")?;
    // 84 characters, 252 bytes, 256 with the extension.
    for name in ["漢".repeat(84), "😀".repeat(64)] {
        assert!(matches!(
            store.save(&name, "<A/>"),
            Err(BuildError::InvalidInput(_))
        ));
    }
    store.save(&"😀".repeat(62), "<A/>")?;
    store.save(&"a".repeat(251), "<A/>")?;
    Ok(())
}

#[test]
fn parameterizes_store_by_extension() -> TestResult {
    let dir = TempDir::new("json_store")?;
    let json_store = DocumentStore::new(&dir.0, "json");
    let xml_store = DocumentStore::new(&dir.0, BUILD_EXTENSION);

    json_store.create_folder("League")?;
    assert_eq!(
        json_store.save_new("League/ Bossing ", r#"{"ok":true}"#)?,
        "League/Bossing"
    );
    xml_store.save("League/Build", "<PathOfBuilding/>")?;

    assert!(dir.0.join("League/Bossing.json").is_file());
    assert!(dir.0.join("League/Build.xml").is_file());
    assert_eq!(json_store.load("League/Bossing")?, r#"{"ok":true}"#);

    let json_list = json_store.list()?;
    let json_paths: Vec<&str> = json_list.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(json_paths, ["League/Bossing"]);
    assert_eq!(build_paths(&xml_store)?, ["League/Build"]);

    // 250 + ".json" (5) = 255 fits; 251 + ".json" (5) = 256 is rejected.
    json_store.save(&"a".repeat(250), "{}")?;
    assert!(matches!(
        json_store.save(&"a".repeat(251), "{}"),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}
