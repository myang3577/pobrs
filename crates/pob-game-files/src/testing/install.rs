//! A synthetic install: one data bundle, the bundle index, and a `Content.ggpk` pack or a Steam
//! folder around them.

use std::fs;
use std::io;
use std::path::Path;

use sha2::{Digest as _, Sha256};

use crate::index::path_hash;
use crate::source::INDEX_PATH;

/// The block size of the synthetic bundles. It is small, so that tests read across blocks.
const GRANULARITY: usize = 64;
/// The folder of the data bundle in `Bundles2`. The client keeps most bundles in subfolders.
const DATA_FOLDER: &str = "Folders";
const DATA_BUNDLE: &str = "Folders/Data";
/// The header of a stored (uncompressed) Kraken block.
const STORED_BLOCK: [u8; 2] = [0x4C, 0x06];
const HASH_LEN: usize = 32;

/// How [`write_install`] stores the `Bundles2` folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// A `Content.ggpk` pack of version 3 (`UTF-16` names, Windows).
    GgpkV3,
    /// A `Content.ggpk` pack of version 4 (`UTF-32` names, macOS).
    GgpkV4,
    /// A folder that holds `Bundles2` (Steam).
    Folder,
}

/// Writes an install that holds `files` (path and bytes) into `dir`. It writes
/// `dir/Content.ggpk` for a pack layout, or `dir/Bundles2` for the folder layout.
///
/// # Errors
///
/// Returns an error if a write fails.
pub fn write_install(dir: &Path, layout: Layout, files: &[(&str, &[u8])]) -> io::Result<()> {
    let mut data = Vec::new();
    let mut locations = Vec::new();
    for (path, bytes) in files {
        locations.push((path_hash(path), to_u32(data.len()), to_u32(bytes.len())));
        data.extend_from_slice(bytes);
    }
    let paths: Vec<&str> = files.iter().map(|(path, _)| *path).collect();
    let index = stored_bundle(&index_bytes(&locations, &data, &paths));
    let data_name = format!("Bundles2/{DATA_BUNDLE}.bundle.bin");
    let bundles = [
        (INDEX_PATH, index),
        (data_name.as_str(), stored_bundle(&data)),
    ];
    match layout {
        Layout::Folder => {
            fs::create_dir_all(dir.join("Bundles2").join(DATA_FOLDER))?;
            for (path, bytes) in &bundles {
                fs::write(dir.join(path), bytes)?;
            }
            Ok(())
        }
        Layout::GgpkV3 => fs::write(dir.join("Content.ggpk"), ggpk(3, &bundles)),
        Layout::GgpkV4 => fs::write(dir.join("Content.ggpk"), ggpk(4, &bundles)),
    }
}

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn push_u32(out: &mut Vec<u8>, value: usize) {
    out.extend_from_slice(&to_u32(value).to_le_bytes());
}

/// A bundle of `data` in stored blocks of [`GRANULARITY`] bytes.
#[must_use]
pub fn stored_bundle(data: &[u8]) -> Vec<u8> {
    let blocks: Vec<&[u8]> = data.chunks(GRANULARITY).collect();
    let payload_len: usize = blocks.iter().map(|block| block.len() + 2).sum();
    let mut out = Vec::new();
    push_u32(&mut out, data.len());
    push_u32(&mut out, payload_len);
    push_u32(&mut out, 48 + blocks.len() * 4);
    push_u32(&mut out, 8);
    push_u32(&mut out, 1);
    out.extend_from_slice(&(data.len() as u64).to_le_bytes());
    out.extend_from_slice(&(payload_len as u64).to_le_bytes());
    push_u32(&mut out, blocks.len());
    push_u32(&mut out, GRANULARITY);
    out.extend_from_slice(&[0; 16]);
    for block in &blocks {
        push_u32(&mut out, block.len() + 2);
    }
    for block in &blocks {
        out.extend_from_slice(&STORED_BLOCK);
        out.extend_from_slice(block);
    }
    out
}

/// The decompressed bundle index: one data bundle, the files, and one folder of the path list.
fn index_bytes(locations: &[(u64, u32, u32)], data: &[u8], paths: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 1);
    push_u32(&mut out, DATA_BUNDLE.len());
    out.extend_from_slice(DATA_BUNDLE.as_bytes());
    push_u32(&mut out, data.len());
    push_u32(&mut out, locations.len());
    for (hash, offset, len) in locations {
        out.extend_from_slice(&hash.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
    }
    // The path list: an empty base, then each path as a tail of that base.
    let mut list = Vec::new();
    for word in [0, 1] {
        push_u32(&mut list, word);
    }
    list.push(0);
    push_u32(&mut list, 0);
    for path in paths {
        push_u32(&mut list, 1);
        list.extend_from_slice(path.as_bytes());
        list.push(0);
    }
    push_u32(&mut out, 1);
    out.extend_from_slice(&0u64.to_le_bytes());
    push_u32(&mut out, 0);
    push_u32(&mut out, list.len());
    push_u32(&mut out, list.len());
    out.extend_from_slice(&stored_bundle(&list));
    out
}

/// A pack with the folders of the index bundle and the data bundle, and a `FILE` record for each.
fn ggpk(version: u32, [index, data]: &[(&str, Vec<u8>); 2]) -> Vec<u8> {
    let width = if version == 4 { 4 } else { 2 };
    let name_len = |name: &str| (name.chars().count() + 1) * width;
    let folder_len = |name: &str, count: usize| 16 + HASH_LEN + name_len(name) + count * 12;
    let file_name = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
    let file_len =
        |(path, bytes): &(&str, Vec<u8>)| 12 + HASH_LEN + name_len(&file_name(path)) + bytes.len();
    let root_at = 28;
    let bundles_at = root_at + folder_len("", 1);
    let data_folder_at = bundles_at + folder_len("Bundles2", 2);
    let index_at = data_folder_at + folder_len(DATA_FOLDER, 1);
    let data_at = index_at + file_len(index);
    let mut out = Vec::new();
    push_u32(&mut out, 28);
    out.extend_from_slice(b"GGPK");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(root_at as u64).to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    folder(&mut out, width, "", &[bundles_at]);
    folder(&mut out, width, "Bundles2", &[index_at, data_folder_at]);
    folder(&mut out, width, DATA_FOLDER, &[data_at]);
    for file in [index, data] {
        let name = file_name(file.0);
        push_u32(&mut out, file_len(file));
        out.extend_from_slice(b"FILE");
        push_u32(&mut out, name.chars().count() + 1);
        out.extend_from_slice(&Sha256::digest(&file.1));
        push_name(&mut out, width, &name);
        out.extend_from_slice(&file.1);
    }
    out
}

fn folder(out: &mut Vec<u8>, width: usize, name: &str, children: &[usize]) {
    let name_bytes = (name.chars().count() + 1) * width;
    push_u32(out, 16 + HASH_LEN + name_bytes + children.len() * 12);
    out.extend_from_slice(b"PDIR");
    push_u32(out, name.chars().count() + 1);
    push_u32(out, children.len());
    out.extend_from_slice(&[0; HASH_LEN]);
    push_name(out, width, name);
    for child in children {
        push_u32(out, 0);
        out.extend_from_slice(&(*child as u64).to_le_bytes());
    }
}

fn push_name(out: &mut Vec<u8>, width: usize, name: &str) {
    for ch in name.chars().chain(['\0']) {
        let code = u32::from(ch);
        if width == 4 {
            out.extend_from_slice(&code.to_le_bytes());
        } else {
            out.extend_from_slice(&u16::try_from(code).unwrap_or(0).to_le_bytes());
        }
    }
}
