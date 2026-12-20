//! The one-byte local ids of the alternate passives of each jewel type (port of
//! `InitializeLocalIdMappings` of `Program.cs`).
//!
//! A table entry names an alternate passive with one byte. The global id of an addition is its
//! row index, and that of a replacement passive is its row index plus the number of additions.

use std::collections::{BTreeSet, HashMap};

use super::alternates::AlternateTables;

/// The jewel types: the Legion types 1 to 6 and the Abyss types 7 to 11.
pub(super) const JEWEL_TYPES: std::ops::RangeInclusive<u32> = 1..=11;

/// The local ids of one jewel type.
#[derive(Debug, Clone, Default)]
pub(super) struct LocalIds {
    by_global: HashMap<u32, u8>,
    /// Pairs of local and global id, by local id.
    pairs: Vec<[u32; 2]>,
}

impl LocalIds {
    /// A global id that fits a byte keeps its value. The others take the lowest free ids.
    fn new(global_ids: &BTreeSet<u32>) -> Result<Self, String> {
        let mut by_local: [Option<u32>; 256] = [None; 256];
        let mut overflow = Vec::new();
        for &global in global_ids {
            match u8::try_from(global) {
                Ok(local) => by_local[usize::from(local)] = Some(global),
                Err(_) => overflow.push(global),
            }
        }
        let free: Vec<usize> = by_local
            .iter()
            .enumerate()
            .filter(|(_, global)| global.is_none())
            .map(|(local, _)| local)
            .collect();
        let mut free = free.into_iter();
        for global in overflow {
            let local = free.next().ok_or_else(|| {
                format!(
                    "{} alternate passives do not fit one byte",
                    global_ids.len()
                )
            })?;
            by_local[local] = Some(global);
        }
        let mut ids = Self::default();
        for (local, global) in by_local.iter().enumerate() {
            if let (Some(global), Ok(local)) = (global, u8::try_from(local)) {
                ids.by_global.insert(*global, local);
                ids.pairs.push([u32::from(local), *global]);
            }
        }
        Ok(ids)
    }

    /// The local id of a global id.
    pub(super) fn local(&self, global: u32) -> Result<u8, String> {
        self.by_global
            .get(&global)
            .copied()
            .ok_or_else(|| format!("no local id for alternate passive {global}"))
    }

    /// Pairs of local and global id, by local id.
    pub(super) fn pairs(&self) -> &[[u32; 2]] {
        &self.pairs
    }
}

/// The local ids of every jewel type, by jewel type 1 to 11.
pub(super) fn local_ids(tables: &AlternateTables) -> Result<Vec<LocalIds>, String> {
    let addition_count = addition_count(tables)?;
    JEWEL_TYPES
        .map(|jewel_type| {
            let additions = tables
                .additions
                .iter()
                .filter(|addition| addition.jewel_type == jewel_type)
                .map(|addition| addition.index);
            let passives = tables
                .passives
                .iter()
                .filter(|passive| passive.jewel_type == jewel_type)
                .map(|passive| passive.index + addition_count);
            LocalIds::new(&additions.chain(passives).collect())
                .map_err(|err| format!("jewel type {jewel_type}: {err}"))
        })
        .collect()
}

/// The number of additions: the global id of replacement passive 0.
pub(super) fn addition_count(tables: &AlternateTables) -> Result<u32, String> {
    u32::try_from(tables.additions.len()).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::LocalIds;

    #[test]
    fn large_global_ids_take_the_lowest_free_local_ids() -> Result<(), String> {
        let ids = LocalIds::new(&BTreeSet::from([0, 2, 300, 301, 255]))?;
        assert_eq!(ids.local(2)?, 2);
        assert_eq!(ids.local(300)?, 1);
        assert_eq!(ids.local(301)?, 3);
        assert_eq!(ids.pairs()[..4], [[0, 0], [1, 300], [2, 2], [3, 301]]);
        assert!(LocalIds::new(&(300..557).collect()).is_err());
        Ok(())
    }
}
