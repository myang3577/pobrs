//! The bundle index (`Bundles2/_.index.bin`): the bundle names, a location for each file path
//! hash, and the compressed path list.

use crate::bundle::decompress_all;
use crate::error::Error;
use crate::reader::Reader;
use crate::source::INDEX_PATH;

/// A file record: the path hash, the bundle, the offset, and the length.
const FILE_RECORD_LEN: usize = 20;
/// A folder record: the hash, the offset, the length, and the recursive length.
const FOLDER_RECORD_LEN: usize = 20;

/// Where a file is: a byte range of a decompressed bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileLocation {
    /// The index of the bundle in [`BundleIndex::bundle_name`].
    pub(crate) bundle: u32,
    /// The byte offset in the decompressed bundle.
    pub(crate) offset: u32,
    /// The byte length of the file.
    pub(crate) len: u32,
}

/// The parsed bundle index.
pub(crate) struct BundleIndex {
    bundles: Vec<String>,
    /// The location of each file, sorted by path hash. A game has about 5 million files, so the
    /// table uses a sorted list of `u32` fields, not a hash map.
    files: Vec<(u64, FileLocation)>,
    /// The compressed path list. Reads by path need only the hashes, so the index builds the
    /// path strings only when [`Self::paths`] asks for them.
    path_list: Vec<u8>,
    /// The byte range of each folder in the decompressed path list.
    folders: Vec<(usize, usize)>,
}

impl BundleIndex {
    /// Parses a compressed bundle index.
    ///
    /// # Errors
    ///
    /// Returns an error if the index or its path list does not decompress or parse.
    pub(crate) fn parse(compressed: &[u8]) -> Result<Self, Error> {
        let data = decompress_all(INDEX_PATH, compressed)?;
        let mut reader = Reader::new(&data);
        // A bundle record is a name length, the name, and a size.
        let bundle_count = reader.count(8)?;
        let mut bundles = Vec::with_capacity(bundle_count);
        for _ in 0..bundle_count {
            let name_len = reader.len_u32()?;
            let name = std::str::from_utf8(reader.bytes(name_len)?)
                .map_err(|err| Error::format(format!("bundle name is not UTF-8: {err}")))?;
            let _decompressed_len = reader.u32()?;
            bundles.push(name.to_owned());
        }
        let file_count = reader.count(FILE_RECORD_LEN)?;
        let mut files = Vec::with_capacity(file_count);
        for _ in 0..file_count {
            let hash = reader.u64()?;
            let location = FileLocation {
                bundle: reader.u32()?,
                offset: reader.u32()?,
                len: reader.u32()?,
            };
            files.push((hash, location));
        }
        files.sort_unstable_by_key(|(hash, _)| *hash);
        let folder_count = reader.count(FOLDER_RECORD_LEN)?;
        let mut folders = Vec::with_capacity(folder_count);
        for _ in 0..folder_count {
            let _hash = reader.u64()?;
            let offset = reader.len_u32()?;
            let len = reader.len_u32()?;
            let _recursive_len = reader.u32()?;
            folders.push((offset, len));
        }
        let path_list = reader.bytes(reader.remaining())?.to_vec();
        Ok(Self {
            bundles,
            files,
            path_list,
            folders,
        })
    }

    /// The number of bundles.
    pub(crate) const fn bundle_count(&self) -> usize {
        self.bundles.len()
    }

    /// The name of a bundle, without the `Bundles2/` prefix and the `.bundle.bin` suffix.
    pub(crate) fn bundle_name(&self, bundle: u32) -> Option<&str> {
        self.bundles
            .get(usize::try_from(bundle).ok()?)
            .map(String::as_str)
    }

    /// The number of files.
    pub(crate) const fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Every path of the path list, in index order. The list also holds paths that are not in
    /// the file table.
    ///
    /// # Errors
    ///
    /// Returns an error if the path list does not decompress or parse.
    pub(crate) fn paths(&self) -> Result<Vec<String>, Error> {
        let data = decompress_all("the path list of the bundle index", &self.path_list)?;
        let mut paths = Vec::with_capacity(self.files.len());
        for &(offset, len) in &self.folders {
            let chunk = data
                .get(offset..offset + len)
                .ok_or_else(|| Error::format("path list range is out of range"))?;
            read_paths(chunk, &mut paths)?;
        }
        Ok(paths)
    }

    /// The location of a file path. Paths are case-insensitive.
    pub(crate) fn find(&self, path: &str) -> Option<FileLocation> {
        let hash = path_hash(path);
        let at = self
            .files
            .binary_search_by_key(&hash, |(file_hash, _)| *file_hash)
            .ok()?;
        Some(self.files[at].1)
    }
}

/// Reads one folder of the path list. The list has two phases that a `0` word toggles: in the
/// base phase, each string is a prefix for later strings; in the other phase, each string is a
/// path. A string's leading word is one more than the index of the prefix it extends, or 0.
fn read_paths(chunk: &[u8], out: &mut Vec<String>) -> Result<(), Error> {
    let mut reader = Reader::new(chunk);
    let mut bases: Vec<String> = Vec::new();
    let mut base_phase = false;
    while reader.remaining() > 0 {
        let word = reader.len_u32()?;
        if word == 0 {
            base_phase = !base_phase;
            if base_phase {
                bases.clear();
            }
            continue;
        }
        let tail = reader.c_str()?;
        let path = match bases.get(word - 1) {
            Some(base) => format!("{base}{tail}"),
            None => tail.to_owned(),
        };
        if base_phase {
            bases.push(path);
        } else {
            out.push(path);
        }
    }
    Ok(())
}

/// The file path hash of the index: `MurmurHash64A` with seed `0x1337b33f` of the lower-case path.
pub(crate) fn path_hash(path: &str) -> u64 {
    murmur_hash_64a(path.to_ascii_lowercase().as_bytes(), 0x1337_b33f)
}

fn murmur_hash_64a(key: &[u8], seed: u64) -> u64 {
    const M: u64 = 0xc6a4_a793_5bd1_e995;
    const R: u32 = 47;
    let mut hash = seed ^ (key.len() as u64).wrapping_mul(M);
    let (chunks, tail) = key.as_chunks::<8>();
    for chunk in chunks {
        let mut k = u64::from_le_bytes(*chunk);
        k = k.wrapping_mul(M);
        k ^= k >> R;
        k = k.wrapping_mul(M);
        hash ^= k;
        hash = hash.wrapping_mul(M);
    }
    if !tail.is_empty() {
        for (index, byte) in tail.iter().enumerate() {
            hash ^= u64::from(*byte) << (8 * index);
        }
        hash = hash.wrapping_mul(M);
    }
    hash ^= hash >> R;
    hash = hash.wrapping_mul(M);
    hash ^= hash >> R;
    hash
}

#[cfg(test)]
mod tests {
    use super::{path_hash, read_paths};

    /// Paths of the bundle index of the `PoE 2` client 334416, with their hashes.
    #[test]
    fn path_hash_matches_the_index() {
        assert_eq!(
            path_hash("Data/Balance/BaseItemTypes.datc64"),
            0xd5a0_434b_85f3_bd17
        );
        assert_eq!(
            path_hash("Art/2DItems/Rings/Basetypes/IronRing.dds"),
            0x3363_9910_64b4_b9e9
        );
    }

    #[test]
    fn path_list_joins_prefixes() {
        let mut chunk = Vec::new();
        let mut word = |value: u32| chunk.extend_from_slice(&value.to_le_bytes());
        word(0);
        word(1);
        let mut data = chunk;
        data.extend_from_slice(b"Data/\0");
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(b"Mods.datc64\0");
        let mut out = Vec::new();
        assert!(read_paths(&data, &mut out).is_ok());
        assert_eq!(out, ["Data/Mods.datc64"]);
    }
}
