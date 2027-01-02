use std::collections::{BTreeMap, HashMap, HashSet};

use pob_core::Game;
use pob_core::item::stat_hash::hash_stats;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use super::{ExportedMod, ModRow, lookup_id, poe1, poe2, read_ids, read_number};
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{
    DescribedStats, FormatterLookups, StatRange, describe_stats,
};
use crate::extract::descriptions::mod_stats::{read_mod_implicit_tags, read_mod_stats};
use crate::extract::descriptions::poe1_granted::Poe1ExtraLookups;
use crate::extract::descriptions::poe2_lookups;
use crate::extract::tables::{col_bool, col_int, col_int_list, col_interval, col_key, read_table};

type Pools = BTreeMap<&'static str, BTreeMap<String, ExportedMod>>;

pub(in crate::extract) struct ModExtractor {
    pub(in crate::extract) mods: DatTable,
    pub(super) stats: DatTable,
    types: DatTable,
    families: DatTable,
    tags: DatTable,
    lookups: Lookups,
    poe1_descriptions: Option<StatDescriptorTable>,
}

enum Lookups {
    Poe1(Box<Poe1ExtraLookups>),
    Poe2(FormatterLookups),
}

/// A `Mods` row with the text that upstream `describeMod` gives it.
pub(in crate::extract) struct DescribedMod {
    pub(in crate::extract) id: String,
    pub(in crate::extract) name: String,
    pub(in crate::extract) generation: i32,
    pub(in crate::extract) level: i32,
    /// `ModType` ID.
    pub(in crate::extract) group: String,
    pub(in crate::extract) family: Vec<String>,
    /// `Tags` IDs.
    pub(in crate::extract) tags: Vec<String>,
    /// `ImplicitTags` IDs.
    pub(in crate::extract) mod_tags: Vec<String>,
    pub(in crate::extract) lines: Vec<String>,
    pub(in crate::extract) stat_order: Vec<f64>,
}

impl ModExtractor {
    pub(in crate::extract) fn load(
        game: Game,
        files: &GameFiles,
        schema: &SpecSchema,
    ) -> Result<Self, String> {
        let table = |name| read_table(files, schema, game, name);
        let lookups = match game {
            Game::Poe1 => Lookups::Poe1(Box::new(Poe1ExtraLookups::load(
                files,
                schema,
                &table("BaseItemTypes")?,
            )?)),
            Game::Poe2 => Lookups::Poe2(poe2_lookups::load(files, schema)?),
        };
        let poe1_descriptions = (game == Game::Poe1)
            .then(|| {
                StatDescriptorTable::load_files(
                    files,
                    game,
                    &[
                        "Metadata/StatDescriptions/tincture_stat_descriptions.csd",
                        "Metadata/StatDescriptions/graft_stat_descriptions.csd",
                    ],
                )
            })
            .transpose()?;
        Ok(Self {
            mods: table("Mods")?,
            stats: table("Stats")?,
            types: table("ModType")?,
            families: table("ModFamily")?,
            tags: table("Tags")?,
            lookups,
            poe1_descriptions,
        })
    }

    pub(super) fn extract(
        &self,
        game: Game,
        descriptors: &StatDescriptorTable,
    ) -> Result<Pools, String> {
        let mut pools = BTreeMap::new();
        for row in self.mods.rows() {
            let info = ModRow::read(row, &self.families, &self.tags, game)
                .map_err(|error| format!("Mods row {}: {error}", row.index()))?;
            self.add_to_pools(&mut pools, descriptors, game, row, &info)
                .map_err(|error| format!("mod {}: {error}", info.id))?;
        }
        Ok(pools)
    }

    fn add_to_pools(
        &self,
        pools: &mut Pools,
        descriptors: &StatDescriptorTable,
        game: Game,
        row: DatRow<'_>,
        info: &ModRow,
    ) -> Result<(), String> {
        let mut names = Vec::new();
        let mut record = |(name, selected)| {
            pools.entry(name).or_default();
            if selected {
                names.push(name);
            }
        };
        match game {
            Game::Poe1 => poe1::pools(info).into_iter().for_each(&mut record),
            Game::Poe2 => poe2::pools(info).into_iter().for_each(record),
        }
        if names.is_empty() {
            return Ok(());
        }
        let desc = self.describe(
            row,
            info,
            self.poe1_descriptions.as_ref().unwrap_or(descriptors),
        )?;
        if desc.lines.is_empty() || game == Game::Poe1 && desc.lines[0].starts_with("DNT") {
            return Ok(());
        }
        let entry = self.export_row(game, row, info, desc, descriptors)?;
        for name in names {
            let mut entry = entry.clone();
            if name == "ModJewelCluster"
                && info.generation == 2
                && entry
                    .tags
                    .first()
                    .is_some_and(|tag| tag == "has_affliction_notable")
                && !entry.weight_multiplier_key.is_empty()
            {
                entry.tags.insert(0, "has_affliction_notable2".to_owned());
                entry
                    .weight_multiplier_key
                    .insert(0, "has_affliction_notable2".to_owned());
                entry.weight_multiplier_val.insert(0, 0);
            }
            pools
                .entry(name)
                .or_default()
                .insert(info.id.clone(), entry);
        }
        Ok(())
    }

    /// Describes the `Mods` row `index` with `descriptors`, as upstream `describeMod` does.
    pub(in crate::extract) fn describe_row(
        &self,
        game: Game,
        index: usize,
        descriptors: &StatDescriptorTable,
    ) -> Result<DescribedMod, String> {
        let row = self
            .mods
            .row(index)
            .ok_or_else(|| format!("no Mods row {index}"))?;
        let info = ModRow::read(row, &self.families, &self.tags, game)?;
        let desc = self.describe(row, &info, descriptors)?;
        let type_key = col_key(row, "Type")?.ok_or("missing Type")?;
        Ok(DescribedMod {
            group: lookup_id(&self.types, type_key, "Type")?,
            level: col_int(row, "Level")?,
            tags: read_ids(row, "Tags", &self.tags)?,
            mod_tags: read_mod_implicit_tags(row, &self.tags)?,
            lines: desc.lines,
            stat_order: desc.orders.into_iter().map(round_order).collect(),
            id: info.id,
            name: info.name,
            generation: info.generation,
            family: info.family,
        })
    }

    /// The lines of `stats`, each an ID with its value, with `descriptors`.
    pub(in crate::extract) fn describe_values(
        &self,
        stats: &[(String, f64)],
        descriptors: &StatDescriptorTable,
    ) -> Vec<String> {
        let ranges = stats.iter().map(|(id, value)| {
            let (min, max) = (*value, *value);
            (id.clone(), StatRange { min, max })
        });
        let lookups = match &self.lookups {
            Lookups::Poe1(lookups) => &lookups.formatters,
            Lookups::Poe2(lookups) => lookups,
        };
        describe_stats(descriptors, &ranges.collect(), lookups).lines
    }

    fn describe(
        &self,
        row: DatRow<'_>,
        info: &ModRow,
        descriptors: &StatDescriptorTable,
    ) -> Result<DescribedStats, String> {
        match &self.lookups {
            Lookups::Poe1(lookups) => {
                let skip = lookups.buff_template_stats(row, &self.stats)?;
                let mut values = read_mod_stats(row, &self.stats, &skip)?;
                if info.id == "JewelExpansionPassiveNodes"
                    && let Some(key) = col_key(row, "Stat2")?
                {
                    values.insert(
                        lookup_id(&self.stats, key, "Stat2")?,
                        StatRange {
                            min: 2.0,
                            max: 12.0,
                        },
                    );
                }
                let mut desc = describe_stats(descriptors, &values, &lookups.formatters);
                lookups.insert_granted_effects(
                    descriptors,
                    &self.stats,
                    row,
                    &values,
                    &mut desc,
                )?;
                let prefix = poe1::line_prefix(&info.id);
                if !prefix.is_empty()
                    && desc
                        .lines
                        .first()
                        .is_some_and(|line| !line.starts_with("DNT"))
                {
                    for line in &mut desc.lines {
                        line.insert_str(0, prefix);
                    }
                }
                Ok(desc)
            }
            Lookups::Poe2(lookups) => {
                let values = read_mod_stats(row, &self.stats, &HashSet::new())?;
                let mut desc = describe_stats(descriptors, &values, lookups);
                if let Some(index) = info.family.iter().enumerate().position(|(index, family)| {
                    family.contains("LocalDisplayNearbyEnemy") && desc.lines.len() > index + 1
                }) {
                    desc.lines.remove(index);
                    desc.orders.remove(index);
                }
                Ok(desc)
            }
        }
    }

    fn export_row(
        &self,
        game: Game,
        row: DatRow<'_>,
        info: &ModRow,
        desc: DescribedStats,
        descriptors: &StatDescriptorTable,
    ) -> Result<ExportedMod, String> {
        let type_key = col_key(row, "Type")?.ok_or("missing Type")?;
        let weight_key = normalize_weight_keys(game, info);
        let weight_column = if game == Game::Poe1 {
            "SpawnWeights"
        } else {
            "SpawnWeight"
        };
        let weight_multiplier_key = read_ids(row, "GenerationWeightTags", &self.tags)?;
        let tags = if game == Game::Poe2 || !weight_multiplier_key.is_empty() {
            read_ids(row, "Tags", &self.tags)?
        } else {
            Vec::new()
        };
        let node_type = read_poe2_node_type(game, row)?;
        let trade_hashes = self.poe2_trade_hashes(game, row, node_type, descriptors)?;
        Ok(ExportedMod {
            kind: ExportedMod::kind(game, info),
            affix: info.name.clone(),
            lines: desc.lines,
            stat_order: desc.orders.into_iter().map(round_order).collect(),
            level: col_int(row, "Level")?,
            group: lookup_id(&self.types, type_key, "Type")?,
            families: match game {
                Game::Poe1 => Vec::new(),
                Game::Poe2 => info.family.clone(),
            },
            weight_key,
            weight_val: col_int_list(row, weight_column)?,
            weight_multiplier_key,
            weight_multiplier_val: col_int_list(row, "GenerationWeightValues")?,
            tags,
            mod_tags: read_mod_implicit_tags(row, &self.tags)?,
            unscalable: game == Game::Poe2 && col_bool(row, "IsUnscalable")?,
            node_type,
            trade_hashes,
        })
    }

    /// Computes `PoE` 2 `tradeHashes` matching upstream `Export/Scripts/mods.lua`.
    fn poe2_trade_hashes(
        &self,
        game: Game,
        row: DatRow<'_>,
        node_type: Option<i32>,
        descriptors: &StatDescriptorTable,
    ) -> Result<BTreeMap<u32, Vec<String>>, String> {
        let (Game::Poe2, Lookups::Poe2(lookups)) = (game, &self.lookups) else {
            return Ok(BTreeMap::new());
        };
        let mod_stats = read_poe2_mod_stats(row, &self.stats)?;
        let radius_extra = poe2_radius_jewel_extra(node_type);
        let mut trade_hashes = BTreeMap::new();
        for slot in &mod_stats {
            let Some((stat_id, _)) = slot else {
                break;
            };
            if let Some((hash, lines)) =
                describe_poe2_trade_stat(stat_id, &mod_stats, descriptors, lookups, radius_extra)
            {
                trade_hashes.insert(hash, lines);
            }
        }
        Ok(trade_hashes)
    }
}

fn normalize_weight_keys(game: Game, info: &ModRow) -> Vec<String> {
    let mut weight_key = info.spawn_tags.clone();
    if game == Game::Poe2 && info.domain == poe2::JEWEL {
        for key in &mut weight_key {
            if key == "default" {
                "jewel".clone_into(key);
            }
        }
    }
    weight_key
}

/// The kind of passive skills in the radius that get a `PoE` 2 mod of a time-lost jewel.
pub(in crate::extract) fn read_poe2_node_type(
    game: Game,
    row: DatRow<'_>,
) -> Result<Option<i32>, String> {
    if game != Game::Poe2 {
        return Ok(None);
    }
    let value = read_number(row, "NodeType")?;
    Ok((value != 3).then_some(value))
}

/// The additional stat in the trade hash of a `PoE` 2 mod of a time-lost jewel, and the start of
/// its text, for the passive skills of `node_type`.
pub(in crate::extract) fn poe2_radius_jewel_extra(
    node_type: Option<i32>,
) -> Option<(&'static str, &'static str)> {
    match node_type {
        Some(2) => Some((
            "local_jewel_mod_stats_added_to_notable_passives",
            "Notable Passive Skills in Radius also grant ",
        )),
        Some(1) => Some((
            "local_jewel_mod_stats_added_to_small_passives",
            "Small Passive Skills in Radius also grant ",
        )),
        _ => None,
    }
}

fn read_poe2_mod_stats(
    row: DatRow<'_>,
    stats: &DatTable,
) -> Result<Vec<Option<(String, StatRange)>>, String> {
    let mut mod_stats = Vec::with_capacity(6);
    for i in 1..=6 {
        let Some(stat_key) = col_key(row, &format!("Stat{i}"))? else {
            mod_stats.push(None);
            continue;
        };
        let stat_id = lookup_id(stats, stat_key, &format!("Stat{i}"))?;
        let (min, max) = col_interval(row, &format!("Stat{i}Value"))?;
        mod_stats.push(Some((
            stat_id,
            StatRange {
                min: f64::from(min),
                max: f64::from(max),
            },
        )));
    }
    Ok(mod_stats)
}

fn describe_poe2_trade_stat(
    stat_id: &str,
    mod_stats: &[Option<(String, StatRange)>],
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
    radius_extra: Option<(&str, &str)>,
) -> Option<(u32, Vec<String>)> {
    let &desc_idx = descriptors.by_stat.get(stat_id)?;
    let descriptor = &descriptors.descriptors[desc_idx];
    if descriptor.stats.is_empty() || descriptor.variants.is_empty() {
        return None;
    }
    let mut current_stats = HashMap::new();
    for (id, range) in mod_stats.iter().flatten() {
        if descriptor.stats.iter().any(|s| s == id) {
            current_stats.insert(id.clone(), *range);
        }
    }
    let mut desc = describe_stats(descriptors, &current_stats, lookups);
    let mut hash_ids: Vec<&str> = descriptor.stats.iter().map(String::as_str).collect();
    if let Some((extra_stat, prefix)) = radius_extra {
        for line in &mut desc.lines {
            line.insert_str(0, prefix);
        }
        hash_ids.push(extra_stat);
    }
    Some((hash_stats(&hash_ids), desc.lines))
}

/// A stat order as upstream writes it: with one decimal place for the lines after the first of a
/// description.
pub(in crate::extract) fn round_order(order: f64) -> f64 {
    (order * 10.0).round() / 10.0
}
