//! The macOS update archive: safe unpacking and the bundle check.

use std::fs;

use flate2::Compression;
use flate2::write::GzEncoder;
use pob_fixtures::DesktopFixture;

use super::super::UpdateError;
use super::super::archive::{
    unpack_bundle, unpack_data, unpack_program, unpack_windows_program, validate_bundle,
};
use super::{
    DATA_PAYLOAD, MACOS_PAYLOAD, MACOS_PROGRAM_PAYLOAD, TestResult, WINDOWS_PROGRAM_PAYLOAD, names,
};

const EXE: &str = "pobrs.app/Contents/MacOS/pobrs";
const PLIST: &str = "pobrs.app/Contents/Info.plist";
const DATA: &str = "pobrs.app/Contents/Resources/data/";

/// One tar entry: its raw name, its type, and the link target of a link.
struct Entry<'a> {
    name: &'a str,
    kind: tar::EntryType,
    link: Option<&'a str>,
}

const fn file(name: &str) -> Entry<'_> {
    Entry {
        name,
        kind: tar::EntryType::Regular,
        link: None,
    }
}

const fn dir(name: &str) -> Entry<'_> {
    Entry {
        name,
        kind: tar::EntryType::Directory,
        link: None,
    }
}

const fn link<'a>(name: &'a str, kind: tar::EntryType, target: &'a str) -> Entry<'a> {
    Entry {
        name,
        kind,
        link: Some(target),
    }
}

/// A `.tar.gz` with `entries`. It writes each name into the header as is, so a name can have
/// `..` or a root, which `tar::Builder` refuses.
fn tar_gz(entries: &[Entry<'_>]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    for entry in entries {
        let mut header = tar::Header::new_gnu();
        header.as_mut_bytes()[..entry.name.len()].copy_from_slice(entry.name.as_bytes());
        header.set_entry_type(entry.kind);
        header.set_mode(0o4777);
        let body: &[u8] = if entry.kind == tar::EntryType::Regular {
            b"payload"
        } else {
            b""
        };
        header.set_size(body.len() as u64);
        if let Some(link) = entry.link {
            header.set_link_name(link)?;
        }
        header.set_cksum();
        builder.append(&header, body)?;
    }
    Ok(builder.into_inner()?.finish()?)
}

/// Unpacks `archive` into a new staging folder and returns the folder and the result.
fn unpack(
    fixture: &DesktopFixture,
    archive: &[u8],
) -> Result<(std::path::PathBuf, Result<(), UpdateError>), Box<dyn std::error::Error>> {
    let stage = fixture.root().join("stage");
    fs::create_dir_all(&stage)?;
    let payload = fixture.root().join("payload.tar.gz");
    fs::write(&payload, archive)?;
    let result = unpack_bundle(&payload, &stage).map(drop);
    Ok((stage, result))
}

#[test]
fn the_release_archive_unpacks_to_a_checked_bundle() -> TestResult {
    let fixture = DesktopFixture::new("updater_archive")?;
    let (stage, result) = unpack(&fixture, MACOS_PAYLOAD)?;
    result?;
    assert_eq!(names(&stage), ["pobrs.app"], "only the bundle stays");
    let bundle = stage.join("pobrs.app");
    validate_bundle(&bundle)?;
    assert!(
        bundle
            .join("Contents/Resources/data/assets/Coward's Chains.webp")
            .is_file(),
        "names with spaces and quotes unpack"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode =
            |path: &str| fs::metadata(bundle.join(path)).map(|meta| meta.permissions().mode());
        assert_eq!(mode("Contents/MacOS/pobrs")? & 0o777, 0o755);
        assert_eq!(mode("Contents/Info.plist")? & 0o777, 0o644);
    }
    Ok(())
}

#[test]
fn unsafe_entries_are_refused_and_leave_nothing() -> TestResult {
    let fixture = DesktopFixture::new("updater_archive_unsafe")?;
    let cases = [
        vec![file("../escape")],
        vec![file("/absolute")],
        vec![file("pobrs.app/../../escape")],
        vec![file("other.app/Contents/MacOS/pobrs")],
        vec![file("pobrs.appx/file")],
        vec![link(
            "pobrs.app/link",
            tar::EntryType::Symlink,
            "../../escape",
        )],
        vec![link("pobrs.app/hard", tar::EntryType::Link, "/etc/passwd")],
        vec![file(EXE), file(EXE)],
    ];
    for entries in cases {
        let name = entries.last().map_or("", |entry| entry.name);
        let (stage, result) = unpack(&fixture, &tar_gz(&entries)?)?;
        assert!(matches!(result, Err(UpdateError::Archive(_))), "{name}");
        assert_eq!(names(&stage), Vec::<String>::new(), "{name} leaves nothing");
    }
    assert!(!fixture.root().join("escape").exists());
    assert!(
        !fixture
            .root()
            .parent()
            .is_some_and(|dir| dir.join("escape").exists())
    );
    Ok(())
}

#[test]
fn a_bundle_without_its_executable_plist_or_data_is_refused() -> TestResult {
    let fixture = DesktopFixture::new("updater_archive_incomplete")?;
    let cases = [
        vec![file(PLIST), dir(DATA)],
        vec![file(EXE), dir(DATA)],
        vec![file(EXE), file(PLIST)],
        vec![
            dir("pobrs.app/Contents/MacOS/pobrs"),
            file(PLIST),
            dir(DATA),
        ],
    ];
    for entries in cases {
        let (stage, result) = unpack(&fixture, &tar_gz(&entries)?)?;
        assert!(matches!(result, Err(UpdateError::Archive(_))));
        assert!(!stage.join("pobrs.app").exists());
    }
    let (_, complete) = unpack(&fixture, &tar_gz(&[file(EXE), file(PLIST), dir(DATA)])?)?;
    complete?;
    Ok(())
}

#[test]
fn an_archive_that_is_not_gzip_is_refused() -> TestResult {
    let fixture = DesktopFixture::new("updater_archive_garbage")?;
    let (stage, result) = unpack(&fixture, b"not an archive")?;
    assert!(matches!(result, Err(UpdateError::Archive(_))));
    assert_eq!(names(&stage), Vec::<String>::new());
    Ok(())
}

#[test]
fn program_and_data_archives_unpack_and_assemble_a_valid_bundle() -> TestResult {
    let fixture = DesktopFixture::new("updater_archive_parts")?;
    let unpack = fixture.root().join("unpack");
    let program_tar = fixture.root().join("program.tar.gz");
    let data_tar = fixture.root().join("data.tar.gz");
    fs::write(&program_tar, MACOS_PROGRAM_PAYLOAD)?;
    fs::write(&data_tar, DATA_PAYLOAD)?;

    let bundle = unpack_program(&program_tar, &unpack)?;
    assert!(!bundle.join("Contents/Resources/data").exists());
    unpack_data(&data_tar, &bundle.join("Contents/Resources"))?;
    validate_bundle(&bundle)?;
    assert!(
        bundle
            .join("Contents/Resources/data/assets/Coward's Chains.webp")
            .is_file()
    );
    assert!(bundle.join("Contents/Resources/data/.content-id").is_file());
    Ok(())
}

#[test]
fn program_archive_refuses_non_empty_data_folder_and_allows_empty_one() -> TestResult {
    let fixture = DesktopFixture::new("updater_archive_program_data")?;
    let unpack = fixture.root().join("unpack");
    let payload = fixture.root().join("program.tar.gz");

    fs::write(
        &payload,
        tar_gz(&[
            file(EXE),
            file(PLIST),
            file("pobrs.app/Contents/Resources/data/x"),
        ])?,
    )?;
    assert!(matches!(
        unpack_program(&payload, &unpack),
        Err(UpdateError::Archive(_))
    ));
    assert!(!unpack.exists());

    fs::write(&payload, tar_gz(&[file(EXE), file(PLIST), dir(DATA)])?)?;
    let bundle = unpack_program(&payload, &unpack)?;
    assert!(!bundle.join("Contents/Resources/data").exists());
    Ok(())
}

#[test]
fn data_archive_refuses_unsafe_entries_and_missing_data_folder() -> TestResult {
    let fixture = DesktopFixture::new("updater_archive_data_unsafe")?;
    let cases = [
        vec![file("../escape")],
        vec![file("/absolute")],
        vec![file("data/../escape")],
        vec![file("data2/file")],
        vec![file("pobrs.app/Contents/Resources/data/file")],
        vec![link("data/link", tar::EntryType::Symlink, "../../escape")],
        vec![file("data/dup"), file("data/dup")],
        vec![],
    ];
    for entries in cases {
        let name = entries.last().map_or("<empty>", |entry| entry.name);
        let resources = fixture.root().join("resources");
        fs::create_dir_all(&resources)?;
        let payload = fixture.root().join("data.tar.gz");
        fs::write(&payload, tar_gz(&entries)?)?;
        let result = unpack_data(&payload, &resources);
        assert!(matches!(result, Err(UpdateError::Archive(_))), "{name}");
        assert!(
            !resources.join("data").exists(),
            "{name} leaves no data dir"
        );
    }
    Ok(())
}

#[test]
fn windows_program_archive_unpacks_both_executables_and_refuses_unsafe_or_incomplete_entries()
-> TestResult {
    let fixture = DesktopFixture::new("updater_archive_win_program")?;
    let dest = fixture.root().join("valid");
    let payload = fixture.root().join("win-program.tar.gz");
    fs::write(&payload, WINDOWS_PROGRAM_PAYLOAD)?;
    unpack_windows_program(&payload, &dest)?;
    assert_eq!(names(&dest), ["pobrs-update.exe", "pobrs.exe"]);

    let bad_cases = [
        vec![file("pobrs.exe")],
        vec![file("pobrs-update.exe")],
        vec![
            file("pobrs.exe"),
            file("pobrs-update.exe"),
            file("extra.dll"),
        ],
        vec![
            file("pobrs.exe"),
            file("pobrs-update.exe"),
            file("../escape"),
        ],
        vec![
            file("pobrs.exe"),
            file("pobrs-update.exe"),
            file("sub/a.exe"),
        ],
        vec![
            file("pobrs.exe"),
            link("pobrs-update.exe", tar::EntryType::Symlink, "pobrs.exe"),
        ],
        vec![
            file("pobrs.exe"),
            file("pobrs.exe"),
            file("pobrs-update.exe"),
        ],
    ];
    for entries in bad_cases {
        let name = entries.last().map_or("<empty>", |entry| entry.name);
        let stage = fixture.root().join("bad");
        fs::create_dir_all(&stage)?;
        fs::write(&payload, tar_gz(&entries)?)?;
        let result = unpack_windows_program(&payload, &stage);
        assert!(matches!(result, Err(UpdateError::Archive(_))), "{name}");
        assert_eq!(names(&stage), Vec::<String>::new(), "{name} leaves nothing");
    }
    Ok(())
}
