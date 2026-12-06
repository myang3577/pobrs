//! Reader of the Abyss timeless jewel lookup tables
//! (`Modules/DataAbyssJewelLookUpTableHelper.lua`).
//!
//! Tecrod, Ulaman, Kurgal, and Amanamu (jewel types 7 to 10) group their data by jewel socket.
//! Zorath (type 11) groups it by passive and also selects one passive in every ascendancy.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

use super::timeless::{LegionData, LegionNodeDef, LegionStat, TimelessIndex};

/// Jewel type of Zorath, the only Abyss table that groups its data by passive.
pub const ZORATH: u8 = 11;

/// Lookup table ids from this value on substitute a passive (`data.timelessJewelAdditions`).
pub const TIMELESS_ADDITIONS: u32 = 337;

/// File name stem of the lookup table of an Abyss jewel type.
pub(super) fn abyss_table_name(jewel_type: u8) -> Option<&'static str> {
    Some(match jewel_type {
        7 => "AbyssTecrod",
        8 => "AbyssUlaman",
        9 => "AbyssKurgal",
        10 => "AbyssAmanamu",
        ZORATH => "AbyssZorath",
        _ => return None,
    })
}

/// One part of the Abyss modification of a passive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbyssComponent {
    /// `1` replaces the passive with a Legion passive, `2` adds the stats of a Legion addition.
    pub kind: u8,
    /// Global Legion id of the part.
    pub id: u32,
    /// Stored rolls of the stats, in stat index order (the stat with index 1 first).
    pub rolls: Vec<i32>,
}

impl AbyssComponent {
    /// Returns the Legion passive of the part, and whether it replaces the passive
    /// (`resolveAbyssJewelComponent`).
    #[must_use]
    pub fn resolve<'a>(&self, legion: &'a LegionData) -> Option<(&'a LegionNodeDef, bool)> {
        match self.kind {
            1 => Some((
                legion
                    .nodes
                    .get(self.id.checked_sub(TIMELESS_ADDITIONS)? as usize)?,
                true,
            )),
            2 => Some((legion.additions.get(self.id as usize)?, false)),
            _ => None,
        }
    }

    /// Returns the stored roll of a stat.
    #[must_use]
    pub fn roll(&self, stat: &LegionStat) -> Option<i32> {
        let position = usize::try_from(stat.index).ok()?.checked_sub(1)?;
        self.rolls.get(position).copied()
    }

    /// Returns the roll of a stat as the tree search shows it. A negative roll of a stat with a
    /// positive range is shown positive in its `reduced` wording (`getAbyssJewelComponentRoll`).
    #[must_use]
    pub fn display_roll(&self, stat: &LegionStat) -> Option<i32> {
        let roll = self.roll(stat)?;
        Some(if roll < 0 && stat.min >= 0.0 {
            -roll
        } else {
            roll
        })
    }
}

/// Modifications of passives by tree passive id.
pub type AbyssModifications = BTreeMap<u32, Vec<AbyssComponent>>;

fn byte(data: &[u8], offset: usize) -> Option<usize> {
    data.get(offset).map(|b| usize::from(*b))
}

fn u16_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u32::from(bytes[0]) | (u32::from(bytes[1]) << 8))
}

/// Offset after a modification: its part count, then per part the kind, the local id, the stat
/// count, and the two-byte rolls.
fn skip_modification(data: &[u8], offset: usize) -> Option<usize> {
    let mut offset = offset + 1;
    for _ in 0..byte(data, offset - 1)? {
        offset += 3 + byte(data, offset + 2)? * 2;
    }
    (offset <= data.len()).then_some(offset)
}

/// Offset after a socket record: the passive count, then per passive its id and modification.
fn skip_socket_record(data: &[u8], offset: usize) -> Option<usize> {
    let mut offset = offset + 1;
    for _ in 0..byte(data, offset - 1)? {
        offset = skip_modification(data, offset + 2)?;
    }
    Some(offset)
}

/// Offset after an ascendancy record: the passive count and the two-byte passive ids.
fn skip_ascendancy_record(data: &[u8], offset: usize) -> Option<usize> {
    let end = offset + 1 + byte(data, offset)? * 2;
    (end <= data.len()).then_some(end)
}

fn read_modification(
    data: &[u8],
    offset: usize,
    global: &dyn Fn(u32) -> u32,
) -> Option<(Vec<AbyssComponent>, usize)> {
    let count = byte(data, offset)?;
    let mut offset = offset + 1;
    let mut parts = Vec::with_capacity(count);
    for _ in 0..count {
        let header = data.get(offset..offset + 3)?;
        offset += 3;
        let rolls = (0..usize::from(header[2]))
            .map(|position| {
                let roll = u16_at(data, offset + position * 2)?;
                i32::try_from(roll).ok().map(|roll| {
                    if roll >= 0x8000 {
                        roll - 0x1_0000
                    } else {
                        roll
                    }
                })
            })
            .collect::<Option<Vec<i32>>>()?;
        offset += rolls.len() * 2;
        parts.push(AbyssComponent {
            kind: header[0],
            id: global(u32::from(header[1])),
            rolls,
        });
    }
    Some((parts, offset))
}

/// Byte range of one block's seed records, with its seed offsets indexed lazily on first lookup.
#[derive(Debug)]
struct SeedBlock {
    start_offset: usize,
    offsets: OnceLock<Vec<u32>>,
}

impl SeedBlock {
    fn new(start_offset: usize) -> Self {
        Self {
            start_offset,
            offsets: OnceLock::new(),
        }
    }

    fn seed_offset(
        &self,
        data: &[u8],
        seed_count: usize,
        seed_index: usize,
        skip: fn(&[u8], usize) -> Option<usize>,
    ) -> Option<usize> {
        let offsets = self.offsets.get_or_init(|| {
            index_seeds(data, self.start_offset, seed_count, skip).unwrap_or_default()
        });
        offsets.get(seed_index).map(|&offset| offset as usize)
    }
}

fn skip_seeds(
    data: &[u8],
    mut offset: usize,
    seed_count: usize,
    skip: fn(&[u8], usize) -> Option<usize>,
) -> Option<usize> {
    for _ in 0..seed_count {
        u32::try_from(offset).ok()?;
        offset = skip(data, offset)?;
    }
    Some(offset)
}

fn index_seeds(
    data: &[u8],
    mut offset: usize,
    seed_count: usize,
    skip: fn(&[u8], usize) -> Option<usize>,
) -> Option<Vec<u32>> {
    let mut offsets = Vec::with_capacity(seed_count);
    for _ in 0..seed_count {
        offsets.push(u32::try_from(offset).ok()?);
        offset = skip(data, offset)?;
    }
    Some(offsets)
}

/// A parsed Abyss lookup table with the offsets of its blocks.
#[derive(Debug)]
pub(super) struct AbyssTable {
    data: Arc<Vec<u8>>,
    /// True for the `ABYN` format (grouped by passive), false for `ABYS` (grouped by socket).
    by_passive: bool,
    seed_min: u32,
    seed_max: u32,
    seed_step: u32,
    seed_count: usize,
    /// Block start offset and lazily-built seed record offsets per socket or passive.
    blocks: HashMap<u32, SeedBlock>,
    /// Block start offset and lazily-built seed record offsets by ascendancy name (Zorath only).
    ascendancies: HashMap<String, SeedBlock>,
}

impl AbyssTable {
    /// Parses a table (`parseAbyssJewel`). Returns `None` for a bad header or truncated data.
    pub(super) fn parse(jewel_type: u8, data: &Arc<Vec<u8>>) -> Option<Self> {
        let bytes = data.as_slice();
        let format = bytes.get(0..4)?;
        let (seed_min, seed_max, seed_step) =
            (u16_at(bytes, 6)?, u16_at(bytes, 8)?, u16_at(bytes, 10)?);
        if byte(bytes, 4)? != 1
            || byte(bytes, 5)? != usize::from(jewel_type)
            || seed_step == 0
            || seed_max < seed_min
        {
            return None;
        }
        let mut table = Self {
            by_passive: format == b"ABYN",
            seed_min,
            seed_max,
            seed_step,
            seed_count: ((seed_max - seed_min) / seed_step + 1) as usize,
            blocks: HashMap::new(),
            ascendancies: HashMap::new(),
            data: Arc::clone(data),
        };
        match format {
            b"ABYS" => {
                let count = byte(bytes, 12)?;
                // Byte 13 stores `abyssSize`; validate that the full 14-byte header is present.
                let _abyss_size = byte(bytes, 13)?;
                table.read_blocks(bytes, 14, count, skip_socket_record)?;
            }
            b"ABYN" => {
                let count = u16_at(bytes, 12)? as usize;
                let offset = table.read_blocks(bytes, 14, count, skip_modification)?;
                table.read_ascendancies(bytes, offset)?;
            }
            _ => return None,
        }
        Some(table)
    }

    /// Reads `count` two-byte block ids at `offset`, recording each block's starting offset.
    /// Returns the offset after the last block.
    fn read_blocks(
        &mut self,
        data: &[u8],
        offset: usize,
        count: usize,
        skip: fn(&[u8], usize) -> Option<usize>,
    ) -> Option<usize> {
        let ids = (0..count)
            .map(|position| u16_at(data, offset + position * 2))
            .collect::<Option<Vec<u32>>>()?;
        let mut offset = offset + count * 2;
        for id in ids {
            let next = skip_seeds(data, offset, self.seed_count, skip)?;
            self.blocks.insert(id, SeedBlock::new(offset));
            offset = next;
        }
        Some(offset)
    }

    fn read_ascendancies(&mut self, data: &[u8], offset: usize) -> Option<()> {
        if data.get(offset..offset + 4)? != b"ASCS" {
            return None;
        }
        let count = u16_at(data, offset + 4)?;
        let mut offset = offset + 6;
        for _ in 0..count {
            let name_len = byte(data, offset)?;
            let name_end = offset.checked_add(1)?.checked_add(name_len)?;
            let name = std::str::from_utf8(data.get(offset + 1..name_end)?)
                .ok()?
                .to_owned();
            let next = skip_seeds(data, name_end, self.seed_count, skip_ascendancy_record)?;
            self.ascendancies.insert(name, SeedBlock::new(name_end));
            offset = next;
        }
        Some(())
    }

    /// Lowest seed, highest seed, and the step between seeds.
    pub(super) fn seed_range(&self) -> (u32, u32, u32) {
        (self.seed_min, self.seed_max, self.seed_step)
    }

    fn seed_index(&self, seed: u32) -> Option<usize> {
        let offset = seed.checked_sub(self.seed_min)?;
        (seed <= self.seed_max && offset % self.seed_step == 0)
            .then(|| (offset / self.seed_step) as usize)
    }

    /// Modifications that a socketed Tecrod, Ulaman, Kurgal, or Amanamu jewel makes.
    pub(super) fn socket(
        &self,
        seed: u32,
        socket: u32,
        global: &dyn Fn(u32) -> u32,
    ) -> Option<AbyssModifications> {
        if self.by_passive {
            return None;
        }
        let data = self.data.as_slice();
        let block = self.blocks.get(&socket)?;
        let mut offset = block.seed_offset(
            data,
            self.seed_count,
            self.seed_index(seed)?,
            skip_socket_record,
        )?;
        let mut result = AbyssModifications::new();
        offset += 1;
        for _ in 0..byte(data, offset - 1)? {
            let node = u16_at(data, offset)?;
            let (parts, next) = read_modification(data, offset + 2, global)?;
            result.insert(node, parts);
            offset = next;
        }
        Some(result)
    }

    /// Modification of one passive by a Zorath jewel (`readNode`). Empty when the passive or the
    /// seed has none.
    pub(super) fn passive(
        &self,
        seed: u32,
        node: u32,
        global: &dyn Fn(u32) -> u32,
    ) -> Vec<AbyssComponent> {
        let read = || {
            if !self.by_passive {
                return None;
            }
            let block = self.blocks.get(&node)?;
            let offset = block.seed_offset(
                &self.data,
                self.seed_count,
                self.seed_index(seed)?,
                skip_modification,
            )?;
            read_modification(&self.data, offset, global).map(|(parts, _)| parts)
        };
        read().unwrap_or_default()
    }

    fn read_ascendancy_block(&self, block: &SeedBlock, seed_index: usize) -> Vec<u32> {
        let data = self.data.as_slice();
        let Some(offset) =
            block.seed_offset(data, self.seed_count, seed_index, skip_ascendancy_record)
        else {
            return Vec::new();
        };
        let count = byte(data, offset).unwrap_or_default();
        (0..count)
            .filter_map(|position| u16_at(data, offset + 1 + position * 2))
            .collect()
    }

    /// The passives that a Zorath seed selects in every ascendancy.
    pub(super) fn ascendancy_passives(&self, seed: u32) -> Vec<u32> {
        let Some(seed_index) = self.seed_index(seed).filter(|_| self.by_passive) else {
            return Vec::new();
        };
        self.ascendancies
            .values()
            .flat_map(|block| self.read_ascendancy_block(block, seed_index))
            .collect()
    }

    /// The passives that a Zorath seed selects in one named ascendancy.
    pub(super) fn ascendancy_passives_for(&self, seed: u32, ascendancy: &str) -> Vec<u32> {
        let Some(seed_index) = self.seed_index(seed).filter(|_| self.by_passive) else {
            return Vec::new();
        };
        self.ascendancies
            .get(ascendancy)
            .map_or_else(Vec::new, |block| {
                self.read_ascendancy_block(block, seed_index)
            })
    }
}

/// Read-only handle to one parsed Abyss lookup table. Sharing it across worker threads avoids
/// locking the table cache on every seed.
#[derive(Debug, Clone)]
pub struct AbyssLut {
    jewel_type: u8,
    table: Arc<AbyssTable>,
}

impl AbyssLut {
    pub(super) fn new(jewel_type: u8, table: Arc<AbyssTable>) -> Self {
        Self { jewel_type, table }
    }

    /// Lowest seed, highest seed, and the step between seeds.
    #[must_use]
    pub fn seed_range(&self) -> (u32, u32, u32) {
        self.table.seed_range()
    }

    /// Returns the passives that a seed modifies, including every ascendancy passive for Zorath
    /// (`readAbyssJewelLUT` without an ascendancy filter).
    #[must_use]
    pub fn lookup(
        &self,
        index: &TimelessIndex,
        seed: u32,
        socket: u32,
        path: &[u32],
    ) -> AbyssModifications {
        self.lookup_with(index, seed, socket, path, || {
            self.table.ascendancy_passives(seed)
        })
    }

    /// Returns the passives that a seed modifies, limiting Zorath ascendancy passives to
    /// `ascendancy` (or none when `ascendancy` is `None`).
    #[must_use]
    pub fn lookup_for_ascendancy(
        &self,
        index: &TimelessIndex,
        seed: u32,
        socket: u32,
        path: &[u32],
        ascendancy: Option<&str>,
    ) -> AbyssModifications {
        self.lookup_with(index, seed, socket, path, || {
            ascendancy.map_or_else(Vec::new, |name| {
                self.table.ascendancy_passives_for(seed, name)
            })
        })
    }

    fn lookup_with(
        &self,
        index: &TimelessIndex,
        seed: u32,
        socket: u32,
        path: &[u32],
        asc_nodes: impl FnOnce() -> Vec<u32>,
    ) -> AbyssModifications {
        let global = |local| index.global_id(self.jewel_type, local);
        if self.jewel_type != ZORATH {
            return self.table.socket(seed, socket, &global).unwrap_or_default();
        }
        let mut result: AbyssModifications = path
            .iter()
            .map(|&node| (node, self.table.passive(seed, node, &global)))
            .filter(|(_, parts)| !parts.is_empty())
            .collect();
        for node in asc_nodes() {
            result.insert(node, self.table.passive(seed, node, &global));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn abyn_fixture() -> Arc<Vec<u8>> {
        // ABYN header: version 1, jewel_type ZORATH (11), seeds 10..=12 step 1 (3 seeds), 2 nodes.
        let mut data = Vec::new();
        data.extend_from_slice(b"ABYN");
        data.push(1);
        data.push(ZORATH);
        data.extend_from_slice(&10u16.to_le_bytes());
        data.extend_from_slice(&12u16.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        // Node ids: 100 and 200.
        data.extend_from_slice(&100u16.to_le_bytes());
        data.extend_from_slice(&200u16.to_le_bytes());
        // Node 100: seed 10 (0 parts), seed 11 (1 part: kind 2, id 5, 1 roll = 7),
        // seed 12 (0 parts).
        data.push(0);
        data.extend_from_slice(&[1, 2, 5, 1]);
        data.extend_from_slice(&7u16.to_le_bytes());
        data.push(0);
        // Node 200: 3 empty seeds.
        data.extend_from_slice(&[0, 0, 0]);
        // ASCS: 1 ascendancy ("Asc"), 3 seeds picking passives [301], [302], [303].
        data.extend_from_slice(b"ASCS");
        data.extend_from_slice(&1u16.to_le_bytes());
        data.push(3);
        data.extend_from_slice(b"Asc");
        for node_id in [301u16, 302, 303] {
            data.push(1);
            data.extend_from_slice(&node_id.to_le_bytes());
        }
        Arc::new(data)
    }

    #[test]
    fn zorath_indexes_blocks_and_ascendancies_lazily_on_first_lookup() -> Result<(), &'static str> {
        let table = AbyssTable::parse(ZORATH, &abyn_fixture()).ok_or("fixture should parse")?;
        assert!(table.blocks[&100].offsets.get().is_none());
        assert!(table.blocks[&200].offsets.get().is_none());
        assert!(table.ascendancies["Asc"].offsets.get().is_none());

        let parts = table.passive(11, 100, &|id| id);
        assert_eq!(
            parts,
            vec![AbyssComponent {
                kind: 2,
                id: 5,
                rolls: vec![7],
            }]
        );
        assert!(table.blocks[&100].offsets.get().is_some());
        assert!(table.blocks[&200].offsets.get().is_none());
        assert!(table.ascendancies["Asc"].offsets.get().is_none());

        assert_eq!(table.ascendancy_passives(12), vec![303]);
        assert!(table.ascendancies["Asc"].offsets.get().is_some());
        assert!(table.blocks[&200].offsets.get().is_none());
        Ok(())
    }
}
