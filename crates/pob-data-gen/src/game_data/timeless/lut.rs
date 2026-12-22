//! Runtime reader of the timeless jewel lookup tables.
//!
//! The tables are large binary files. They stay next to the game data bundle in a `timeless`
//! directory and load on first use. Only `PoE` 1 has tables.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use flate2::{Decompress, FlushDecompress, Status};

use super::TimelessIndex;
use super::abyss::{AbyssLut, AbyssTable, ZORATH, abyss_table_name};
use super::legion::{LegionLut, legion_table_name};

/// Tables by jewel type, loaded on first use. A load that failed is not tried again.
type Cache<T> = Arc<Mutex<HashMap<u8, Result<T, String>>>>;

fn cached<T: Clone>(
    cache: &Cache<T>,
    jewel_type: u8,
    load: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let mut tables = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    tables.entry(jewel_type).or_insert_with(load).clone()
}

/// Lazy reader of the lookup tables in one directory.
#[derive(Debug, Clone, Default)]
pub struct TimelessLuts {
    dir: Option<PathBuf>,
    /// Legion tables.
    legion: Cache<LegionLut>,
    /// Parsed Abyss tables.
    abyss: Cache<AbyssLut>,
}

impl PartialEq for TimelessLuts {
    fn eq(&self, other: &Self) -> bool {
        self.dir == other.dir
    }
}

/// Inflates a zlib stream, or returns `None` when the stream is truncated or not valid. The
/// `Read` adapter of `flate2` gives no error for a truncated stream.
pub(super) fn inflate(compressed: &[u8]) -> Option<Vec<u8>> {
    let mut stream = Decompress::new(true);
    let mut out = Vec::with_capacity(compressed.len().saturating_mul(4));
    loop {
        let progress = (stream.total_in(), stream.total_out());
        let input = compressed.get(usize::try_from(progress.0).ok()?..)?;
        let status = stream
            .decompress_vec(input, &mut out, FlushDecompress::None)
            .ok()?;
        if status == Status::StreamEnd {
            return Some(out);
        }
        if out.len() == out.capacity() {
            out.reserve(out.len().max(1024));
        } else if progress == (stream.total_in(), stream.total_out()) {
            return None;
        }
    }
}

fn unreadable(path: &Path) -> String {
    format!(
        "the timeless jewel table {} is truncated or damaged",
        path.display()
    )
}

pub(super) fn read_table(path: &Path) -> Result<Arc<Vec<u8>>, String> {
    let compressed = fs::read(path).map_err(|err| {
        format!(
            "failed to read the timeless jewel table {}: {err}",
            path.display()
        )
    })?;
    inflate(&compressed)
        .map(Arc::new)
        .ok_or_else(|| unreadable(path))
}

impl TimelessLuts {
    /// Creates a reader for the tables in `dir`.
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            legion: Arc::default(),
            abyss: Arc::default(),
        }
    }

    /// Returns the directory of the tables, if any.
    #[must_use]
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    fn path(&self, jewel_type: u8) -> Result<PathBuf, String> {
        let file = Self::table_file(jewel_type)
            .ok_or_else(|| format!("timeless jewel type {jewel_type} has no table"))?;
        let dir = self
            .dir()
            .ok_or_else(|| format!("no directory for the timeless jewel table {file}"))?;
        Ok(dir.join(file))
    }

    /// Returns whether the file of the lookup table of a jewel type exists. It does not read it.
    #[must_use]
    pub fn has_table(&self, jewel_type: u8) -> bool {
        self.path(jewel_type).is_ok_and(|path| path.is_file())
    }

    /// Returns the name of the table file of a jewel type, which holds one zlib stream.
    #[must_use]
    pub fn table_file(jewel_type: u8) -> Option<String> {
        let name = legion_table_name(jewel_type).or_else(|| abyss_table_name(jewel_type))?;
        Some(format!("{name}.zip"))
    }

    /// Returns the file name of every lookup table.
    pub fn table_files() -> impl Iterator<Item = String> {
        (1..=ZORATH).filter_map(Self::table_file)
    }

    /// Checks that the file of every lookup table exists. It does not read them.
    ///
    /// # Errors
    ///
    /// Returns a message that names the missing tables and their directory.
    pub fn check_tables(&self) -> Result<(), String> {
        let missing: Vec<String> = (1..=ZORATH)
            .filter(|jewel_type| !self.has_table(*jewel_type))
            .filter_map(Self::table_file)
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let dir = self.dir().unwrap_or(Path::new(""));
        Err(format!(
            "missing timeless jewel tables in {}: {}",
            dir.display(),
            missing.join(", ")
        ))
    }

    /// Returns the lookup table of a Legion jewel type (1 to 6). `index` has the passives of the
    /// table. The table loads on first use.
    ///
    /// # Errors
    ///
    /// Returns a message that names the table file when it cannot be read.
    pub fn legion_lut(&self, jewel_type: u8, index: &TimelessIndex) -> Result<LegionLut, String> {
        cached(&self.legion, jewel_type, || {
            let path = self.path(jewel_type)?;
            LegionLut::new(jewel_type, read_table(&path)?, index).ok_or_else(|| unreadable(&path))
        })
    }

    /// Returns the lookup table of an Abyss jewel type (7 to 11). The table loads on first use.
    ///
    /// # Errors
    ///
    /// Returns a message that names the table file when it cannot be read.
    pub fn abyss_lut(&self, jewel_type: u8) -> Result<AbyssLut, String> {
        cached(&self.abyss, jewel_type, || {
            let path = self.path(jewel_type)?;
            let table = AbyssTable::parse(jewel_type, &read_table(&path)?)
                .ok_or_else(|| unreadable(&path))?;
            Ok(AbyssLut::new(jewel_type, Arc::new(table)))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    use super::*;

    #[test]
    fn only_a_complete_stream_inflates() -> std::io::Result<()> {
        // The bytes repeat at a distance, so the stream expands far beyond the first buffer.
        let table: Vec<u8> = (0..400_000_u32).flat_map(u32::to_le_bytes).collect();
        for table in [table.as_slice(), &[]] {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
            encoder.write_all(table)?;
            let packed = encoder.finish()?;
            assert_eq!(inflate(&packed).as_deref(), Some(table));
            for length in [0, 1, packed.len() / 2, packed.len() - 1] {
                assert_eq!(inflate(&packed[..length]), None, "{length} bytes");
            }
            let mut damaged = packed;
            let last = damaged.len() - 1;
            damaged[last] ^= 1;
            assert_eq!(inflate(&damaged), None);
        }
        Ok(())
    }
}
