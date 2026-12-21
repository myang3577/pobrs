//! The stat text of `PoE 2` Atlas passives and Atlas Masters, from
//! `atlas_stat_descriptions.csd` and the files that it includes. The options of Atlas choice nodes
//! also read `atlas_variant_stat_descriptions.csd`, which describes some option stats that the
//! main file does not. As in the client, a stat that no file describes has no text.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::GameFiles;

use super::csd::StatDescriptorTable;
use super::csd_format::{FormatterLookups, StatRange, describe_stats};

const ATLAS_DESCRIPTIONS: &str = "Data/StatDescriptions/atlas_stat_descriptions.csd";
const VARIANT_DESCRIPTIONS: &str = "Data/StatDescriptions/atlas_variant_stat_descriptions.csd";

/// The parsed Atlas stat descriptions.
pub(crate) struct AtlasStatText {
    atlas: StatDescriptorTable,
    variants: StatDescriptorTable,
}

impl AtlasStatText {
    /// Loads the Atlas and Atlas variant stat descriptions and their `include` chains.
    pub(crate) fn load(files: &GameFiles) -> Result<Self, String> {
        Ok(Self {
            atlas: StatDescriptorTable::load_files(files, Game::Poe2, &[ATLAS_DESCRIPTIONS])?,
            variants: StatDescriptorTable::load_files(files, Game::Poe2, &[VARIANT_DESCRIPTIONS])?,
        })
    }

    /// The text lines of the stats of a node or an Atlas Master keystone (stat ID and value), in
    /// description order.
    pub(crate) fn describe(&self, stats: &[(String, i32)]) -> Vec<String> {
        describe(&self.atlas, stats.iter())
    }

    /// The text lines of the stats of a choice node option: the lines of the Atlas descriptions,
    /// then the lines of the variant descriptions for the stats that the Atlas descriptions lack.
    pub(crate) fn describe_option(&self, stats: &[(String, i32)]) -> Vec<String> {
        let (described, rest): (Vec<_>, Vec<_>) = stats
            .iter()
            .partition(|(stat, _)| self.atlas.by_stat.contains_key(stat));
        let mut lines = describe(&self.atlas, described.into_iter());
        lines.extend(describe(&self.variants, rest.into_iter()));
        lines
    }
}

fn describe<'a>(
    table: &StatDescriptorTable,
    stats: impl Iterator<Item = &'a (String, i32)>,
) -> Vec<String> {
    let values: HashMap<String, StatRange> = stats
        .map(|(stat, value)| {
            let value = f64::from(*value);
            (
                stat.clone(),
                StatRange {
                    min: value,
                    max: value,
                },
            )
        })
        .collect();
    describe_stats(table, &values, &FormatterLookups::default()).lines
}
