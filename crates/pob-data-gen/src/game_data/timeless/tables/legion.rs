//! The tables of the Legion jewel types 1 to 6 and their node index (port of
//! `GenerateGloriousVanity` and `GenerateRegular` of `Program.cs`).
//!
//! A table has one cell for each passive and seed, passive by passive. Glorious Vanity has every
//! passive it changes, and a cell is the byte size of its entry: the table starts with all the
//! sizes, then holds the entries in the same order. The other jewel types only have the notables,
//! and a cell is the local id of the replacement passive or of the first addition.

use super::Generator;
use super::alternates::Jewel;
use super::tree::Passive;
use crate::assets::parallel::par_try_map;
use crate::game_data::{TimelessIndex, TimelessNodeIndex};

/// The replacement passives of Glorious Vanity whose entries hold only their additions and the
/// first roll of each: Might of the Vaal and Legacy of the Vaal.
const ADDITIONS_ONLY: [&str; 2] = ["vaal_notable_random_offense", "vaal_notable_random_defence"];

/// The item seeds of a Legion jewel type as `(min, max, step)` (`GetJewelTypeInfo`).
pub(super) const fn legion_seeds(jewel_type: u32) -> Option<(u32, u32, u32)> {
    Some(match jewel_type {
        1 | 6 => (100, 8000, 1),
        2 => (10_000, 18_000, 1),
        3 => (500, 8000, 1),
        4 => (2000, 10_000, 1),
        5 => (2000, 160_000, 20),
        _ => return None,
    })
}

/// The passives of the Legion tables: the notables, then the small passives, each by id.
pub(super) struct LegionPassives<'p> {
    pub(super) passives: Vec<&'p Passive>,
    pub(super) notable_count: usize,
}

impl<'p> LegionPassives<'p> {
    pub(super) fn new(passives: &'p [Passive]) -> Self {
        let mut notables: Vec<&Passive> = passives
            .iter()
            .filter(|passive| passive.is_legion_modifiable() && passive.notable)
            .collect();
        let mut smalls: Vec<&Passive> = passives
            .iter()
            .filter(|passive| passive.is_legion_modifiable() && !passive.notable)
            .collect();
        notables.sort_by_key(|passive| passive.id);
        smalls.sort_by_key(|passive| passive.id);
        let notable_count = notables.len();
        notables.extend(smalls);
        Self {
            passives: notables,
            notable_count,
        }
    }
}

/// The Glorious Vanity table, and the byte size of the entries of each passive.
pub(super) struct VanityTable {
    pub(super) data: Vec<u8>,
    pub(super) sizes: Vec<u32>,
}

impl Generator<'_> {
    /// The seeds of a jewel type, in table order.
    fn seeds(jewel_type: u32) -> Result<impl Iterator<Item = u32>, String> {
        let (min, max, step) =
            legion_seeds(jewel_type).ok_or_else(|| format!("no Legion jewel type {jewel_type}"))?;
        Ok((min / step..=max / step).map(move |seed| seed * step))
    }

    /// The Glorious Vanity table (jewel type 1).
    pub(super) fn glorious_vanity_table(&self) -> Result<VanityTable, String> {
        let passives = LegionPassives::new(self.tree.passives());
        let ids = &self.local_ids[0];
        let rows = par_try_map(&passives.passives, |_, passive| {
            Self::seeds(1)?
                .map(|seed| {
                    let replacement = self.conquest(passive, Jewel::new(1, seed)?).replace()?;
                    if ADDITIONS_ONLY.contains(&replacement.passive.id.as_str()) {
                        let mut entry: Vec<u8> = replacement
                            .additions
                            .iter()
                            .map(|addition| ids.local(addition.addition.index))
                            .collect::<Result<_, _>>()?;
                        for addition in &replacement.additions {
                            let roll = addition.rolls.first().ok_or_else(|| {
                                format!("addition {} has no stat", addition.addition.index)
                            })?;
                            entry.push(low_byte(*roll));
                        }
                        return Ok(entry);
                    }
                    let mut entry =
                        vec![ids.local(replacement.passive.index + self.addition_count)?];
                    entry.extend(replacement.rolls.iter().map(|roll| low_byte(*roll)));
                    Ok(entry)
                })
                .collect::<Result<Vec<Vec<u8>>, String>>()
        })?;
        let mut data = Vec::new();
        let mut sizes = Vec::with_capacity(rows.len());
        for row in &rows {
            let mut size = 0_u32;
            for entry in row {
                let length = u8::try_from(entry.len()).map_err(|err| err.to_string())?;
                data.push(length);
                size += u32::from(length);
            }
            sizes.push(size);
        }
        data.extend(rows.iter().flatten().flatten());
        Ok(VanityTable { data, sizes })
    }

    /// The table of Lethal Pride, Brutal Restraint, Militant Faith, Elegant Hubris, or Heroic
    /// Tragedy (jewel types 2 to 6).
    pub(super) fn legion_notables(&self, jewel_type: u32) -> Result<Vec<u8>, String> {
        let passives = LegionPassives::new(self.tree.passives());
        let notables = &passives.passives[..passives.notable_count];
        let ids = &self.local_ids[(jewel_type - 1) as usize];
        let rows = par_try_map(notables, |_, passive| {
            Self::seeds(jewel_type)?
                .map(|seed| {
                    let conquest = self.conquest(passive, Jewel::new(jewel_type, seed)?);
                    let global = if conquest.is_replaced() {
                        conquest.replace()?.passive.index + self.addition_count
                    } else {
                        conquest
                            .augment()?
                            .first()
                            .map_or(0, |addition| addition.addition.index)
                    };
                    ids.local(global)
                })
                .collect::<Result<Vec<u8>, String>>()
        })?;
        Ok(rows.concat())
    }

    /// The node index of the tables: the position of each passive and the byte size of its
    /// Glorious Vanity entries, and the local ids of each jewel type.
    pub(super) fn node_index(&self, vanity_sizes: &[u32]) -> Result<TimelessIndex, String> {
        let passives = LegionPassives::new(self.tree.passives());
        let count = |len: usize| u32::try_from(len).map_err(|err| err.to_string());
        let mut nodes = passives
            .passives
            .iter()
            .zip(vanity_sizes)
            .enumerate()
            .map(|(index, (passive, size))| {
                Ok(TimelessNodeIndex {
                    id: passive.id,
                    index: count(index)?,
                    size: *size,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        nodes.sort_by_key(|node| node.id);
        Ok(TimelessIndex {
            size: count(passives.passives.len())?,
            size_notable: count(passives.notable_count)?,
            nodes,
            local_to_global: self
                .local_ids
                .iter()
                .map(|ids| ids.pairs().to_vec())
                .collect(),
        })
    }
}

/// The low byte of a stat roll. The reader takes it back as a signed or unsigned byte.
const fn low_byte(roll: i32) -> u8 {
    roll.to_le_bytes()[0]
}
