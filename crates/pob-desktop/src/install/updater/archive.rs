//! Unpacks the macOS update archive, `pobrs.app` in a `.tar.gz`, and checks the bundle.
//! It accepts only folders and regular files below `pobrs.app/`, so an entry cannot write
//! outside the staging folder or create a link.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;

use super::UpdateError;
use super::staging::{STAGED_BUNDLE, remove_path};

/// The folder in a staging folder that receives the archive before its check.
const UNPACK_DIR: &str = "unpack";
/// The top-level folder inside the shared data part archive.
const DATA_DIR: &str = "data";

/// Unpacks the full archive at `payload` into `<dir>/pobrs.app` and checks the bundle. On an
/// error, nothing of the archive stays in `dir`.
pub(super) fn unpack_bundle(payload: &Path, dir: &Path) -> Result<PathBuf, UpdateError> {
    let unpack = dir.join(UNPACK_DIR);
    let bundle = dir.join(STAGED_BUNDLE);
    let result = remove_path(&unpack)
        .and_then(|()| remove_path(&bundle))
        .map_err(|err| archive_error(&err))
        .and_then(|()| unpack_tar_gz(payload, &unpack, STAGED_BUNDLE))
        .and_then(|()| validate_bundle(&unpack.join(STAGED_BUNDLE)))
        .and_then(|()| {
            fs::rename(unpack.join(STAGED_BUNDLE), &bundle).map_err(|err| archive_error(&err))
        });
    // The unpack folder is empty after the rename. On an error, it holds the partial bundle.
    let _ = remove_path(&unpack);
    result.map(|()| bundle)
}

/// Unpacks the macOS program part at `payload` into `<unpack>/pobrs.app` and checks its
/// executable and `Info.plist`. Ensures `Contents/Resources` exists and `Contents/Resources/data`
/// is empty or absent so the caller can clone or unpack `data/` into it.
pub(super) fn unpack_program(payload: &Path, unpack: &Path) -> Result<PathBuf, UpdateError> {
    let bundle = unpack.join(STAGED_BUNDLE);
    let result = remove_path(unpack)
        .map_err(|err| archive_error(&err))
        .and_then(|()| unpack_tar_gz(payload, unpack, STAGED_BUNDLE))
        .and_then(|()| validate_program_files(&bundle))
        .and_then(|()| prepare_program_resources(&bundle));
    if result.is_err() {
        let _ = remove_path(unpack);
    }
    result.map(|()| bundle)
}

/// Unpacks the shared data part archive (`data/...`) into `<resources>/data`. On an error,
/// removes any partial `<resources>/data` folder.
pub(super) fn unpack_data(payload: &Path, resources: &Path) -> Result<(), UpdateError> {
    let data = resources.join(DATA_DIR);
    let result = remove_path(&data)
        .map_err(|err| archive_error(&err))
        .and_then(|()| unpack_tar_gz(payload, resources, DATA_DIR))
        .and_then(|()| {
            if data.is_dir() {
                Ok(())
            } else {
                Err(UpdateError::Archive(
                    "the data archive has no data folder".to_owned(),
                ))
            }
        });
    if result.is_err() {
        let _ = remove_path(&data);
    }
    result
}

/// Checks that `bundle` has the executable, `Info.plist`, and the game data of pobrs.
pub(super) fn validate_bundle(bundle: &Path) -> Result<(), UpdateError> {
    validate_program_files(bundle)?;
    if bundle.join("Contents/Resources/data").is_dir() {
        Ok(())
    } else {
        Err(UpdateError::Archive(
            "the app bundle has no Contents/Resources/data".to_owned(),
        ))
    }
}

fn validate_program_files(bundle: &Path) -> Result<(), UpdateError> {
    let contents = bundle.join("Contents");
    let executable = contents.join("MacOS").join("pobrs");
    let checks = [
        (is_executable(&executable), "Contents/MacOS/pobrs"),
        (contents.join("Info.plist").is_file(), "Contents/Info.plist"),
    ];
    match checks.iter().find(|(present, _)| !present) {
        Some((_, missing)) => Err(UpdateError::Archive(format!(
            "the app bundle has no {missing}"
        ))),
        None => Ok(()),
    }
}

fn prepare_program_resources(bundle: &Path) -> Result<(), UpdateError> {
    let resources = bundle.join("Contents/Resources");
    fs::create_dir_all(&resources).map_err(|err| archive_error(&err))?;
    let data = resources.join(DATA_DIR);
    match fs::symlink_metadata(&data) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(archive_error(&err)),
        Ok(meta) if meta.is_dir() => fs::remove_dir(&data).map_err(|_| {
            UpdateError::Archive(
                "the program archive already contains Contents/Resources/data".to_owned(),
            )
        }),
        Ok(_) => Err(UpdateError::Archive(
            "the program archive already contains Contents/Resources/data".to_owned(),
        )),
    }
}

fn unpack_tar_gz(payload: &Path, root: &Path, prefix: &str) -> Result<(), UpdateError> {
    let file = File::open(payload).map_err(|err| archive_error(&err))?;
    fs::create_dir_all(root).map_err(|err| archive_error(&err))?;
    let mut archive = tar::Archive::new(GzDecoder::new(BufReader::new(file)));
    for entry in archive.entries().map_err(|err| archive_error(&err))? {
        let mut entry = entry.map_err(|err| archive_error(&err))?;
        let kind = entry.header().entry_type();
        if kind.is_pax_global_extensions() {
            continue;
        }
        let name = entry.path().map_err(|err| archive_error(&err))?;
        let Some(relative) = prefixed_path(&name, prefix) else {
            return Err(UpdateError::Archive(format!(
                "unsafe entry {}",
                name.display()
            )));
        };
        let target = root.join(relative);
        if kind.is_dir() {
            fs::create_dir_all(&target).map_err(|err| archive_error(&err))?;
        } else if kind.is_file() {
            let mode = entry.header().mode().map_err(|err| archive_error(&err))?;
            write_file(&mut entry, &target, mode).map_err(|err| archive_error(&err))?;
        } else {
            return Err(UpdateError::Archive(format!(
                "entry {} is not a file or a folder",
                target.display()
            )));
        }
    }
    Ok(())
}

/// The path of an entry below `<prefix>/`, without `.` parts, or `None` when it is outside or
/// has a root, a prefix, or `..`.
fn prefixed_path(name: &Path, prefix: &str) -> Option<PathBuf> {
    let mut parts = PathBuf::new();
    for component in name.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    parts.starts_with(prefix).then_some(parts)
}

fn write_file(
    entry: &mut impl io::Read,
    target: &Path,
    #[cfg_attr(
        not(unix),
        expect(unused_variables, reason = "Windows files have no mode bits")
    )]
    mode: u32,
) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    io::copy(entry, &mut file)?;
    // Keep the execute bits of the entry, without set-id bits and write access for others.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode & 0o755))?;
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

fn archive_error(err: &io::Error) -> UpdateError {
    UpdateError::Archive(err.to_string())
}
