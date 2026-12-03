//! Runtime reader of the timeless jewel lookup tables (`Modules/DataLegionLookUpTableHelper.lua`).
//!
//! The tables are large binary files. They stay next to the game data bundle in a `timeless`
//! directory and load on first use. Without the directory, every lookup finds nothing.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use flate2::read::ZlibDecoder;

use super::timeless::TimelessIndex;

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

/// Inflated tables by jewel type. A table that failed to load stays `None`.
type Tables = Arc<Mutex<HashMap<u8, Option<Arc<Vec<u8>>>>>>;

/// Lazy reader of the lookup tables in one directory.
#[derive(Debug, Clone, Default)]
pub struct TimelessLuts {
    dir: Option<PathBuf>,
    tables: Tables,
}

impl PartialEq for TimelessLuts {
    fn eq(&self, other: &Self) -> bool {
        self.dir == other.dir
    }
}

/// Reads a table: `<name>.bin` as is, else the zlib compressed `<name>.zip` or its `.zip.partN`
/// pieces.
fn read_table(dir: &Path, name: &str) -> Option<Vec<u8>> {
    if let Ok(raw) = fs::read(dir.join(format!("{name}.bin"))) {
        return Some(raw);
    }
    let mut compressed = fs::read(dir.join(format!("{name}.zip"))).ok();
    if compressed.is_none() {
        let mut joined = Vec::new();
        for part in 0.. {
            let Ok(bytes) = fs::read(dir.join(format!("{name}.zip.part{part}"))) else {
                break;
            };
            joined.extend(bytes);
        }
        compressed = (!joined.is_empty()).then_some(joined);
    }
    let mut out = Vec::new();
    ZlibDecoder::new(compressed?.as_slice())
        .read_to_end(&mut out)
        .ok()?;
    Some(out)
}

impl TimelessLuts {
    /// Creates a reader for the tables in `dir`.
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            tables: Arc::default(),
        }
    }

    /// Returns the directory of the tables, if any.
    #[must_use]
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    fn table(&self, jewel_type: u8, name: &str) -> Option<Arc<Vec<u8>>> {
        let dir = self.dir.as_deref()?;
        let mut tables = self
            .tables
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tables
            .entry(jewel_type)
            .or_insert_with(|| read_table(dir, name).map(Arc::new))
            .clone()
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
        let Some((name, seed_min, seed_max)) = table_info(jewel_type) else {
            return Vec::new();
        };
        let seed = if jewel_type == 5 { seed / 20 } else { seed };
        if !(seed_min..=seed_max).contains(&seed) {
            return Vec::new();
        }
        let Some(node) = index.node(node_id) else {
            return Vec::new();
        };
        let Some(table) = self.table(jewel_type, name) else {
            return Vec::new();
        };
        let seed_count = (seed_max - seed_min + 1) as usize;
        let row = node.index as usize * seed_count;
        let offset = (seed - seed_min) as usize;
        if jewel_type == GLORIOUS_VANITY {
            return vanity_entry(&table, index, node.index, row, seed_count, offset);
        }
        if node.index > index.size_notable {
            return Vec::new();
        }
        table.get(row + offset).map_or_else(Vec::new, |b| vec![*b])
    }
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
    let sizes_len = index.size as usize * seed_count;
    let earlier_nodes: usize = index
        .nodes
        .iter()
        .filter(|node| node.index < node_index)
        .map(|node| node.size as usize)
        .sum();
    let Some(sizes) = table.get(row..row + seed_count) else {
        return Vec::new();
    };
    let earlier_seeds: usize = sizes[..offset].iter().map(|&b| usize::from(b)).sum();
    let length = usize::from(sizes[offset]);
    let start = sizes_len + earlier_nodes + earlier_seeds;
    table
        .get(start..start + length)
        .map_or_else(Vec::new, <[u8]>::to_vec)
}
