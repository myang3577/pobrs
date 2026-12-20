//! Compares two sets of timeless jewel tables and their node index: the committed tables and
//! those of a new export. A sync uses it to report what a regeneration would change.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::lut::read_table;
use crate::game_data::{TimelessIndex, TimelessLuts, ZORATH};

/// The jewel type of Glorious Vanity, whose entries have variable lengths.
const GLORIOUS_VANITY: u8 = 1;

/// A set of tables: the table folder and the game data bundle with its `timeless_index`.
#[derive(Debug, Clone)]
pub struct TimelessTableSet {
    /// The table folder (`timeless`).
    pub tables: PathBuf,
    /// The `PoE` 1 game data bundle.
    pub game_data: PathBuf,
}

/// The differences of one decoded table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableComparison {
    /// The file name.
    pub file: String,
    /// The uncompressed size of the committed table in bytes.
    pub committed_size: usize,
    /// The uncompressed size of the new table in bytes.
    pub generated_size: usize,
    /// The number of cells that differ. A Glorious Vanity cell is the entry of one passive and
    /// seed, read with the index of its own set, and a passive that only one set has counts all
    /// its cells. A cell of the other tables is one byte, over the length of the shorter table, so
    /// a size change makes all later cells of an Abyss table differ.
    pub differing_cells: usize,
}

/// A value of the committed index and of the new index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Change<T> {
    /// The committed value.
    pub committed: T,
    /// The new value.
    pub generated: T,
}

/// The differences of the node index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IndexComparison {
    /// The number of indexed passives (`size`).
    pub size: Change<u32>,
    /// The highest index of a notable (`size_notable`).
    pub size_notable: Change<u32>,
    /// The passives that only the committed index has.
    pub only_committed: Vec<u32>,
    /// The passives that only the new index has.
    pub only_generated: Vec<u32>,
    /// The passives at another position.
    pub moved: usize,
    /// The passives with another Glorious Vanity size, by passive id.
    pub resized: BTreeMap<u32, Change<u32>>,
    /// The jewel types (1 to 11) whose local ids differ.
    pub local_ids_changed: Vec<usize>,
}

impl IndexComparison {
    fn is_identical(&self) -> bool {
        self.size.committed == self.size.generated
            && self.size_notable.committed == self.size_notable.generated
            && self.only_committed.is_empty()
            && self.only_generated.is_empty()
            && self.moved == 0
            && self.resized.is_empty()
            && self.local_ids_changed.is_empty()
    }
}

/// The differences of two sets of tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TimelessComparison {
    /// True if every table and the index are the same.
    pub identical: bool,
    /// The tables, by jewel type.
    pub tables: Vec<TableComparison>,
    /// The node index.
    pub index: IndexComparison,
}

#[derive(Deserialize)]
struct BundleIndex {
    timeless_index: TimelessIndex,
}

fn read_index(path: &Path) -> Result<TimelessIndex, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    serde_json::from_slice::<BundleIndex>(&bytes)
        .map(|bundle| bundle.timeless_index)
        .map_err(|err| format!("no timeless_index in {}: {err}", path.display()))
}

/// One set of tables, read.
struct ReadSet<'a> {
    set: &'a TimelessTableSet,
    index: TimelessIndex,
}

impl<'a> ReadSet<'a> {
    fn new(set: &'a TimelessTableSet) -> Result<Self, String> {
        Ok(Self {
            set,
            index: read_index(&set.game_data)?,
        })
    }

    /// The Glorious Vanity entries of every passive of the index, by passive id.
    fn vanity_entries(&self) -> Result<BTreeMap<u32, Vec<Vec<u8>>>, String> {
        let lut =
            TimelessLuts::new(self.set.tables.clone()).legion_lut(GLORIOUS_VANITY, &self.index)?;
        Ok(self
            .index
            .nodes
            .iter()
            .map(|node| (node.id, lut.node_entries(&self.index, node.id)))
            .collect())
    }
}

/// The number of differing Glorious Vanity entries of the passives of either set.
fn differing_vanity_entries(old: &ReadSet<'_>, new: &ReadSet<'_>) -> Result<usize, String> {
    let (old, new) = (old.vanity_entries()?, new.vanity_entries()?);
    let empty = Vec::new();
    let ids: std::collections::BTreeSet<u32> = old.keys().chain(new.keys()).copied().collect();
    Ok(ids
        .iter()
        .map(|id| {
            let (a, b) = (old.get(id).unwrap_or(&empty), new.get(id).unwrap_or(&empty));
            let common = a.iter().zip(b).filter(|(x, y)| x != y).count();
            common + a.len().abs_diff(b.len())
        })
        .sum())
}

fn compare_table(
    jewel_type: u8,
    old: &ReadSet<'_>,
    new: &ReadSet<'_>,
) -> Result<TableComparison, String> {
    let file = TimelessLuts::table_file(jewel_type)
        .ok_or_else(|| format!("timeless jewel type {jewel_type} has no table"))?;
    let old_table = read_table(&old.set.tables.join(&file))?;
    let new_table = read_table(&new.set.tables.join(&file))?;
    let differing_cells = if jewel_type == GLORIOUS_VANITY {
        differing_vanity_entries(old, new)?
    } else {
        old_table
            .iter()
            .zip(new_table.iter())
            .filter(|(a, b)| a != b)
            .count()
    };
    Ok(TableComparison {
        file,
        committed_size: old_table.len(),
        generated_size: new_table.len(),
        differing_cells,
    })
}

fn compare_index(old: &TimelessIndex, new: &TimelessIndex) -> IndexComparison {
    let mut only_committed = Vec::new();
    let mut moved = 0;
    let mut resized = BTreeMap::new();
    for node in &old.nodes {
        let Some(other) = new.node(node.id) else {
            only_committed.push(node.id);
            continue;
        };
        moved += usize::from(other.index != node.index);
        if other.size != node.size {
            let change = Change {
                committed: node.size,
                generated: other.size,
            };
            resized.insert(node.id, change);
        }
    }
    let only_generated = new
        .nodes
        .iter()
        .filter(|node| old.node(node.id).is_none())
        .map(|node| node.id)
        .collect();
    let types = old.local_to_global.len().max(new.local_to_global.len());
    let local_ids_changed = (0..types)
        .filter(|&position| old.local_to_global.get(position) != new.local_to_global.get(position))
        .map(|position| position + 1)
        .collect();
    IndexComparison {
        size: Change {
            committed: old.size,
            generated: new.size,
        },
        size_notable: Change {
            committed: old.size_notable,
            generated: new.size_notable,
        },
        only_committed,
        only_generated,
        moved,
        resized,
        local_ids_changed,
    }
}

/// Decodes and compares every table and the node index of two sets of tables.
///
/// # Errors
///
/// Returns an error if a table or bundle does not read.
pub fn compare_timeless_tables(
    committed: &TimelessTableSet,
    generated: &TimelessTableSet,
) -> Result<TimelessComparison, String> {
    let (old, new) = (ReadSet::new(committed)?, ReadSet::new(generated)?);
    let tables = (GLORIOUS_VANITY..=ZORATH)
        .map(|jewel_type| compare_table(jewel_type, &old, &new))
        .collect::<Result<Vec<_>, String>>()?;
    let index = compare_index(&old.index, &new.index);
    let identical = index.is_identical()
        && tables.iter().all(|table| {
            table.differing_cells == 0 && table.committed_size == table.generated_size
        });
    Ok(TimelessComparison {
        identical,
        tables,
        index,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Change, compare_index};
    use crate::game_data::{TimelessIndex, TimelessNodeIndex};

    fn index(nodes: &[(u32, u32, u32)]) -> TimelessIndex {
        TimelessIndex {
            size: u32::try_from(nodes.len()).unwrap_or_default(),
            size_notable: 1,
            nodes: nodes
                .iter()
                .map(|&(id, index, size)| TimelessNodeIndex { id, index, size })
                .collect(),
            local_to_global: vec![vec![[0, 0]], vec![[0, 1]]],
        }
    }

    #[test]
    fn the_index_comparison_names_each_change() {
        let old = index(&[(10, 0, 4), (11, 1, 6), (12, 2, 2)]);
        let mut new = index(&[(10, 0, 4), (11, 2, 8), (13, 1, 2)]);
        new.local_to_global[1] = vec![[0, 2]];
        let diff = compare_index(&old, &new);
        assert_eq!(diff.only_committed, [12]);
        assert_eq!(diff.only_generated, [13]);
        assert_eq!(diff.moved, 1);
        let resized = BTreeMap::from([(
            11,
            Change {
                committed: 6,
                generated: 8,
            },
        )]);
        assert_eq!(diff.resized, resized);
        assert_eq!(diff.local_ids_changed, [2]);
        assert!(!diff.is_identical());
        assert!(compare_index(&old, &old).is_identical());
    }
}
