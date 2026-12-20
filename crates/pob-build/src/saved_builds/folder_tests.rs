//! Tests for folders, renames, and copies of saved builds.

use pob_core::Game;

use super::tests::{TestResult, build_paths};
use super::*;
use crate::tests::TempDir;

fn folder_paths(store: &DocumentStore) -> Result<Vec<String>, BuildError> {
    Ok(store.list()?.folders.into_iter().map(|f| f.path).collect())
}

/// A store with one build in the builds directory and one in a folder of a folder.
fn store_with_folders(dir: &TempDir) -> Result<DocumentStore, BuildError> {
    let store = DocumentStore::new(dir.0.join("builds"), BUILD_EXTENSION);
    store.create_folder("A")?;
    store.create_folder("A/B")?;
    store.save_new("top", "<Top/>")?;
    store.save_new("A/B/deep", "<Deep/>")?;
    Ok(store)
}

/// Returns true for the error of a name that is taken.
fn is_taken<T>(result: &Result<T, BuildError>) -> bool {
    matches!(result, Err(BuildError::Storage(message)) if message.contains("already exists"))
}

#[test]
fn lists_builds_and_folders_with_the_character_of_each_build() -> TestResult {
    let dir = TempDir::new("list_folders")?;
    let store = store_with_folders(&dir)?;
    store.save(
        "top",
        "<?xml version=\"1.0\"?>\n<PathOfBuilding2>\n\t<Build\n level=\"92\" \
         ascendClassName=\"Invoker\" className=\"Monk\">",
    )?;
    store.save(
        "plain",
        "<PathOfBuilding><Build level=\"3\" className=\"Witch\" ascendClassName=\"None\"/>",
    )?;
    let list = store.list_builds()?;
    assert_eq!(folder_paths(&store)?, ["A", "A/B"]);
    let builds: Vec<_> = list
        .builds
        .iter()
        .map(|b| {
            (
                b.path.as_str(),
                b.game,
                b.level,
                b.class_name.as_deref(),
                b.ascend_class_name.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        builds,
        [
            ("A/B/deep", None, None, None, None),
            ("plain", Some(Game::Poe1), Some(3), Some("Witch"), None),
            (
                "top",
                Some(Game::Poe2),
                Some(92),
                Some("Monk"),
                Some("Invoker")
            ),
        ]
    );
    assert!(list.builds.iter().all(|build| build.modified.is_some()));
    Ok(())
}

#[test]
fn lists_and_loads_the_file_names_that_upstream_allows() -> TestResult {
    let dir = TempDir::new("upstream_names")?;
    let store = DocumentStore::new(&dir.0, BUILD_EXTENSION);
    for name in [".x", "a..b", " space ", "...a", "[1] (2) & 100%"] {
        fs::write(dir.0.join(format!("{name}.xml")), name)?;
        assert_eq!(store.load(name)?, name);
    }
    assert_eq!(
        build_paths(&store)?,
        [" space ", "...a", ".x", "[1] (2) & 100%", "a..b"]
    );
    store.rename(" space ", "trimmed ")?;
    store.delete(".x")?;
    assert_eq!(store.load("trimmed")?, " space ");
    Ok(())
}

#[test]
fn saves_loads_and_deletes_builds_in_folders() -> TestResult {
    let dir = TempDir::new("folder_builds")?;
    let store = store_with_folders(&dir)?;
    assert_eq!(store.load("A/B/deep")?, "<Deep/>");
    assert!(is_taken(&store.save_new("A/B/deep", "<New/>")));
    assert!(store.save_new("Missing/x", "<New/>").is_err());
    store.save("A/B/deep", "<New/>")?;
    assert_eq!(store.load("A/B/deep")?, "<New/>");
    store.delete("A/B/deep")?;
    assert_eq!(build_paths(&store)?, ["top"]);
    Ok(())
}

#[test]
fn save_makes_the_folder_of_the_build_again() -> TestResult {
    let dir = TempDir::new("folder_again")?;
    let store = store_with_folders(&dir)?;
    store.delete_folder("A")?;
    store.save("A/B/deep", "<Deep/>")?;
    assert_eq!(store.load("A/B/deep")?, "<Deep/>");
    Ok(())
}

#[test]
fn renames_moves_and_copies_builds_without_replacing_one() -> TestResult {
    let dir = TempDir::new("rename_build")?;
    let store = store_with_folders(&dir)?;
    assert_eq!(store.rename("top", "A/ moved ")?, "A/moved");
    assert_eq!(store.copy("A/moved", "copy")?, "copy");
    assert_eq!(store.load("copy")?, "<Top/>");
    assert_eq!(build_paths(&store)?, ["A/B/deep", "A/moved", "copy"]);

    assert!(is_taken(&store.rename("copy", "A/B/deep")));
    assert!(is_taken(&store.copy("copy", "A/B/deep")));
    assert!(is_taken(&store.copy("copy", "copy")));
    assert_eq!(store.load("A/B/deep")?, "<Deep/>");
    assert_eq!(store.load("copy")?, "<Top/>");
    assert!(store.rename("copy", "Missing/copy").is_err());
    assert!(store.rename("missing", "new").is_err());
    assert_eq!(store.rename("copy", "copy")?, "copy");
    assert_eq!(build_paths(&store)?, ["A/B/deep", "A/moved", "copy"]);
    Ok(())
}

#[test]
fn a_rename_can_change_only_the_case() -> TestResult {
    let dir = TempDir::new("rename_case")?;
    let store = store_with_folders(&dir)?;
    store.rename("top", "TOP")?;
    store.rename_folder("A", "a")?;
    assert_eq!(build_paths(&store)?, ["TOP", "a/B/deep"]);
    assert_eq!(store.load("TOP")?, "<Top/>");
    Ok(())
}

#[test]
fn renames_copies_and_deletes_folders() -> TestResult {
    let dir = TempDir::new("rename_folder")?;
    let store = store_with_folders(&dir)?;
    fs::write(store.dir().join("A/notes.txt"), "keep")?;
    assert_eq!(store.copy_folder("A", "C")?, "C");
    assert_eq!(store.rename_folder("C", "A/C")?, "A/C");
    assert_eq!(folder_paths(&store)?, ["A", "A/B", "A/C", "A/C/B"]);
    assert_eq!(
        fs::read_to_string(store.dir().join("A/C/notes.txt"))?,
        "keep"
    );
    assert!(is_taken(&store.rename_folder("A/B", "A/C")));
    assert!(is_taken(&store.copy_folder("A/B", "A/C")));
    assert!(is_taken(&store.create_folder("A/B")));
    for inside in ["A/B/A", "A/X"] {
        assert!(store.rename_folder("A", inside).is_err());
        assert!(store.copy_folder("A", inside).is_err());
    }
    store.delete_folder("A")?;
    assert_eq!(folder_paths(&store)?, Vec::<String>::new());
    assert_eq!(build_paths(&store)?, ["top"]);
    Ok(())
}

#[test]
fn a_folder_cannot_go_into_itself_with_the_case_of_another_name() -> TestResult {
    let dir = TempDir::new("folder_case_inside")?;
    let store = store_with_folders(&dir)?;
    // A file system that ignores case has the folder `A` also as `a`.
    let ignores_case = store.dir().join("a").is_dir();
    for inside in ["a/x", "a/B/x"] {
        let copied = store.copy_folder("A", inside);
        let renamed = store.rename_folder("A", inside);
        for result in [copied, renamed] {
            assert!(result.is_err(), "{inside}");
            if ignores_case {
                assert!(
                    matches!(&result, Err(BuildError::InvalidInput(message)) if message.contains("itself")),
                    "{inside}: {result:?}"
                );
            }
        }
    }
    assert_eq!(folder_paths(&store)?, ["A", "A/B"]);
    assert_eq!(build_paths(&store)?, ["A/B/deep", "top"]);
    Ok(())
}

#[test]
fn folder_paths_cannot_leave_the_builds_directory() -> TestResult {
    let dir = TempDir::new("folder_escape")?;
    let store = store_with_folders(&dir)?;
    fs::create_dir(dir.0.join("outside"))?;
    for bad in [
        "",
        "/",
        ".",
        "..",
        "../outside",
        "A/../../outside",
        "A/",
        "c:x",
    ] {
        assert!(store.create_folder(bad).is_err(), "create {bad:?}");
        assert!(store.delete_folder(bad).is_err(), "delete {bad:?}");
        assert!(store.rename_folder(bad, "x").is_err(), "from {bad:?}");
        assert!(store.rename_folder("A", bad).is_err(), "to {bad:?}");
        assert!(store.copy_folder(bad, "x").is_err(), "copy {bad:?}");
        assert!(store.rename("top", bad).is_err(), "build to {bad:?}");
        assert!(store.copy("top", bad).is_err(), "build copy {bad:?}");
    }
    assert!(dir.0.join("outside").exists());
    assert_eq!(build_paths(&store)?, ["A/B/deep", "top"]);
    Ok(())
}

#[cfg(unix)]
#[test]
fn folders_behind_symlinks_are_not_used() -> TestResult {
    let dir = TempDir::new("folder_symlink")?;
    let store = store_with_folders(&dir)?;
    let outside = dir.0.join("outside");
    fs::create_dir(&outside)?;
    fs::write(outside.join("secret.xml"), "<Secret/>")?;
    std::os::unix::fs::symlink(&outside, store.dir().join("link"))?;

    assert_eq!(folder_paths(&store)?, ["A", "A/B"]);
    assert!(store.load("link/secret").is_err());
    assert!(store.save("link/secret", "<X/>").is_err());
    assert!(store.save_new("link/new", "<X/>").is_err());
    assert!(store.delete("link/secret").is_err());
    assert!(store.rename("top", "link/top").is_err());
    assert!(store.create_folder("link/new").is_err());
    assert!(store.delete_folder("link").is_err());
    assert!(store.copy_folder("link", "stolen").is_err());
    store.delete_folder("A")?;
    assert_eq!(fs::read_to_string(outside.join("secret.xml"))?, "<Secret/>");
    Ok(())
}
