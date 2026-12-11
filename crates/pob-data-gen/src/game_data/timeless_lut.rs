//! Runtime reader of the timeless jewel lookup tables (`Modules/DataLegionLookUpTableHelper.lua`).
//!
//! The tables are large binary files. They stay next to the game data bundle in a `timeless`
//! directory and load on first use. Only `PoE` 1 has tables.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use flate2::read::ZlibDecoder;

use super::timeless::TimelessIndex;
use super::timeless_abyss::{AbyssLut, AbyssModifications, AbyssTable, ZORATH, abyss_table_name};

/// Glorious Vanity: the only table with data for every passive and variable entry sizes.
const GLORIOUS_VANITY: u8 = 1;

/// File name stem, lowest seed, and highest seed of each jewel type. The seed of Elegant Hubris
/// is the item seed divided by 20.
fn table_info(jewel_type: u8) -> Option<(&'static str, u32, u32)> {
    Some(match jewel_type {
        1 => ("GloriousVanity", 100, 8000),
        2 => ("LethalPride", 10000, 18000),
        3 => ("BrutalRestraint", 500, 8000),
        4 => ("MilitantFaith", 2000, 10000),
        5 => ("ElegantHubris", 100, 8000),
        6 => ("HeroicTragedy", 100, 8000),
        _ => return None,
    })
}

/// File name stem of the lookup table of a jewel type.
fn table_name(jewel_type: u8) -> Option<&'static str> {
    table_info(jewel_type)
        .map(|(name, ..)| name)
        .or_else(|| abyss_table_name(jewel_type))
}

/// Item seed range of a Legion jewel type: the table range, with the step of 20 of Elegant
/// Hubris.
fn legion_seed_range(jewel_type: u8) -> Option<(u32, u32, u32)> {
    let (_, min, max) = table_info(jewel_type)?;
    let step = if jewel_type == 5 { 20 } else { 1 };
    Some((min * step, max * step, step))
}

/// Tables by jewel type, loaded on first use. A table that failed to load stays `None`.
type Cache<T> = Arc<Mutex<HashMap<u8, Option<Arc<T>>>>>;

fn cached<T>(cache: &Cache<T>, jewel_type: u8, load: impl FnOnce() -> Option<T>) -> Option<Arc<T>> {
    let mut tables = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    tables
        .entry(jewel_type)
        .or_insert_with(|| load().map(Arc::new))
        .clone()
}

/// Lazy reader of the lookup tables in one directory.
#[derive(Debug, Clone, Default)]
pub struct TimelessLuts {
    dir: Option<PathBuf>,
    /// Inflated tables.
    tables: Cache<Vec<u8>>,
    /// Parsed Abyss tables.
    abyss: Cache<AbyssTable>,
}

impl PartialEq for TimelessLuts {
    fn eq(&self, other: &Self) -> bool {
        self.dir == other.dir
    }
}

/// Reads a table. The raw `<name>.bin` wins only when it is newer than the zlib compressed
/// `<name>.zip` or `.zip.partN` pieces (`DataJewelFileLoader.lua`). Else the compressed data is
/// inflated. The modification times decide first, so a fresh `.bin` never reads the archive.
fn read_table(dir: &Path, name: &str) -> Option<Vec<u8>> {
    let raw_path = dir.join(format!("{name}.bin"));
    let raw_time = modified(&raw_path);
    let pieces = compressed_pieces(dir, name);
    let compressed_time = pieces.iter().map(|piece| modified(piece)).max().flatten();
    let raw_is_fresh = match (raw_time, compressed_time) {
        (Some(raw), Some(compressed)) => raw > compressed,
        (Some(_), None) => true,
        _ => false,
    };
    if raw_is_fresh && let Ok(raw) = fs::read(&raw_path) {
        return Some(raw);
    }
    let mut compressed = Vec::new();
    for piece in &pieces {
        compressed.extend(fs::read(piece).ok()?);
    }
    let mut out = Vec::new();
    ZlibDecoder::new(compressed.as_slice())
        .read_to_end(&mut out)
        .ok()?;
    Some(out)
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The files of the compressed table: `<name>.zip`, else the consecutive `<name>.zip.partN`
/// pieces. It checks the files but never reads them.
fn compressed_pieces(dir: &Path, name: &str) -> Vec<PathBuf> {
    let zip = dir.join(format!("{name}.zip"));
    if zip.is_file() {
        return vec![zip];
    }
    (0..=u32::MAX)
        .map(|part| dir.join(format!("{name}.zip.part{part}")))
        .take_while(|piece| piece.is_file())
        .collect()
}

impl TimelessLuts {
    /// Creates a reader for the tables in `dir`.
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            tables: Arc::default(),
            abyss: Arc::default(),
        }
    }

    /// Returns the directory of the tables, if any.
    #[must_use]
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    fn table(&self, jewel_type: u8, name: &str) -> Option<Arc<Vec<u8>>> {
        let dir = self.dir.as_deref()?;
        cached(&self.tables, jewel_type, || read_table(dir, name))
    }

    fn abyss_table(&self, jewel_type: u8) -> Option<Arc<AbyssTable>> {
        let name = abyss_table_name(jewel_type)?;
        cached(&self.abyss, jewel_type, || {
            AbyssTable::parse(jewel_type, &self.table(jewel_type, name)?)
        })
    }

    /// Returns whether the files of the lookup table of a jewel type exist. It does not read
    /// them.
    #[must_use]
    pub fn has_table(&self, jewel_type: u8) -> bool {
        let (Some(dir), Some(name)) = (self.dir.as_deref(), table_name(jewel_type)) else {
            return false;
        };
        dir.join(format!("{name}.bin")).is_file() || !compressed_pieces(dir, name).is_empty()
    }

    /// Returns the file name stem of every lookup table.
    pub fn table_names() -> impl Iterator<Item = &'static str> {
        (GLORIOUS_VANITY..=ZORATH).filter_map(table_name)
    }

    /// Checks that the files of every lookup table exist. It does not read them.
    ///
    /// # Errors
    ///
    /// Returns a message that names the missing tables and their directory.
    pub fn check_tables(&self) -> Result<(), String> {
        let missing: Vec<&str> = (GLORIOUS_VANITY..=ZORATH)
            .filter(|jewel_type| !self.has_table(*jewel_type))
            .filter_map(table_name)
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let dir = self.dir.as_deref().unwrap_or(Path::new(""));
        Err(format!(
            "missing timeless jewel tables in {}: {}",
            dir.display(),
            missing.join(", ")
        ))
    }

    /// Loads the lookup table of a jewel type unless it is loaded. Returns whether the table is
    /// available.
    #[must_use]
    pub fn load(&self, jewel_type: u8) -> bool {
        match table_info(jewel_type) {
            Some((name, ..)) => self.table(jewel_type, name).is_some(),
            None => self.abyss_table(jewel_type).is_some(),
        }
    }

    /// Returns the item seed range of a jewel type as `(min, max, step)`. Elegant Hubris has
    /// a step of 20. The Abyss jewel types read their range from the table header, so they have
    /// no range when the table is not available.
    #[must_use]
    pub fn seed_range(&self, jewel_type: u8) -> Option<(u32, u32, u32)> {
        legion_seed_range(jewel_type).or_else(|| Some(self.abyss_table(jewel_type)?.seed_range()))
    }

    /// Returns a read-only handle to the parsed Abyss lookup table of `jewel_type`, loading it
    /// once on first use. Calling lookup methods on the handle avoids locking the cache.
    #[must_use]
    pub fn abyss_lut(&self, jewel_type: u8) -> Option<AbyssLut> {
        Some(AbyssLut::new(jewel_type, self.abyss_table(jewel_type)?))
    }

    /// Returns the passives that an Abyss jewel (types 7 to 11) in `socket` modifies
    /// (`readAbyssJewelLUT`). Zorath reads the passives of `path`, the allocated path from the
    /// socket to the class start, and the passive it selects in every ascendancy. The result is
    /// empty for another jewel type, a seed outside the table, or a missing table.
    #[must_use]
    pub fn abyss_lookup(
        &self,
        index: &TimelessIndex,
        jewel_type: u8,
        seed: u32,
        socket: u32,
        path: &[u32],
    ) -> AbyssModifications {
        self.abyss_lut(jewel_type)
            .map_or_else(AbyssModifications::new, |lut| {
                lut.lookup(index, seed, socket, path)
            })
    }

    /// Returns the raw table entry of a passive, or an empty list when the seed or passive is
    /// not in the table, or the table is not available. For Glorious Vanity the entry has the
    /// variable length of the table. For the other jewels it has one byte.
    #[must_use]
    pub fn lookup(
        &self,
        index: &TimelessIndex,
        jewel_type: u8,
        seed: u32,
        node_id: u32,
    ) -> Vec<u8> {
        let Some(row) = self.node_row(index, jewel_type, node_id) else {
            return Vec::new();
        };
        let seed = if jewel_type == 5 { seed / 20 } else { seed };
        let Some(offset) = seed
            .checked_sub(row.seed_min)
            .map(|offset| offset as usize)
            .filter(|offset| *offset < row.seed_count)
        else {
            return Vec::new();
        };
        if jewel_type == GLORIOUS_VANITY {
            return vanity_entry(
                &row.table,
                index,
                row.node_index,
                row.start,
                row.seed_count,
                offset,
            );
        }
        row.start
            .checked_add(offset)
            .and_then(|pos| row.table.get(pos))
            .map_or_else(Vec::new, |b| vec![*b])
    }

    /// The row of a passive in a Legion table, or `None` when the passive or the table is not
    /// available. The tables other than Glorious Vanity only hold notables.
    fn node_row(&self, index: &TimelessIndex, jewel_type: u8, node_id: u32) -> Option<NodeRow> {
        let (name, seed_min, seed_max) = table_info(jewel_type)?;
        let node = index.node(node_id)?;
        if jewel_type != GLORIOUS_VANITY && node.index > index.size_notable {
            return None;
        }
        let seed_count = usize::try_from(seed_max.checked_sub(seed_min)?.checked_add(1)?).ok()?;
        let start = usize::try_from(node.index).ok()?.checked_mul(seed_count)?;
        Some(NodeRow {
            table: self.table(jewel_type, name)?,
            node_index: node.index,
            start,
            seed_min,
            seed_count,
        })
    }

    /// Returns the raw entries of a passive for every seed of a Legion table (types 1 to 6), in
    /// table seed order, see [`Self::lookup`]. It reads the table once, so a seed scan does not
    /// look up each seed. The list is empty when the passive or the table is not available.
    #[must_use]
    pub fn node_entries(
        &self,
        index: &TimelessIndex,
        jewel_type: u8,
        node_id: u32,
    ) -> Vec<Vec<u8>> {
        let Some(row) = self.node_row(index, jewel_type, node_id) else {
            return Vec::new();
        };
        let table = &row.table;
        let Some(cells) = row
            .start
            .checked_add(row.seed_count)
            .and_then(|end| table.get(row.start..end))
        else {
            return Vec::new();
        };
        if jewel_type != GLORIOUS_VANITY {
            return cells.iter().map(|b| vec![*b]).collect();
        }
        let Some(mut start) = vanity_data_start(index, row.node_index, row.seed_count) else {
            return Vec::new();
        };
        let mut entries = Vec::with_capacity(cells.len());
        for &length in cells {
            let Some(end) = start.checked_add(usize::from(length)) else {
                return Vec::new();
            };
            entries.push(table.get(start..end).map_or_else(Vec::new, <[u8]>::to_vec));
            start = end;
        }
        entries
    }
}

/// The row of one passive in a Legion table: one cell per seed.
struct NodeRow {
    table: Arc<Vec<u8>>,
    /// Position of the passive in the table.
    node_index: u32,
    /// Offset of the first cell.
    start: usize,
    /// Lowest table seed.
    seed_min: u32,
    /// Number of table seeds.
    seed_count: usize,
}

/// Offset of the first Glorious Vanity entry of a passive: after the size bytes of all passives
/// and the entries of the passives with a lower index.
fn vanity_data_start(index: &TimelessIndex, node_index: u32, seed_count: usize) -> Option<usize> {
    let earlier_nodes = index
        .nodes
        .iter()
        .filter(|node| node.index < node_index)
        .try_fold(0_usize, |acc, node| {
            acc.checked_add(usize::try_from(node.size).ok()?)
        })?;
    usize::try_from(index.size)
        .ok()?
        .checked_mul(seed_count)?
        .checked_add(earlier_nodes)
}

/// Glorious Vanity layout: one size byte per passive and seed, then the entries of the seeds of
/// each passive in index order.
fn vanity_entry(
    table: &[u8],
    index: &TimelessIndex,
    node_index: u32,
    row: usize,
    seed_count: usize,
    offset: usize,
) -> Vec<u8> {
    let Some(sizes) = row
        .checked_add(seed_count)
        .and_then(|end| table.get(row..end))
    else {
        return Vec::new();
    };
    let (Some(prefix), Some(&length)) = (sizes.get(..offset), sizes.get(offset)) else {
        return Vec::new();
    };
    let Some(earlier_seeds) = prefix
        .iter()
        .try_fold(0_usize, |acc, &b| acc.checked_add(usize::from(b)))
    else {
        return Vec::new();
    };
    let Some(start) = vanity_data_start(index, node_index, seed_count)
        .and_then(|base| base.checked_add(earlier_seeds))
    else {
        return Vec::new();
    };
    start
        .checked_add(usize::from(length))
        .and_then(|end| table.get(start..end))
        .map_or_else(Vec::new, <[u8]>::to_vec)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io::Write;
    use std::time::Duration;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    use super::*;

    fn zlib(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(bytes)
            .and_then(|()| encoder.finish())
            .unwrap_or_default()
    }

    fn set_age(path: &Path, seconds_ago: u64) -> std::io::Result<()> {
        let time = SystemTime::now() - Duration::from_secs(seconds_ago);
        File::options().write(true).open(path)?.set_modified(time)
    }

    fn temp_dir(name: &str) -> std::io::Result<PathBuf> {
        let dir = std::env::temp_dir().join(format!("pobrs-lut-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    #[test]
    fn stale_bin_loses_to_a_newer_zip() -> std::io::Result<()> {
        let dir = temp_dir("stale")?;
        fs::write(dir.join("T.bin"), [1])?;
        fs::write(dir.join("T.zip"), zlib(&[2]))?;
        set_age(&dir.join("T.bin"), 100)?;
        set_age(&dir.join("T.zip"), 10)?;
        assert_eq!(read_table(&dir, "T"), Some(vec![2]));
        Ok(())
    }

    #[test]
    fn fresh_bin_wins_over_an_older_zip_and_zip_parts() -> std::io::Result<()> {
        let dir = temp_dir("fresh")?;
        fs::write(dir.join("T.bin"), [1])?;
        fs::write(dir.join("T.zip"), zlib(&[2]))?;
        set_age(&dir.join("T.bin"), 10)?;
        set_age(&dir.join("T.zip"), 100)?;
        assert_eq!(read_table(&dir, "T"), Some(vec![1]));
        fs::remove_file(dir.join("T.zip"))?;
        let packed = zlib(&[3, 3]);
        let (first, second) = packed.split_at(1);
        fs::write(dir.join("T.zip.part0"), first)?;
        fs::write(dir.join("T.zip.part1"), second)?;
        set_age(&dir.join("T.zip.part0"), 100)?;
        set_age(&dir.join("T.zip.part1"), 100)?;
        assert_eq!(read_table(&dir, "T"), Some(vec![1]));
        fs::remove_file(dir.join("T.bin"))?;
        assert_eq!(read_table(&dir, "T"), Some(vec![3, 3]));
        Ok(())
    }

    #[test]
    fn node_entries_match_the_lookup_of_every_seed() -> std::io::Result<()> {
        use super::super::timeless::TimelessNodeIndex;
        let dir = temp_dir("entries")?;
        let luts = TimelessLuts::new(dir.clone());
        assert!(!luts.has_table(GLORIOUS_VANITY));
        let index = TimelessIndex {
            size: 2,
            size_notable: 1,
            nodes: vec![
                TimelessNodeIndex {
                    id: 5,
                    index: 0,
                    size: 3,
                },
                TimelessNodeIndex {
                    id: 6,
                    index: 1,
                    size: 4,
                },
            ],
            local_to_global: Vec::new(),
        };
        // Sizes of passive 5, sizes of passive 6, then the data of passive 5 and passive 6.
        let seeds = 7901;
        let mut table = vec![0; seeds * 2];
        table[3] = 3;
        table[seeds] = 2;
        table[seeds + 7900] = 2;
        table.extend([1, 2, 3, 4, 5, 6, 7]);
        fs::write(dir.join("GloriousVanity.bin"), &table)?;
        assert!(luts.has_table(GLORIOUS_VANITY) && luts.load(GLORIOUS_VANITY));
        for node in [5, 6] {
            let entries = luts.node_entries(&index, GLORIOUS_VANITY, node);
            assert_eq!(entries.len(), seeds);
            for (seed, entry) in (100..).zip(&entries) {
                assert_eq!(*entry, luts.lookup(&index, GLORIOUS_VANITY, seed, node));
            }
        }
        assert_eq!(luts.node_entries(&index, GLORIOUS_VANITY, 6)[7900], [6, 7]);
        Ok(())
    }

    #[test]
    fn compressed_pieces_lists_the_zip_or_the_consecutive_parts() -> std::io::Result<()> {
        let dir = temp_dir("pieces")?;
        assert_eq!(compressed_pieces(&dir, "T"), Vec::<PathBuf>::new());
        fs::write(dir.join("T.zip.part0"), [0])?;
        fs::write(dir.join("T.zip.part1"), [0])?;
        fs::write(dir.join("T.zip.part3"), [0])?;
        assert_eq!(
            compressed_pieces(&dir, "T"),
            vec![dir.join("T.zip.part0"), dir.join("T.zip.part1")]
        );
        fs::write(dir.join("T.zip"), [0])?;
        assert_eq!(compressed_pieces(&dir, "T"), vec![dir.join("T.zip")]);
        Ok(())
    }
}
