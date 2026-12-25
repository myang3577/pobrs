//! Applies a data patch: the files of `data/` that changed since an older release. The result
//! counts only when its computed content ID is the one of the release.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::manifest::to_hex;
use super::staging::{CONTENT_ID_FILE, remove_path};
use super::{UpdateError, archive, download, macos};

/// The file in the `data/` folder of a patch that lists the removed files, one path from `data/`
/// on each line.
const REMOVED_FILE: &str = ".removed";
/// The folder in a staging folder that receives the patch.
const PATCH_DIR: &str = "patch";

/// Writes `<parent>/data` from the `installed` data folder and the patch archive at `payload`,
/// and checks that its content ID is `content_id`. It unpacks the patch in `work`. Each error is
/// an [`UpdateError::Verification`], so the updater downloads the full payload instead.
pub(super) fn apply(
    payload: &Path,
    installed: &Path,
    parent: &Path,
    work: &Path,
    content_id: &[u8; 32],
) -> Result<(), UpdateError> {
    let unpack = work.join(PATCH_DIR);
    let data = parent.join(archive::DATA_DIR);
    let result = archive::unpack_data(payload, &unpack)
        .map_err(|err| err.to_string())
        .and_then(|()| {
            patch(installed, &unpack.join(archive::DATA_DIR), &data).map_err(|err| err.to_string())
        });
    let _ = remove_path(&unpack);
    match result {
        Ok(actual) if actual == *content_id => Ok(()),
        Ok(actual) => Err(format!("the patched data has the ID {}", to_hex(&actual))),
        Err(err) => Err(format!("cannot apply the data patch: {err}")),
    }
    .map_err(UpdateError::Verification)
}

/// Copies `installed` to `data`, removes and replaces the files that `changes` names, and returns
/// the content ID of the result.
fn patch(installed: &Path, changes: &Path, data: &Path) -> io::Result<[u8; 32]> {
    let list = changes.join(REMOVED_FILE);
    let removed = fs::read_to_string(&list)?;
    fs::remove_file(&list)?;
    macos::clone_or_copy_dir(installed, data)?;
    for line in removed.lines() {
        let path = archive::prefixed_path(Path::new(line), archive::DATA_DIR)
            .and_then(|path| Some(path.strip_prefix(archive::DATA_DIR).ok()?.to_path_buf()))
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or_else(|| io::Error::other(format!("unsafe path {line}")))?;
        fs::remove_file(data.join(path))?;
    }
    for path in files(changes)? {
        let target = data.join(&path);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::rename(changes.join(&path), target)?;
    }
    content_id(data)
}

/// The content ID of the files in `data`, as `tools/package/data_content_id.sh` computes it.
pub(super) fn content_id(data: &Path) -> io::Result<[u8; 32]> {
    let mut lines = Vec::new();
    for path in files(data)? {
        if path == Path::new(CONTENT_ID_FILE) {
            continue;
        }
        let digest = download::digest(&mut File::open(data.join(&path))?)?;
        let mut name = Vec::new();
        for part in &path {
            name.push(
                part.to_str()
                    .ok_or_else(|| io::Error::other("a data file name is not UTF-8"))?,
            );
        }
        lines.push(format!("{} {}\n", name.join("/"), to_hex(&digest)));
    }
    lines.sort_unstable();
    Ok(Sha256::digest(lines.concat()).into())
}

/// The paths of all files below `root`, relative to it.
fn files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(root.join(&folder))? {
            let entry = entry?;
            let path = folder.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                pending.push(path);
            } else {
                files.push(path);
            }
        }
    }
    Ok(files)
}
