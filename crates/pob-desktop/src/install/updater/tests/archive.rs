//! The macOS update archive: safe unpacking and the bundle check.

use std::fs;

use flate2::Compression;
use flate2::write::GzEncoder;
use pob_fixtures::DesktopFixture;

use super::super::UpdateError;
use super::super::archive::{unpack_bundle, validate_bundle};
use super::{MACOS_PAYLOAD, TestResult, names};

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
    let link = |name, kind, target| Entry {
        name,
        kind,
        link: Some(target),
    };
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
