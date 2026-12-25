//! Streams a payload to disk and checks its size and SHA-256 digest as it arrives.

use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use super::error::IoContext;
use super::manifest::Asset;
use super::{UpdateError, UpdateTransport};

const CHUNK_BYTES: usize = 64 * 1024;

/// Downloads `asset` through `transport` to `path` and checks its optional `Content-Length`,
/// exact byte count, and SHA-256 digest. Calls `progress` with the bytes written for this asset.
pub(super) fn fetch(
    transport: &dyn UpdateTransport,
    asset: &Asset,
    path: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<(), UpdateError> {
    let response = transport
        .get(&asset.url)
        .map_err(|source| UpdateError::Network {
            url: asset.url.clone(),
            source,
        })?;
    if let Some(length) = response.content_length
        && length != asset.size
    {
        return Err(UpdateError::SizeMismatch {
            expected: asset.size,
            actual: length,
        });
    }
    let mut body = response.body;
    save(&mut body, path, asset, progress)
}

/// Writes `body` to `path` and calls `progress` with the byte count after each chunk. The file
/// stays only when its size and digest match `asset`; on any error it is removed.
pub(super) fn save(
    body: &mut dyn Read,
    path: &Path,
    asset: &Asset,
    progress: &mut dyn FnMut(u64),
) -> Result<(), UpdateError> {
    let result = write_checked(body, path, asset, progress);
    if result.is_err() {
        // The download error is the one to report. A missing file is fine.
        let _ = std::fs::remove_file(path);
    }
    result
}

fn write_checked(
    body: &mut dyn Read,
    path: &Path,
    asset: &Asset,
    progress: &mut dyn FnMut(u64),
) -> Result<(), UpdateError> {
    let file = File::create(path).context("cannot create the download file")?;
    let mut file = BufWriter::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; CHUNK_BYTES];
    let mut total: u64 = 0;
    loop {
        let read = match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(source) => {
                return Err(UpdateError::Network {
                    url: asset.url.clone(),
                    source,
                });
            }
        };
        total += read as u64;
        if total > asset.size {
            return Err(UpdateError::SizeMismatch {
                expected: asset.size,
                actual: total,
            });
        }
        let chunk = &buffer[..read];
        hasher.update(chunk);
        file.write_all(chunk)
            .context("cannot write the download file")?;
        progress(total);
    }
    if total != asset.size {
        return Err(UpdateError::SizeMismatch {
            expected: asset.size,
            actual: total,
        });
    }
    if hasher.finalize().as_slice() != asset.sha256 {
        return Err(UpdateError::ChecksumMismatch);
    }
    let file = file
        .into_inner()
        .map_err(io::IntoInnerError::into_error)
        .context("cannot write the download file")?;
    file.sync_all().context("cannot write the download file")
}

/// Whether the file at `path` has the size and SHA-256 digest of `asset`.
pub(super) fn matches(path: &Path, asset: &Asset) -> io::Result<bool> {
    let mut file = File::open(path)?;
    if file.metadata()?.len() != asset.size {
        return Ok(false);
    }
    Ok(digest(&mut file)? == asset.sha256)
}

/// The SHA-256 digest of the rest of `file`.
pub(super) fn digest(file: &mut File) -> io::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; CHUNK_BYTES];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => hasher.update(&buffer[..read]),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    Ok(hasher.finalize().into())
}
