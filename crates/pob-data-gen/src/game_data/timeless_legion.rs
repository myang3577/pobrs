//! Reader of the Legion timeless jewel lookup tables (`Modules/DataLegionLookUpTableHelper.lua`).

use std::sync::Arc;

use super::timeless::TimelessIndex;

/// Glorious Vanity: the only table with data for every passive and variable entry sizes.
const GLORIOUS_VANITY: u8 = 1;
/// Elegant Hubris: the only jewel whose table seed is not its item seed.
const ELEGANT_HUBRIS: u8 = 5;

/// Difference between two item seeds of a jewel type. The table has a row cell for each.
fn seed_step(jewel_type: u8) -> u32 {
    if jewel_type == ELEGANT_HUBRIS { 20 } else { 1 }
}

/// Lowest and highest table seed of a jewel type. The table seed of Elegant Hubris is the item
/// seed divided by 20.
fn table_seeds(jewel_type: u8) -> Option<(u32, u32)> {
    Some(match jewel_type {
        GLORIOUS_VANITY | ELEGANT_HUBRIS | 6 => (100, 8000),
        2 => (10000, 18000),
        3 => (500, 8000),
        4 => (2000, 10000),
        _ => return None,
    })
}

/// File name stem of the lookup table of a Legion jewel type.
pub(super) fn legion_table_name(jewel_type: u8) -> Option<&'static str> {
    Some(match jewel_type {
        GLORIOUS_VANITY => "GloriousVanity",
        2 => "LethalPride",
        3 => "BrutalRestraint",
        4 => "MilitantFaith",
        ELEGANT_HUBRIS => "ElegantHubris",
        6 => "HeroicTragedy",
        _ => return None,
    })
}

/// Returns the item seed range of a Legion jewel type as `(min, max, step)`, or `None` for
/// another jewel type.
#[must_use]
pub fn legion_seed_range(jewel_type: u8) -> Option<(u32, u32, u32)> {
    let (min, max) = table_seeds(jewel_type)?;
    let step = seed_step(jewel_type);
    Some((min * step, max * step, step))
}

/// Read-only handle to the lookup table of one Legion jewel type.
#[derive(Debug, Clone)]
pub struct LegionLut {
    jewel_type: u8,
    table: Arc<Vec<u8>>,
    seed_min: u32,
    seed_count: usize,
}

/// The row of one passive in a Legion table: one cell per seed.
struct NodeRow {
    /// Position of the passive in the table.
    node_index: u32,
    /// Offset of the first cell.
    start: usize,
}

impl LegionLut {
    /// Returns `None` for another jewel type, or when the table lacks data of a passive of
    /// `index`.
    pub(super) fn new(jewel_type: u8, table: Arc<Vec<u8>>, index: &TimelessIndex) -> Option<Self> {
        let (seed_min, seed_max) = table_seeds(jewel_type)?;
        let seed_count = usize::try_from(seed_max - seed_min + 1).ok()?;
        let size = if jewel_type == GLORIOUS_VANITY {
            vanity_data_start(index, u32::MAX, seed_count)?
        } else {
            usize::try_from(index.size_notable)
                .ok()?
                .checked_mul(seed_count)?
        };
        (table.len() >= size).then_some(Self {
            jewel_type,
            table,
            seed_min,
            seed_count,
        })
    }

    /// Returns the jewel type of the table.
    #[must_use]
    pub fn jewel_type(&self) -> u8 {
        self.jewel_type
    }

    /// Returns the raw table entry of a passive, or an empty list when the seed or passive is
    /// not in the table. For Glorious Vanity the entry has the variable length of the table. For
    /// the other jewels it has one byte.
    #[must_use]
    pub fn lookup(&self, index: &TimelessIndex, seed: u32, node_id: u32) -> Vec<u8> {
        let Some(row) = self.node_row(index, node_id) else {
            return Vec::new();
        };
        let seed = seed / seed_step(self.jewel_type);
        let Some(offset) = seed
            .checked_sub(self.seed_min)
            .map(|offset| offset as usize)
            .filter(|offset| *offset < self.seed_count)
        else {
            return Vec::new();
        };
        if self.jewel_type == GLORIOUS_VANITY {
            return vanity_entry(
                &self.table,
                index,
                row.node_index,
                row.start,
                self.seed_count,
                offset,
            );
        }
        row.start
            .checked_add(offset)
            .and_then(|pos| self.table.get(pos))
            .map_or_else(Vec::new, |b| vec![*b])
    }

    /// The row of a passive, or `None` when the table does not have the passive. The tables other
    /// than Glorious Vanity only hold notables.
    fn node_row(&self, index: &TimelessIndex, node_id: u32) -> Option<NodeRow> {
        let node = index.node(node_id)?;
        if self.jewel_type != GLORIOUS_VANITY && node.index > index.size_notable {
            return None;
        }
        Some(NodeRow {
            node_index: node.index,
            start: usize::try_from(node.index)
                .ok()?
                .checked_mul(self.seed_count)?,
        })
    }

    /// Returns the raw entries of a passive for every seed, in table seed order, see
    /// [`Self::lookup`]. The list is empty when the table does not have the passive.
    #[must_use]
    pub fn node_entries(&self, index: &TimelessIndex, node_id: u32) -> Vec<Vec<u8>> {
        let Some(row) = self.node_row(index, node_id) else {
            return Vec::new();
        };
        let Some(cells) = row
            .start
            .checked_add(self.seed_count)
            .and_then(|end| self.table.get(row.start..end))
        else {
            return Vec::new();
        };
        if self.jewel_type != GLORIOUS_VANITY {
            return cells.iter().map(|b| vec![*b]).collect();
        }
        let Some(mut start) = vanity_data_start(index, row.node_index, self.seed_count) else {
            return Vec::new();
        };
        let mut entries = Vec::with_capacity(cells.len());
        for &length in cells {
            let Some(end) = start.checked_add(usize::from(length)) else {
                return Vec::new();
            };
            entries.push(
                self.table
                    .get(start..end)
                    .map_or_else(Vec::new, <[u8]>::to_vec),
            );
            start = end;
        }
        entries
    }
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
    use super::super::timeless::TimelessNodeIndex;
    use super::*;

    const SEEDS: usize = 7901;

    fn index() -> TimelessIndex {
        TimelessIndex {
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
        }
    }

    #[test]
    fn node_entries_match_the_lookup_of_every_seed() -> Result<(), &'static str> {
        // Sizes of passive 5, sizes of passive 6, then the data of passive 5 and passive 6.
        let mut table = vec![0; SEEDS * 2];
        table[3] = 3;
        table[SEEDS] = 2;
        table[SEEDS + 7900] = 2;
        table.extend([1, 2, 3, 4, 5, 6, 7]);
        let index = index();
        let lut = LegionLut::new(GLORIOUS_VANITY, Arc::new(table), &index).ok_or("no table")?;
        for node in [5, 6] {
            let entries = lut.node_entries(&index, node);
            assert_eq!(entries.len(), SEEDS);
            for (seed, entry) in (100..).zip(&entries) {
                assert_eq!(*entry, lut.lookup(&index, seed, node));
            }
        }
        assert_eq!(lut.node_entries(&index, 6)[7900], [6, 7]);
        Ok(())
    }

    #[test]
    fn a_table_without_the_data_of_every_passive_is_rejected() {
        let fits = |jewel_type, size| {
            LegionLut::new(jewel_type, Arc::new(vec![0; size]), &index()).is_some()
        };
        assert!(fits(GLORIOUS_VANITY, SEEDS * 2 + 7) && !fits(GLORIOUS_VANITY, SEEDS * 2 + 6));
        // The other tables hold the notables only.
        assert!(fits(2, 8001) && !fits(2, 8000));
        assert!(!fits(7, SEEDS * 2 + 7));
    }
}
