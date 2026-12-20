//! The generator of the `PoE` 1 timeless jewel tables (`data/timeless/*.zip`) and their node
//! index, from the GGG passive tree export (`data.json`) and the game tables
//! `AlternatePassiveSkills` and `AlternatePassiveAdditions`. The tables have the format that
//! [`crate::game_data::TimelessLuts`] reads.
//!
//! Port of the C# generator of `Regisle/TimelessJewelData` (branch `Generator`),
//! Copyright (c) 2022 Regisle, MIT License. The notice is in `LICENSE` in this folder.

mod abyss;
mod abyss_walk;
mod alternates;
mod check;
mod commit;
mod compare;
mod conquest;
mod export;
mod game_tables;
mod legion;
mod legion_ids;
mod local_ids;
mod rng;
mod tree;

pub use alternates::{AlternateAddition, AlternatePassive, AlternateTables, StatRange};
pub use check::{TimelessCheck, TimelessCheckConfig, check_timeless_tables};
pub use compare::{
    Change, IndexComparison, TableComparison, TimelessComparison, TimelessTableSet,
    compare_timeless_tables,
};
pub use export::{
    TimelessExportConfig, TimelessExportSummary, TimelessTableSummary, export_timeless_tables,
    read_timeless_game_tables,
};

use self::alternates::{Alternates, Jewel};
use self::conquest::Conquest;
use self::local_ids::{LocalIds, addition_count, local_ids};
use self::tree::{Passive, PassiveTree};
use crate::game_data::TimelessIndex;

/// The Glorious Vanity table and the node index of all tables.
#[derive(Debug, Clone)]
pub struct VanityOutput {
    /// The uncompressed Glorious Vanity table.
    pub table: Vec<u8>,
    /// The node index (`timeless_index` of the game data bundle).
    pub index: TimelessIndex,
}

/// The generator of the tables of one tree and one version of the game tables.
pub struct Generator<'a> {
    tree: PassiveTree,
    alternates: Alternates<'a>,
    /// The local ids of jewel types 1 to 11.
    local_ids: Vec<LocalIds>,
    /// The number of additions: the global id of replacement passive 0.
    addition_count: u32,
}

impl<'a> Generator<'a> {
    /// Reads the passive tree export `data.json`.
    ///
    /// # Errors
    ///
    /// Returns an error if the tree does not parse, or the alternate passives of a jewel type do
    /// not fit one-byte ids.
    pub fn new(tree_json: &[u8], tables: &'a AlternateTables) -> Result<Self, String> {
        Ok(Self {
            tree: PassiveTree::parse(tree_json)?,
            alternates: Alternates::new(tables),
            local_ids: local_ids(tables)?,
            addition_count: addition_count(tables)?,
        })
    }

    fn conquest<'p>(&'p self, passive: &'p Passive, jewel: Jewel) -> Conquest<'a, 'p> {
        Conquest::new(passive, jewel, &self.alternates)
    }

    /// The Glorious Vanity table (jewel type 1) and the node index.
    ///
    /// # Errors
    ///
    /// Returns an error if the game tables have no alternate passive for a passive.
    pub fn glorious_vanity(&self) -> Result<VanityOutput, String> {
        let vanity = self.glorious_vanity_table()?;
        Ok(VanityOutput {
            index: self.node_index(&vanity.sizes)?,
            table: vanity.data,
        })
    }

    /// The uncompressed table of jewel type 2 to 11.
    ///
    /// # Errors
    ///
    /// Returns an error for another jewel type, or if the game tables have no alternate passive
    /// for a passive.
    pub fn table(&self, jewel_type: u32) -> Result<Vec<u8>, String> {
        match jewel_type {
            2..=6 => self.legion_notables(jewel_type),
            7..=10 => self.abyss_sockets(jewel_type),
            abyss::ZORATH => self.abyss_passives(),
            _ => Err(format!("no table generator for jewel type {jewel_type}")),
        }
    }
}
