//! The `Content.ggpk` pack of the standalone client.
//!
//! The pack is a tree of records. Each record starts with its byte length (`u32`) and a tag:
//! `GGPK` (the header), `PDIR` (a folder), `FILE`, or `FREE` (unused space). Version 3 packs store
//! names in `UTF-16LE`; version 4 packs (macOS) store them in `UTF-32LE`.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::Mutex;

use sha2::{Digest as _, Sha256};

use crate::error::Error;
use crate::reader::Reader;

const HASH_LEN: usize = 32;
/// The bytes to read at a time for the `SHA-256` of a file.
const HASH_CHUNK_LEN: usize = 1 << 20;

/// A read-only `Content.ggpk` pack.
pub(crate) struct Ggpk {
    file: File,
    /// The byte length of the pack. Reads past it fail before they allocate.
    len: u64,
    version: u32,
    root: u64,
    folders: Mutex<HashMap<u64, Vec<Entry>>>,
}

#[derive(Debug, Clone)]
struct Entry {
    name: String,
    offset: u64,
    is_folder: bool,
}

/// The data of one `FILE` record.
#[derive(Debug, Clone, Copy)]
struct FileData {
    offset: u64,
    len: usize,
    /// The `SHA-256` that the client expects of the data.
    hash: [u8; HASH_LEN],
}

impl Ggpk {
    /// Opens a pack read-only and reads its header.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be opened or does not start with a `GGPK` record.
    pub(crate) fn open(path: &Path) -> Result<Self, Error> {
        let file = File::open(path).map_err(|err| Error::io(path.display().to_string(), err))?;
        let len = file
            .metadata()
            .map_err(|err| Error::io(path.display().to_string(), err))?
            .len();
        let mut head = [0u8; 28];
        read_exact_at(&file, &mut head, 0)?;
        let mut reader = Reader::new(&head);
        let _len = reader.u32()?;
        if &reader.array::<4>()? != b"GGPK" {
            return Err(Error::format("missing GGPK tag"));
        }
        let version = reader.u32()?;
        if !matches!(version, 3 | 4) {
            return Err(Error::format(format!("unsupported GGPK version {version}")));
        }
        let root = reader.u64()?;
        Ok(Self {
            file,
            len,
            version,
            root,
            folders: Mutex::new(HashMap::new()),
        })
    }

    /// Reads a file by its path in the pack (for example `Bundles2/_.index.bin`).
    ///
    /// # Errors
    ///
    /// Returns an error if the path is not in the pack or a read fails.
    pub(crate) fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        let data = self.find_file(path)?;
        self.read_at(data.offset, data.len)
    }

    /// Reads `len` bytes at `offset` of a file in the pack.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is not in the pack, the range is past the end of the file,
    /// or a read fails.
    pub(crate) fn read_range(
        &self,
        path: &str,
        offset: usize,
        len: usize,
    ) -> Result<Vec<u8>, Error> {
        let data = self.find_file(path)?;
        if offset.checked_add(len).is_none_or(|end| end > data.len) {
            return Err(Error::format(format!("range past the end of {path}")));
        }
        self.read_at(data.offset + to_u64(offset)?, len)
    }

    /// Reads `len` bytes at `offset` of the pack. It checks the range before it allocates.
    fn read_at(&self, offset: u64, len: usize) -> Result<Vec<u8>, Error> {
        if offset
            .checked_add(to_u64(len)?)
            .is_none_or(|end| end > self.len)
        {
            return Err(Error::format(format!(
                "read of {len} bytes at {offset} is past the end of Content.ggpk ({})",
                self.len
            )));
        }
        let mut out = vec![0; len];
        read_exact_at(&self.file, &mut out, offset)?;
        Ok(out)
    }

    /// Checks the data of each file directly in the folder `path` with the `SHA-256` of its record.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UpdateNotFinished`] for the first file that differs, and another error if
    /// the path is not a folder of the pack or a read fails.
    pub(crate) fn verify_folder(&self, path: &str) -> Result<(), Error> {
        let not_found = || Error::NotFound(path.to_owned());
        let mut folder = self.root_folder()?;
        for part in path.split('/') {
            folder = self
                .folder_entries(folder)?
                .iter()
                .find(|entry| entry.is_folder && entry.name.eq_ignore_ascii_case(part))
                .ok_or_else(not_found)?
                .offset;
        }
        for entry in self.folder_entries(folder)? {
            if entry.is_folder {
                continue;
            }
            let data = self.file_data(entry.offset)?;
            if self.sha256(data)? != data.hash {
                return Err(Error::UpdateNotFinished(format!("{path}/{}", entry.name)));
            }
        }
        Ok(())
    }

    fn sha256(&self, data: FileData) -> Result<[u8; HASH_LEN], Error> {
        let mut hasher = Sha256::new();
        for start in (0..data.len).step_by(HASH_CHUNK_LEN) {
            let len = HASH_CHUNK_LEN.min(data.len - start);
            hasher.update(self.read_at(data.offset + to_u64(start)?, len)?);
        }
        Ok(hasher.finalize().into())
    }

    fn find_file(&self, path: &str) -> Result<FileData, Error> {
        let not_found = || Error::NotFound(path.to_owned());
        let mut folder = self.root_folder()?;
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            let entries = self.folder_entries(folder)?;
            let entry = entries
                .iter()
                .find(|entry| entry.name.eq_ignore_ascii_case(part))
                .ok_or_else(not_found)?;
            if parts.peek().is_none() {
                if entry.is_folder {
                    return Err(not_found());
                }
                return self.file_data(entry.offset);
            }
            if !entry.is_folder {
                return Err(not_found());
            }
            folder = entry.offset;
        }
        Err(not_found())
    }

    /// The root `PDIR` record. The header points to it; its name is empty.
    fn root_folder(&self) -> Result<u64, Error> {
        let (_, tag) = self.record_head(self.root)?;
        if &tag != b"PDIR" {
            return Err(Error::format("GGPK root is not a PDIR record"));
        }
        Ok(self.root)
    }

    fn record_head(&self, offset: u64) -> Result<(usize, [u8; 4]), Error> {
        let mut head = [0u8; 8];
        read_exact_at(&self.file, &mut head, offset)?;
        let mut reader = Reader::new(&head);
        Ok((reader.len_u32()?, reader.array()?))
    }

    const fn char_width(&self) -> usize {
        if self.version == 4 { 4 } else { 2 }
    }

    fn folder_entries(&self, offset: u64) -> Result<Vec<Entry>, Error> {
        if let Some(entries) = self.lock_folders().get(&offset) {
            return Ok(entries.clone());
        }
        let (len, tag) = self.record_head(offset)?;
        if &tag != b"PDIR" {
            return Err(Error::format(format!("record at {offset} is not a PDIR")));
        }
        let record = self.read_at(offset, len)?;
        let mut reader = Reader::new(&record);
        reader.bytes(8)?;
        let name_chars = reader.len_u32()?;
        // A child is a name hash and an offset.
        let count = reader.count(12)?;
        reader.bytes(HASH_LEN)?;
        reader.bytes(name_chars * self.char_width())?;
        let mut children = Vec::with_capacity(count);
        for _ in 0..count {
            let _name_hash = reader.u32()?;
            children.push(reader.u64()?);
        }
        let mut entries = Vec::with_capacity(count);
        for child in children {
            let (name, is_folder) = self.entry_name(child)?;
            entries.push(Entry {
                name,
                offset: child,
                is_folder,
            });
        }
        self.lock_folders().insert(offset, entries.clone());
        Ok(entries)
    }

    fn lock_folders(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Vec<Entry>>> {
        self.folders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Reads the name of a `PDIR` or `FILE` record.
    fn entry_name(&self, offset: u64) -> Result<(String, bool), Error> {
        // Tag, name length, and (for PDIR) the entry count come before the hash and the name.
        let mut head = [0u8; 16];
        read_exact_at(&self.file, &mut head, offset)?;
        let mut reader = Reader::new(&head);
        let _len = reader.u32()?;
        let tag = reader.array::<4>()?;
        let name_chars = reader.len_u32()?;
        let (is_folder, name_at) = match &tag {
            b"PDIR" => (true, 16 + HASH_LEN),
            b"FILE" => (false, 12 + HASH_LEN),
            _ => return Err(Error::format(format!("record at {offset} has tag {tag:?}"))),
        };
        let raw = self.read_at(
            offset + to_u64(name_at)?,
            name_chars.saturating_mul(self.char_width()),
        )?;
        Ok((decode_name(&raw, self.char_width())?, is_folder))
    }

    fn file_data(&self, offset: u64) -> Result<FileData, Error> {
        let mut head = [0u8; 12 + HASH_LEN];
        read_exact_at(&self.file, &mut head, offset)?;
        let mut reader = Reader::new(&head);
        let len = reader.len_u32()?;
        if &reader.array::<4>()? != b"FILE" {
            return Err(Error::format(format!("record at {offset} is not a FILE")));
        }
        let name_chars = reader.len_u32()?;
        let hash = reader.array()?;
        let head_len = 12 + HASH_LEN + name_chars * self.char_width();
        let data_len = len
            .checked_sub(head_len)
            .ok_or_else(|| Error::format("FILE record is shorter than its header"))?;
        Ok(FileData {
            offset: offset + to_u64(head_len)?,
            len: data_len,
            hash,
        })
    }
}

fn to_u64(value: usize) -> Result<u64, Error> {
    u64::try_from(value).map_err(|_| Error::format("value does not fit in u64"))
}

fn decode_name(raw: &[u8], width: usize) -> Result<String, Error> {
    let units = raw.chunks_exact(width);
    let mut name = String::new();
    if width == 4 {
        for unit in units {
            let code = u32::from_le_bytes([unit[0], unit[1], unit[2], unit[3]]);
            if code == 0 {
                break;
            }
            name.push(char::from_u32(code).ok_or_else(|| Error::format("bad UTF-32 name"))?);
        }
    } else {
        let codes = units
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .take_while(|code| *code != 0);
        for ch in char::decode_utf16(codes) {
            name.push(ch.map_err(|_| Error::format("bad UTF-16 name"))?);
        }
    }
    Ok(name)
}

#[cfg(unix)]
fn read_exact_at(file: &File, buf: &mut [u8], offset: u64) -> Result<(), Error> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(buf, offset)
        .map_err(|err| Error::io(format!("Content.ggpk at {offset}"), err))
}

#[cfg(windows)]
fn read_exact_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> Result<(), Error> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let read = file
            .seek_read(buf, offset)
            .map_err(|err| Error::io(format!("Content.ggpk at {offset}"), err))?;
        if read == 0 {
            return Err(Error::format(format!("Content.ggpk ends before {offset}")));
        }
        buf = &mut buf[read..];
        offset += read as u64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::decode_name;

    #[test]
    fn decodes_utf16_and_utf32_names() {
        let utf16: Vec<u8> = "Bundles2\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let utf32: Vec<u8> = "Bundles2\0"
            .chars()
            .flat_map(|ch| u32::from(ch).to_le_bytes())
            .collect();
        assert_eq!(decode_name(&utf16, 2).ok().as_deref(), Some("Bundles2"));
        assert_eq!(decode_name(&utf32, 4).ok().as_deref(), Some("Bundles2"));
    }
}
