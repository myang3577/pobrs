//! Names read by the `PoE` 2 stat description formatters.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};

use super::csd_format::FormatterLookups;
use super::mod_stats::load_item_class_names;
use crate::extract::skills::dat::{Dat, Row};
use crate::extract::tables::read_table;

pub(in crate::extract) type Poe2Names = BTreeMap<String, BTreeMap<i32, String>>;

pub(in crate::extract) fn load(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<FormatterLookups, String> {
    Ok(FormatterLookups {
        item_classes: load_item_class_names(files, schema, Game::Poe2)?,
        poe2_formatters: names(files, schema)?,
        ..FormatterLookups::default()
    })
}

pub(in crate::extract) fn names(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<Poe2Names, String> {
    let tables = [
        "Affinities",
        "AffinityStats",
        "AffinityTiers",
        "BaseItemTypes",
        "PassiveKeystoneList",
        "PassiveSkills",
        "SkillGems",
        "SkillGemsForUniqueStat",
        "Stats",
        "UniqueMagesLegacy",
    ];
    let dat = Dat::from_tables(
        tables
            .into_iter()
            .map(|name| Ok((name, read_table(files, schema, Game::Poe2, name)?)))
            .collect::<Result<_, String>>()?,
    );
    let mut result = affinity_names(&dat)?;
    result.insert("mages_legacy_index".to_owned(), mages_legacy_names(&dat)?);
    result.insert("passive_keystone_index".to_owned(), keystone_names(&dat)?);
    result.insert("specific_skill".to_owned(), skill_names(&dat)?);
    Ok(result)
}

fn mages_legacy_names(dat: &Dat) -> Result<BTreeMap<i32, String>, String> {
    sequential_names(dat.rows("UniqueMagesLegacy")?, |row| row.str("Name"))
}

fn keystone_names(dat: &Dat) -> Result<BTreeMap<i32, String>, String> {
    sequential_names(dat.rows("PassiveKeystoneList")?, |row| {
        row.link("Id", "PassiveSkills")?
            .ok_or_else(|| "keystone entry has no passive".to_owned())?
            .str("Name")
    })
}

fn sequential_names(
    rows: Vec<Row<'_>>,
    name: impl Fn(Row<'_>) -> Result<String, String>,
) -> Result<BTreeMap<i32, String>, String> {
    (1..)
        .zip(rows)
        .map(|(index, row)| Ok((index, name(row)?)))
        .collect()
}

fn skill_names(dat: &Dat) -> Result<BTreeMap<i32, String>, String> {
    let mut result = BTreeMap::new();
    for row in dat.rows("SkillGemsForUniqueStat")? {
        if let Some(gem) = row.links("SkillGem", "SkillGems")?.first() {
            let name = gem
                .link("BaseItemType", "BaseItemTypes")?
                .ok_or_else(|| "unique stat gem has no base item".to_owned())?
                .str("Name")?;
            result.insert(
                row.int("Id")?,
                name.replace(": {0}", "")
                    .replace("{0}", "")
                    .trim_end()
                    .to_owned(),
            );
        }
    }
    Ok(result)
}

fn affinity_names(dat: &Dat) -> Result<Poe2Names, String> {
    let mut tiers = BTreeMap::new();
    for row in dat.rows("AffinityStats")? {
        let stat = row
            .link("Stat", "Stats")?
            .ok_or("affinity stat is missing")?;
        let tier = row
            .link("Tier", "AffinityTiers")?
            .ok_or("affinity stat has no tier")?;
        let id = stat.str("Id")?;
        let prefix = id
            .strip_suffix("_affinity_selection")
            .ok_or("invalid affinity stat id")?;
        let tier_name = prefix
            .rsplit('_')
            .next()
            .ok_or("affinity stat has no tier name")?;
        tiers.insert(tier.str("Id")?, format!("{tier_name}_affinity"));
    }
    let mut result = Poe2Names::new();
    for row in dat.rows("Affinities")? {
        let tier = row
            .link("Tier", "AffinityTiers")?
            .ok_or("affinity has no tier")?;
        let tier_id = tier.str("Id")?;
        let name = tiers
            .get(&tier_id)
            .ok_or_else(|| format!("unknown affinity tier {tier_id}"))?;
        result
            .entry(name.clone())
            .or_default()
            .insert(row.int("Key")?, row.str("Name")?);
    }
    Ok(result)
}
